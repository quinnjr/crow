/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::RefCell;
use std::error::Error;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use std::{fmt, io};

use futures::task::{Context, Poll};
use futures::{Future, TryFutureExt};
use http::uri::{Authority, Uri as Destination};
use http_body_util::combinators::BoxBody;
use hyper::body::Bytes;
use hyper::rt::Executor;
use hyper_rustls::{HttpsConnector as HyperRustlsHttpsConnector, MaybeHttpsStream};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::proxy::Tunnel;
use hyper_util::client::legacy::connect::{
    Connected, Connection, HttpConnector as HyperHttpConnector,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use log::warn;
use parking_lot::{Mutex, RwLock};
use rand::{Rng, rng};
use rustls::client::danger::ServerCertVerifier;
use rustls::client::{ClientConnection, EchStatus};
use rustls::crypto::CryptoProvider;
use rustls::{
    CertificateError, CipherSuite, ClientConfig, NamedGroup, OtherError, ProtocolVersion,
};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use tokio::net::TcpStream;
use tower::Service;

use crate::config::pref;
use crate::net::async_runtime::spawn_task;
use crate::net::hosts::replace_host;
use crate::net::hsts::HstsList;
use crate::net_traits::can_override_certificate_errors;
use crate::url::Host;

pub const BUF_SIZE: usize = 32768;

/// How many accepted certificates each host keeps. See
/// [`CertificateErrorOverrideManager::accept_offer`].
const MAX_OVERRIDES_PER_HOST: usize = 16;

/// How many certificates that failed verification each host keeps, and all hosts together,
/// for the user to accept. See [`CertificateErrorOverrideManager::accept_offer`].
const MAX_OFFERED_PER_HOST: usize = 4;
const MAX_OFFERED: usize = 64;

/// ALPN identifier for HTTP/2 (RFC 7540 §3.1).
pub const ALPN_H2: &str = "h2";

const HTTP2_MAX_HEADER_LIST_SIZE: u32 = 64 * 1024;

#[derive(Clone)]
pub struct ServoHttpConnector {
    inner: HyperHttpConnector,
}

impl ServoHttpConnector {
    fn new() -> ServoHttpConnector {
        let mut inner = HyperHttpConnector::new();
        inner.enforce_http(false);
        inner.set_happy_eyeballs_timeout(None);
        inner.set_connect_timeout(Some(Duration::from_secs(pref!(network_connection_timeout))));
        ServoHttpConnector { inner }
    }
}

impl Service<Destination> for ServoHttpConnector {
    type Response = TokioIo<TcpStream>;
    type Error = ConnectionError;
    type Future =
        std::pin::Pin<Box<dyn Future<Output = Result<TokioIo<TcpStream>, ConnectionError>> + Send>>;

    fn call(&mut self, dest: Destination) -> Self::Future {
        // Perform host replacement when making the actual TCP connection.
        let mut new_dest = dest.clone();
        let mut parts = dest.into_parts();

        if let Some(auth) = parts.authority {
            let host = auth.host();
            let host = replace_host(host);

            let authority = if let Some(port) = auth.port() {
                format!("{}:{}", host, port.as_str())
            } else {
                (*host).to_string()
            };

            if let Ok(authority) = Authority::from_maybe_shared(authority) {
                parts.authority = Some(authority);
                if let Ok(dest) = Destination::from_parts(parts) {
                    new_dest = dest
                }
            }
        }

        Box::pin(
            self.inner
                .call(new_dest)
                .map_err(|error| ConnectionError::HttpError(BoxError::from(error))),
        )
    }

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Ok(()).into()
    }
}

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone)]
pub struct InstrumentedConnector<T> {
    inner: HyperRustlsHttpsConnector<T>,
}

impl<T> InstrumentedConnector<T> {
    fn new(inner: HyperRustlsHttpsConnector<T>) -> Self {
        Self { inner }
    }
}

impl<T> From<HyperRustlsHttpsConnector<T>> for InstrumentedConnector<T> {
    fn from(inner: HyperRustlsHttpsConnector<T>) -> Self {
        Self::new(inner)
    }
}

pub struct InstrumentedStream<T> {
    inner: MaybeHttpsStream<T>,
    tls_info: RefCell<Option<TlsHandshakeInfo>>,
}

impl<T: Unpin> Unpin for InstrumentedStream<T> {}

impl<T> fmt::Debug for InstrumentedStream<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstrumentedStream")
            .field("tls_info", &self.tls_info)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct TlsHandshakeInfo {
    pub protocol_version: Option<ProtocolVersion>,
    pub cipher_suite: Option<CipherSuite>,
    pub kea_group_name: Option<NamedGroup>,
    pub signature_scheme_name: Option<String>,
    pub alpn_protocol: Option<String>,
    pub certificate_chain_der: Vec<Vec<u8>>,
    pub used_ech: bool,
}

impl TlsHandshakeInfo {
    fn from_connection(conn: &ClientConnection) -> Self {
        let protocol_version = conn.protocol_version();
        let cipher_suite = conn.negotiated_cipher_suite().map(|suite| suite.suite());
        let kea_group_name = conn
            .negotiated_key_exchange_group()
            .map(|group| group.name());
        let certificate_chain_der = conn
            .peer_certificates()
            .map(|certs| certs.iter().map(|cert| cert.as_ref().to_vec()).collect())
            .unwrap_or_default();
        let alpn_protocol = conn
            .alpn_protocol()
            .map(|proto| String::from_utf8_lossy(proto).into_owned());
        let used_ech = matches!(conn.ech_status(), EchStatus::Accepted);

        Self {
            protocol_version,
            cipher_suite,
            kea_group_name,
            signature_scheme_name: None,
            alpn_protocol,
            certificate_chain_der,
            used_ech,
        }
    }
}

impl<T> InstrumentedStream<T>
where
    T: Connection + hyper::rt::Read + hyper::rt::Write + Unpin,
{
    fn from_maybe_https_stream(stream: MaybeHttpsStream<T>) -> Self {
        match stream {
            MaybeHttpsStream::Http(inner) => Self {
                inner: MaybeHttpsStream::Http(inner),
                tls_info: RefCell::new(None),
            },
            MaybeHttpsStream::Https(tls_stream) => {
                let (_tcp, tls) = tls_stream.inner().get_ref();
                let tls_info = TlsHandshakeInfo::from_connection(tls);

                Self {
                    inner: MaybeHttpsStream::Https(tls_stream),
                    tls_info: RefCell::new(Some(tls_info)),
                }
            },
        }
    }
}

impl<T> Connection for InstrumentedStream<T>
where
    T: Connection + hyper::rt::Read + hyper::rt::Write + Unpin,
{
    fn connected(&self) -> Connected {
        let connected = match &self.inner {
            MaybeHttpsStream::Http(stream) => stream.connected(),
            MaybeHttpsStream::Https(stream) => {
                let (tcp, tls) = stream.inner().get_ref();
                if tls.alpn_protocol() == Some(ALPN_H2.as_bytes()) {
                    tcp.inner().connected().negotiated_h2()
                } else {
                    tcp.inner().connected()
                }
            },
        };
        if let Some(info) = self.tls_info.borrow_mut().take() {
            connected.extra(info)
        } else {
            connected
        }
    }
}

impl<T> hyper::rt::Read for InstrumentedStream<T>
where
    T: Connection + hyper::rt::Read + hyper::rt::Write + Unpin,
{
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: hyper::rt::ReadBufCursor<'_>,
    ) -> Poll<Result<(), io::Error>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_read(cx, buf)
    }
}

impl<T> hyper::rt::Write for InstrumentedStream<T>
where
    T: Connection + hyper::rt::Read + hyper::rt::Write + Unpin,
{
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize, io::Error>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_write(cx, buf)
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), io::Error>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), io::Error>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        self: std::pin::Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<Result<usize, io::Error>> {
        std::pin::Pin::new(&mut self.get_mut().inner).poll_write_vectored(cx, bufs)
    }
}

impl<T> Service<Destination> for InstrumentedConnector<T>
where
    T: Service<Destination>,
    T::Response: Connection + hyper::rt::Read + hyper::rt::Write + Send + Unpin + 'static,
    T::Future: Send + 'static,
    T::Error: Into<BoxError>,
{
    type Response = InstrumentedStream<T::Response>;
    type Error = BoxError;
    type Future = std::pin::Pin<
        Box<dyn Future<Output = Result<InstrumentedStream<T::Response>, BoxError>> + Send>,
    >;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, dst: Destination) -> Self::Future {
        let future = self.inner.call(dst);
        Box::pin(async move {
            let stream = future.await.map_err(|error| -> BoxError { error })?;
            Ok(InstrumentedStream::from_maybe_https_stream(stream))
        })
    }
}

pub type Connector = InstrumentedConnector<ServoHttpConnector>;
pub type TlsConfig = ClientConfig;

/// A certificate that failed verification for a host, offered for the user to accept. Only
/// the error of a top-level navigation offers one, and only for a host that may override
/// certificate errors and that is not on the HSTS list: see
/// [`CertificateErrorOverrideManager::certificate_failing_verification`].
#[derive(Clone, Debug)]
struct Offer {
    host: Host,
    certificate: CertificateDer<'static>,
    /// What the page for the error must send to accept the certificate. Only the network
    /// side makes it, and it goes only with the error of the top-level navigation that
    /// failed, so only the page for that error gets it. A page's own requests, such as
    /// `fetch()`, never get one.
    token: u128,
}

#[derive(Clone, Debug, Default)]
struct CertificateErrorOverrideManagerInternal {
    /// The certificates that failed verification and were handed on with the error, oldest
    /// first. Only these can be accepted, each for its own host only.
    offered: Vec<Offer>,
    /// A list of certificates that should be accepted despite encountering verification
    /// errors, with the only host that each is accepted from, or `None` for any host.
    overrides: Vec<(Option<Host>, CertificateDer<'static>)>,
    /// The host and certificate of each connection that the verifier last accepted only
    /// because the user accepted the certificate for that host: it failed verification,
    /// and no override for every host covers it. A later connection that verifies
    /// normally, or through an override for every host, removes its entry. Only pairs that
    /// are in `overrides` stay here.
    accepted_by_user_override: Vec<(Host, CertificateDer<'static>)>,
}

/// This data structure is used to track certificate verification errors and overrides.
/// It tracks:
///  - The certificates with verification errors offered for the user to accept.
///  - A list of [Certificate]s for which to ignore verification errors.
///
/// It also holds the HSTS list of its HTTP state. A host on that list, from the preload
/// list or a `Strict-Transport-Security` header, fails hard on a certificate error, with
/// no way for the user to accept the certificate (RFC 6797, section 12.1).
#[derive(Clone, Debug, Default)]
pub struct CertificateErrorOverrideManager(
    Arc<Mutex<CertificateErrorOverrideManagerInternal>>,
    Arc<RwLock<HstsList>>,
);

/// `host` as the verifier sees it. rustls drops one trailing dot from a [`ServerName`], so
/// `example.org.` and `example.org` are the same host to it, and every host that comes
/// from a URL must drop the dot too before it is compared with one from the verifier.
fn host_without_trailing_dot(host: &Host) -> Host {
    match host {
        Host::Domain(domain) => match domain.strip_suffix('.') {
            Some(stripped) if !stripped.is_empty() => Host::Domain(stripped.to_owned()),
            _ => host.clone(),
        },
        Host::Ipv4(_) | Host::Ipv6(_) => host.clone(),
    }
}

impl CertificateErrorOverrideManager {
    /// A manager with an HSTS list of its own, which starts empty. The preload list still
    /// applies.
    pub fn new() -> Self {
        Self::default()
    }

    /// A manager that refuses to override certificate errors for the hosts on `hsts_list`,
    /// which is the HSTS list of the HTTP state that it belongs to.
    pub fn with_hsts_list(hsts_list: Arc<RwLock<HstsList>>) -> Self {
        Self(Default::default(), hsts_list)
    }

    /// Whether `host` has a real HSTS entry, from the preload list or a header. The blanket
    /// `network_enforce_tls_enabled` rule doesn't count: it is the user's own setting, not
    /// the site's.
    pub(crate) fn is_hsts_host(&self, host: &Host) -> bool {
        match host {
            Host::Domain(domain) => self.1.read().is_host_secure(domain),
            Host::Ipv4(_) | Host::Ipv6(_) => false,
        }
    }

    /// Whether the user may accept an invalid certificate from `host`: the preferences allow
    /// it, and the host is not on the HSTS list.
    pub(crate) fn may_override(&self, host: &Host) -> bool {
        can_override_certificate_errors(host) && !self.is_hsts_host(host)
    }

    /// Add a certificate to this manager's list of certificates for which to ignore
    /// validation errors, whichever host presents it.
    pub fn add_override(&self, certificate: &CertificateDer<'static>) {
        self.0.lock().overrides.push((None, certificate.clone()));
    }

    /// The certificate that failed verification on the connection that `error` ended, if
    /// any. The error carries it, so another request that fails for the same host can't
    /// take it. See [`CertificateVerificationError`].
    ///
    /// When `offer` is set, and the user may accept a certificate from the host (see
    /// [`Self::may_override`]), also offer it for the user to accept, and return the token
    /// that accepts it. See [`Self::accept_offer`]. Only the error of a top-level navigation
    /// offers it, because the token goes to whoever made the request, and only the page for
    /// that error may have it.
    pub(crate) fn certificate_failing_verification(
        &self,
        error: &(dyn Error + 'static),
        offer: bool,
    ) -> Option<(CertificateDer<'static>, Option<u128>)> {
        let failure = CertificateVerificationError::find(error)?;
        let host = host_without_trailing_dot(&failure.host);
        let token = (offer && self.may_override(&host))
            .then(|| self.0.lock().remember_offered(host, &failure.certificate));
        Some((failure.certificate.clone(), token))
    }

    /// Whether the verifier accepted `certificate` from `host` only because the user
    /// accepted it for `host` despite its verification errors. A connection like that has
    /// an error, so its HSTS header must be ignored (RFC 6797, section 8.1). The same
    /// certificate from another host, or from `host` when it verifies normally or the
    /// embedder added it for every host with [`Self::add_override`], has no error.
    pub(crate) fn is_accepted_despite_errors(&self, host: &Host, certificate: &[u8]) -> bool {
        let host = &host_without_trailing_dot(host);
        self.0
            .lock()
            .accepted_by_user_override
            .iter()
            .any(|(for_host, accepted)| for_host == host && accepted.as_ref() == certificate)
    }

    /// Whether `token` accepts a certificate that failed verification for `host`.
    pub(crate) fn has_offer(&self, host: &Host, token: u128) -> bool {
        let host = &host_without_trailing_dot(host);
        // The host may have joined the HSTS list since the certificate was offered.
        if !self.may_override(host) {
            return false;
        }
        self.0
            .lock()
            .offered
            .iter()
            .any(|offer| offer.token == token && offer.host == *host)
    }

    /// Accept the certificate that `token` was made for, if it failed verification for
    /// `host`: ignore validation errors for it when `host` presents it. A page can only
    /// accept a certificate that the host presented, never one of its own choosing, and
    /// each token works once. Returns whether there was such a certificate.
    pub(crate) fn accept_offer(&self, host: &Host, token: u128) -> bool {
        let host = &host_without_trailing_dot(host);
        if !self.may_override(host) {
            return false;
        }
        let mut internal = self.0.lock();
        let Some(index) = internal
            .offered
            .iter()
            .position(|offer| offer.token == token && offer.host == *host)
        else {
            return false;
        };
        let offer = internal.offered.remove(index);
        internal.add_override_for_host(offer.host, offer.certificate);
        true
    }
}

impl CertificateErrorOverrideManagerInternal {
    /// Remember that `host` presented `certificate`, which failed verification, and return
    /// the token that accepts it: the one it already has, if it was offered before. A host
    /// keeps its last [`MAX_OFFERED_PER_HOST`] certificates, and all hosts their last
    /// [`MAX_OFFERED`], so that a page that makes many fail can't grow the list.
    fn remember_offered(&mut self, host: Host, certificate: &CertificateDer<'static>) -> u128 {
        let offered = &mut self.offered;
        let token = match offered
            .iter()
            .position(|offer| offer.host == host && offer.certificate == *certificate)
        {
            Some(index) => offered.remove(index).token,
            None => (u128::from(rng().next_u64()) << 64) | u128::from(rng().next_u64()),
        };
        let count = offered.iter().filter(|offer| offer.host == host).count();
        if count >= MAX_OFFERED_PER_HOST &&
            let Some(oldest) = offered.iter().position(|offer| offer.host == host)
        {
            offered.remove(oldest);
        }
        if offered.len() >= MAX_OFFERED {
            offered.remove(0);
        }
        offered.push(Offer {
            host,
            certificate: certificate.clone(),
            token,
        });
        token
    }

    /// Ignore validation errors for `certificate` when `host` presents it. The user accepted
    /// it for that host, and whoever holds its key must not be able to pass for another.
    /// A host keeps its last [`MAX_OVERRIDES_PER_HOST`] certificates, without repeats, so a
    /// device with a certificate on each of a few ports keeps them all, and a page that
    /// sends many can't grow the list.
    fn add_override_for_host(&mut self, host: Host, certificate: CertificateDer<'static>) {
        let overrides = &mut self.overrides;
        overrides.retain(|(for_host, existing)| {
            for_host.as_ref() != Some(&host) || *existing != certificate
        });
        let for_this_host = |(for_host, _): &(Option<Host>, _)| for_host.as_ref() == Some(&host);
        let count = overrides
            .iter()
            .filter(|entry| for_this_host(entry))
            .count();
        if count >= MAX_OVERRIDES_PER_HOST &&
            let Some(oldest) = overrides.iter().position(for_this_host)
        {
            overrides.remove(oldest);
        }
        overrides.push((Some(host), certificate));
        let overrides = &self.overrides;
        self.accepted_by_user_override
            .retain(|(host, certificate)| {
                overrides.iter().any(|(for_host, existing)| {
                    for_host.as_ref() == Some(host) && existing == certificate
                })
            });
    }

    /// Record whether the verifier accepted `certificate` from `host` only because of an
    /// override that the user made for `host`.
    fn set_accepted_by_user_override(
        &mut self,
        host: &Host,
        certificate: &CertificateDer<'_>,
        accepted: bool,
    ) {
        let records = &mut self.accepted_by_user_override;
        let position = records
            .iter()
            .position(|(for_host, existing)| for_host == host && *existing == *certificate);
        match (position, accepted) {
            (None, true) => records.push((host.clone(), certificate.clone().into_owned())),
            (Some(index), false) => {
                records.remove(index);
            },
            _ => {},
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum CACertificates<'de> {
    #[default]
    Default,
    Override(Vec<CertificateDer<'de>>),
}

/// Create a [TlsConfig] to use for managing a HTTP connection. This currently creates
/// a rustls [ClientConfig].
///
/// FIXME: The `ignore_certificate_errors` argument ignores all certificate errors. This
/// is used when running the WPT tests, because rustls currently rejects the WPT certificiate.
/// See <https://github.com/servo/servo/issues/30080>
#[satellite_macros::instrument(skip_all)]
pub fn create_tls_config(
    ca_certificates: CACertificates<'static>,
    ignore_certificate_errors: bool,
    override_manager: CertificateErrorOverrideManager,
) -> TlsConfig {
    let verifier = CertificateVerificationOverrideVerifier::new(
        ca_certificates,
        ignore_certificate_errors,
        override_manager,
    );
    // TODO: After <https://github.com/rustls/rustls-platform-verifier/pull/204> is merged,
    // `dangerous` can be removed.
    rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth()
}

#[derive(Clone)]
struct TokioExecutor {}

impl<F> Executor<F> for TokioExecutor
where
    F: Future<Output = ()> + 'static + std::marker::Send,
{
    fn execute(&self, fut: F) {
        spawn_task(fut);
    }
}

static CRYPTO_PROVIDER_CACHE: LazyLock<Arc<CryptoProvider>> = LazyLock::new(|| {
    CryptoProvider::get_default()
        .cloned()
        // The embedder should have initialized the default crypto provider before
        // initializing servo, so this should never fail.
        .unwrap_or_else(|| {
            #[cfg(feature = "aws-lc-rs")]
            {
                warn!("Default crypto provider not initialized before first access in connector.");
                Arc::new(rustls::crypto::aws_lc_rs::default_provider())
            }
            #[cfg(not(feature = "aws-lc-rs"))]
            {
                panic!("Default crypto provider not initialized before first access in connector.");
            }
        })
});

/// A cache for the default rustls platform verifier.
///
/// Instantiating a new verifier can be expensive, since it can read through all certificates:
/// <https://github.com/rustls/rustls-platform-verifier/blob/996b1c903491641b17b3c9afb65d1352f6fc6b76/rustls-platform-verifier/src/verification/others.rs#L92>
static RUSTLS_PLATFORM_VERIFIER_CACHE: LazyLock<Arc<rustls_platform_verifier::Verifier>> =
    LazyLock::new(|| {
        Arc::new(
            rustls_platform_verifier::Verifier::new(CRYPTO_PROVIDER_CACHE.clone())
                .expect("Could not initialize platform certificate verifier"),
        )
    });

/// Prewarm the TLS stack to speed up the first connection
///
/// Currently, this force-seeds the crypto provider (from aws_lc_rs),
/// which on my system takes around 30-50ms according to samply, spent in
/// `tree_jitter_initialize_once`. If we don't call this function, then
/// the initialization will happen much later, on a tokio runtime thread.
#[inline]
pub fn prewarm_tls() {
    #[satellite_macros::instrument]
    fn prewarm_tls_impl() {
        let mut sink = [0u8; 32];
        // The first access can be slow, if the provider needs to gather entropy.
        let _ = CRYPTO_PROVIDER_CACHE.secure_random.fill(&mut sink);
        // Note: We don't need to explicitly force initialize RUSTLS_PLATFORM_VERIFIER_CACHE,
        // since the resource manager thread will do that during startup.
    }

    if let Err(error) = std::thread::Builder::new()
        .name("Net-TLS-prewarm".into())
        .spawn(prewarm_tls_impl)
    {
        warn!("Failed to spawn thread to prewarm TLS: {error:?}");
    }
}

#[derive(Debug)]
struct CertificateVerificationOverrideVerifier {
    main_verifier: Arc<dyn ServerCertVerifier>,
    ignore_certificate_errors: bool,
    override_manager: CertificateErrorOverrideManager,
}

impl CertificateVerificationOverrideVerifier {
    fn new(
        ca_certficates: CACertificates<'static>,
        ignore_certificate_errors: bool,
        override_manager: CertificateErrorOverrideManager,
    ) -> Self {
        // From <https://github.com/rustls/rustls-platform-verifier/blob/main/README.md>:
        // > Some manual setup is required, outside of cargo, to use this crate on
        // > Android. In order to use Android's certificate verifier, the crate needs to
        // > call into the JVM. A small Kotlin component must be included in your app's
        // > build to support rustls-platform-verifier.
        //
        // Since we cannot count on embedders to do this setup, just stick with webpki roots
        // on Android.
        let use_webpki_roots = cfg!(target_os = "android") || pref!(network_use_webpki_roots);
        let main_verifier = if !use_webpki_roots {
            let verifier = match ca_certficates {
                CACertificates::Default => RUSTLS_PLATFORM_VERIFIER_CACHE.clone(),
                // Android doesn't support `Verifier::new_with_extra_roots`, but currently Android
                // never uses the platform verifier at all.
                CACertificates::Override(_certificates) => {
                    #[cfg(target_os = "android")]
                    unreachable!("Android should always use the WebPKI verifier.");
                    #[cfg(not(target_os = "android"))]
                    {
                        let verifier = rustls_platform_verifier::Verifier::new_with_extra_roots(
                            _certificates,
                            CRYPTO_PROVIDER_CACHE.clone(),
                        )
                        .expect("Could not initialize platform certificate verifier");
                        Arc::new(verifier)
                    }
                },
            };
            verifier as Arc<dyn ServerCertVerifier>
        } else {
            let mut root_store =
                rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            match ca_certficates {
                CACertificates::Default => {},
                CACertificates::Override(certificates) => {
                    for certificate in certificates {
                        if root_store.add(certificate).is_err() {
                            log::error!("Could not add an override certificate.");
                        }
                    }
                },
            }
            rustls::client::WebPkiServerVerifier::builder(root_store.into())
                .build()
                .expect("Could not initialize platform certificate verifier.")
                as Arc<dyn ServerCertVerifier>
        };

        Self {
            main_verifier,
            ignore_certificate_errors,
            override_manager,
        }
    }
}

fn host_from_server_name(server_name: &ServerName<'_>) -> Host<String> {
    match server_name {
        ServerName::IpAddress(ip) => match IpAddr::from(*ip) {
            IpAddr::V4(ip) => Host::Ipv4(ip),
            IpAddr::V6(ip) => Host::Ipv6(ip),
        },
        name => Host::Domain(name.to_str().to_ascii_lowercase()),
    }
}

impl rustls::client::danger::ServerCertVerifier for CertificateVerificationOverrideVerifier {
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.main_verifier
            .verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.main_verifier
            .verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.main_verifier.supported_verify_schemes()
    }

    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let host = host_from_server_name(server_name);
        let error = match self.main_verifier.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Ok(result) => {
                // The certificate has no error for this host now, whatever the user accepted.
                let mut internal = self.override_manager.0.lock();
                if !internal.accepted_by_user_override.is_empty() {
                    internal.set_accepted_by_user_override(&host, end_entity, false);
                }
                return Ok(result);
            },
            Err(error) => error,
        };

        if self.ignore_certificate_errors {
            warn!("Ignoring certficate error: {error:?}");
            return Ok(rustls::client::danger::ServerCertVerified::assertion());
        }

        // If there's an override for this certificate and host, just accept it. A certificate
        // that the user accepted for a host never works for a host on the HSTS list, even
        // one accepted before the host joined the list (RFC 6797, section 12.1). One that the
        // embedder added for every host stands for a certificate that it trusts, as a root
        // would be, so the HSTS list doesn't refuse it.
        let is_hsts_host = self.override_manager.is_hsts_host(&host);
        let mut internal = self.override_manager.0.lock();
        if can_override_certificate_errors(&host) {
            let matches = |for_every_host: bool| {
                internal.overrides.iter().any(|(for_host, certificate)| {
                    *certificate == *end_entity &&
                        match for_host {
                            None => for_every_host,
                            Some(for_host) => !for_every_host && !is_hsts_host && *for_host == host,
                        }
                })
            };
            let trusted = matches(true);
            let accepted_by_user = !trusted && matches(false);
            if trusted || accepted_by_user {
                // Remember which it was, for the HSTS header of this connection.
                internal.set_accepted_by_user_override(&host, end_entity, accepted_by_user);
                return Ok(rustls::client::danger::ServerCertVerified::assertion());
            }
        }
        drop(internal);
        Err(CertificateVerificationError {
            error,
            host,
            certificate: end_entity.clone().into_owned(),
        }
        .into_rustls_error())
    }
}

/// The error of a connection whose certificate failed verification: the verifier's error,
/// with the host and the certificate that it presented. The verifier hands it to rustls in
/// [`CertificateError::Other`], so it stays with the error of that connection, and only the
/// request that made the connection gets the certificate.
#[derive(Clone)]
pub(crate) struct CertificateVerificationError {
    error: rustls::Error,
    host: Host,
    certificate: CertificateDer<'static>,
}

impl CertificateVerificationError {
    fn into_rustls_error(self) -> rustls::Error {
        rustls::Error::InvalidCertificate(CertificateError::Other(OtherError(Arc::new(self))))
    }

    /// The error that `error` is, wraps or was caused by, if any.
    fn find<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a Self> {
        let mut next = Some(error);
        while let Some(error) = next {
            if let Some(found) = error.downcast_ref::<Self>() {
                return Some(found);
            }
            if let Some(rustls::Error::InvalidCertificate(CertificateError::Other(OtherError(
                other,
            )))) = error.downcast_ref::<rustls::Error>() &&
                let Some(found) = other.downcast_ref::<Self>()
            {
                return Some(found);
            }
            // `io::Error::source` skips the error that it wraps, which tokio-rustls and
            // hyper-rustls put the rustls error in.
            if let Some(inner) = error
                .downcast_ref::<io::Error>()
                .and_then(|error| error.get_ref()) &&
                let Some(found) = Self::find(inner)
            {
                return Some(found);
            }
            next = error.source();
        }
        None
    }
}

impl fmt::Display for CertificateVerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, f)
    }
}

impl fmt::Debug for CertificateVerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.error, f)
    }
}

impl Error for CertificateVerificationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.error)
    }
}

pub type BoxedBody = BoxBody<Bytes, hyper::Error>;

#[derive(Debug)]
/// The error type for the MaybeProxyConnector
pub enum ConnectionError {
    HttpError(BoxError),
    // It looks like currently the type is not exported.
    ProxyError(BoxError),
}

impl std::fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ConnectionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConnectionError::HttpError(error) => error.source(),
            ConnectionError::ProxyError(error) => error.source(),
        }
    }
}

#[derive(Clone)]
/// A proxy connector. This will automatically open a proxy connection if the uri matches the proxy uri.
/// Also respects 'no_proxy'.
pub struct ProxyConnector {
    /// A client without proxy for `no_proxy` matches.
    client: ServoHttpConnector,
    /// Matcher to see if we should forward to the proxy or not.
    matcher: std::sync::Arc<hyper_util::client::proxy::matcher::Matcher>,
}

impl ProxyConnector {
    fn new() -> Self {
        let matcher_builder = hyper_util::client::proxy::matcher::Matcher::builder()
            .http(crate::config::pref!(network_http_proxy_uri))
            .https(crate::config::pref!(network_https_proxy_uri))
            .no(crate::config::pref!(network_http_no_proxy));
        ProxyConnector {
            client: ServoHttpConnector::new(),
            matcher: std::sync::Arc::new(matcher_builder.build()),
        }
    }
}

// Just forward everything to the inner type except that we modify the errors returned.
impl Service<Destination> for ProxyConnector {
    type Response = TokioIo<TcpStream>;
    type Error = ConnectionError;
    type Future =
        std::pin::Pin<Box<dyn Future<Output = Result<TokioIo<TcpStream>, ConnectionError>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.client
            .poll_ready(cx)
            .map_err(|error| ConnectionError::ProxyError(BoxError::from(error)))
    }

    fn call(&mut self, req: Destination) -> Self::Future {
        match self.matcher.intercept(&req) {
            Some(intercept) => {
                let mut tunnel = Tunnel::new(intercept.uri().clone(), self.client.clone());
                let final_tunnel = if let Some(auth) = intercept.basic_auth() {
                    tunnel.with_auth(auth.clone())
                } else {
                    tunnel
                }
                .call(req)
                .map_err(|error| ConnectionError::ProxyError(BoxError::from(error)));
                Box::pin(final_tunnel)
            },
            None => Box::pin(
                self.client
                    .call(req)
                    .map_err(|error| ConnectionError::ProxyError(BoxError::from(error))),
            ),
        }
    }
}

pub type ServoClient = Client<InstrumentedConnector<ProxyConnector>, BoxedBody>;

pub fn create_http_client(tls_config: TlsConfig) -> ServoClient {
    let connector = hyper_rustls::HttpsConnectorBuilder::new()
        .with_tls_config(tls_config)
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(ProxyConnector::new());

    Client::builder(TokioExecutor {})
        .http1_title_case_headers(true)
        // The default 16 KiB size is insufficient for certain sites like YouTube
        .http2_max_header_list_size(HTTP2_MAX_HEADER_LIST_SIZE)
        // This is necessary to allow hyper to perform various background tasks for HTTP/2.
        .timer(TokioTimer::new())
        // This is necessary for hyper to reap unused idle keep-alive connections.
        .pool_timer(TokioTimer::new())
        // Other browsers control the maximum connections per host, tyipcally set to 6, but hyper
        // does not allow controlling this directly. Until we have code to manually do that, this
        // limit controls the maximum idle connections per host, which we still don't want to grow
        // without bound.
        .pool_max_idle_per_host(6)
        .build(InstrumentedConnector::from(connector))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(byte: u8) -> CertificateDer<'static> {
        CertificateDer::from(vec![byte; 8])
    }

    fn server_name(name: &str) -> ServerName<'static> {
        ServerName::try_from(name).unwrap().to_owned()
    }

    /// The verifier's error for `certificate(byte)` from `name`, wrapped as hyper-rustls
    /// hands it on: in the `io::Error` of hyper-rustls, around that of tokio-rustls.
    fn verification_error(
        manager: &CertificateErrorOverrideManager,
        name: &str,
        byte: u8,
    ) -> io::Error {
        let error = verify(manager, name, byte).unwrap_err();
        io::Error::other(io::Error::new(io::ErrorKind::InvalidData, error))
    }

    /// The certificate that the error of a connection to `name` offers, with its token.
    fn failing_certificate(
        manager: &CertificateErrorOverrideManager,
        name: &str,
        offer: bool,
    ) -> Option<(CertificateDer<'static>, Option<u128>)> {
        manager.certificate_failing_verification(&verification_error(manager, name, 1), offer)
    }

    /// Each connection's error carries the certificate that failed on it, so one request's
    /// error can't take another's certificate, and an error that doesn't carry one offers
    /// nothing.
    #[test]
    fn test_an_error_carries_the_certificate_of_its_connection() {
        let manager = CertificateErrorOverrideManager::new();
        let first = verification_error(&manager, "site.example", 1);
        let second = verification_error(&manager, "site.example", 2);
        let (certificate_of_second, _) = manager
            .certificate_failing_verification(&second, false)
            .unwrap();
        assert_eq!(certificate_of_second, certificate(2));
        let (certificate_of_first, token) = manager
            .certificate_failing_verification(&first, true)
            .unwrap();
        assert_eq!(certificate_of_first, certificate(1));
        assert!(token.is_some());
        // The same error offers it again, with the same token.
        assert_eq!(
            manager.certificate_failing_verification(&first, true),
            Some((certificate(1), token))
        );

        // The reason reads as the verifier's error.
        let inner = verify(&manager, "site.example", 1).unwrap_err();
        let rustls::Error::InvalidCertificate(CertificateError::Other(OtherError(wrapped))) =
            &inner
        else {
            panic!("expected a wrapped error, got {inner:?}");
        };
        let wrapped = wrapped
            .downcast_ref::<CertificateVerificationError>()
            .unwrap();
        assert_eq!(wrapped.to_string(), wrapped.error.to_string());

        for error in [
            io::Error::other(rustls::Error::InvalidCertificate(
                CertificateError::UnknownIssuer,
            )),
            io::Error::from(io::ErrorKind::ConnectionRefused),
        ] {
            assert!(
                manager
                    .certificate_failing_verification(&error, true)
                    .is_none()
            );
        }
        assert_eq!(manager.0.lock().offered.len(), 1);
    }

    #[test]
    fn test_a_token_accepts_its_certificate_for_its_host_once() {
        let manager = CertificateErrorOverrideManager::new();
        let host = Host::Domain("site.example".to_owned());
        let other_host = Host::Domain("other.example".to_owned());
        let (offered, token) = failing_certificate(&manager, "site.example", true).unwrap();
        let token = token.unwrap();
        assert_eq!(offered, certificate(1));
        assert!(manager.has_offer(&host, token));
        assert!(!manager.has_offer(&other_host, token));
        assert!(!manager.has_offer(&host, token ^ 1));

        // The same certificate failing again for the host keeps its token.
        let (_, again) = failing_certificate(&manager, "site.example", true).unwrap();
        assert_eq!(again, Some(token));

        assert!(!manager.accept_offer(&other_host, token));
        assert!(manager.accept_offer(&host, token));
        assert!(!manager.accept_offer(&host, token));
        assert!(!manager.has_offer(&host, token));
        assert_eq!(
            manager.0.lock().overrides,
            vec![(Some(host), certificate(1))]
        );
    }

    /// A manager whose HSTS list has `host`, as if a header had added it.
    fn manager_with_hsts_host(host: &str) -> CertificateErrorOverrideManager {
        let mut hsts_list = HstsList::default();
        hsts_list.push(
            crate::net::hsts::HstsEntry::new(
                host.to_owned(),
                crate::net_traits::IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        );
        CertificateErrorOverrideManager::with_hsts_list(Arc::new(RwLock::new(hsts_list)))
    }

    #[test]
    fn test_a_request_that_is_not_a_top_level_navigation_gets_no_token() {
        let manager = CertificateErrorOverrideManager::new();
        let (offered, token) = failing_certificate(&manager, "site.example", false).unwrap();
        assert_eq!(offered, certificate(1));
        assert_eq!(token, None);
        assert!(manager.0.lock().offered.is_empty());
    }

    #[test]
    fn test_a_host_on_the_hsts_list_gets_no_token() {
        let manager = manager_with_hsts_host("hsts.example");
        let (_, token) = failing_certificate(&manager, "hsts.example", true).unwrap();
        assert_eq!(token, None);
        assert!(manager.0.lock().offered.is_empty());

        // The preload list counts too: it has `servo.org`.
        let manager = CertificateErrorOverrideManager::new();
        let (_, token) = failing_certificate(&manager, "servo.org", true).unwrap();
        assert_eq!(token, None);

        // A trailing dot names the same host, so it gets no token either.
        let manager = manager_with_hsts_host("hsts.example");
        for name in ["hsts.example.", "servo.org."] {
            let (_, token) = failing_certificate(&manager, name, true).unwrap();
            assert_eq!(token, None, "{name}");
        }
        assert!(manager.0.lock().offered.is_empty());
    }

    #[test]
    fn test_a_token_does_not_work_once_its_host_is_on_the_hsts_list() {
        let manager = CertificateErrorOverrideManager::new();
        let host = Host::Domain("site.example".to_owned());
        let (_, token) = failing_certificate(&manager, "site.example", true).unwrap();
        let token = token.unwrap();
        manager.1.write().push(
            crate::net::hsts::HstsEntry::new(
                "site.example".to_owned(),
                crate::net_traits::IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        );
        assert!(!manager.has_offer(&host, token));
        assert!(!manager.accept_offer(&host, token));
        assert!(manager.0.lock().overrides.is_empty());
    }

    /// What the verifier makes of `certificate(byte)` from `name`.
    fn verify(
        manager: &CertificateErrorOverrideManager,
        name: &str,
        byte: u8,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let verifier = CertificateVerificationOverrideVerifier::new(
            CACertificates::Override(vec![]),
            false,
            manager.clone(),
        );
        verifier.verify_server_cert(
            &certificate(byte),
            &[],
            &server_name(name),
            &[],
            UnixTime::now(),
        )
    }

    /// Whether the verifier accepts `certificate(1)` from `name`.
    fn verifies(manager: &CertificateErrorOverrideManager, name: &str) -> bool {
        verify(manager, name, 1).is_ok()
    }

    #[test]
    fn test_the_verifier_refuses_an_override_for_a_host_on_the_hsts_list() {
        let manager = CertificateErrorOverrideManager::new();
        manager
            .0
            .lock()
            .add_override_for_host(Host::Domain("site.example".to_owned()), certificate(1));
        assert!(verifies(&manager, "site.example"));

        // The host joins the HSTS list after the user accepted its certificate.
        manager.1.write().push(
            crate::net::hsts::HstsEntry::new(
                "site.example".to_owned(),
                crate::net_traits::IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        );
        assert!(!verifies(&manager, "site.example"));

        // Nor with a trailing dot, which names the same host.
        assert!(!verifies(&manager, "site.example."));

        // A certificate that the embedder trusts for every host still works for it.
        let manager = manager_with_hsts_host("hsts.example");
        manager.add_override(&certificate(1));
        assert!(verifies(&manager, "other.example"));
        assert!(verifies(&manager, "hsts.example"));
    }

    /// rustls drops a trailing dot from a server name, so `site.example.` is the host
    /// `site.example` to the verifier. The page for the error of `https://site.example./`
    /// can accept the certificate that it offers, which then works with or without the dot,
    /// and a connection through it has an error whichever way its URL writes the host.
    #[test]
    fn test_a_trailing_dot_names_the_same_host() {
        let dotted = Host::Domain("site.example.".to_owned());
        let manager = CertificateErrorOverrideManager::new();
        let (_, token) = failing_certificate(&manager, "site.example.", true).unwrap();
        let token = token.unwrap();
        assert!(manager.has_offer(&dotted, token));
        assert!(manager.accept_offer(&dotted, token));
        assert!(verifies(&manager, "site.example."));
        assert!(manager.is_accepted_despite_errors(&dotted, &certificate(1)));
        assert!(verifies(&manager, "site.example"));
        assert!(
            manager.is_accepted_despite_errors(
                &Host::Domain("site.example".to_owned()),
                &certificate(1)
            )
        );
    }

    #[test]
    fn test_only_a_host_that_needed_the_users_override_has_an_error() {
        let site = Host::Domain("site.example".to_owned());
        let other = Host::Domain("other.example".to_owned());
        let manager = CertificateErrorOverrideManager::new();
        manager
            .0
            .lock()
            .add_override_for_host(site.clone(), certificate(1));
        assert!(!manager.is_accepted_despite_errors(&site, &certificate(1)));
        assert!(verifies(&manager, "site.example"));
        assert!(manager.is_accepted_despite_errors(&site, &certificate(1)));
        assert!(!manager.is_accepted_despite_errors(&other, &certificate(1)));

        // Once the embedder trusts the certificate for every host, it has no error anywhere.
        manager.add_override(&certificate(1));
        assert!(verifies(&manager, "other.example"));
        assert!(!manager.is_accepted_despite_errors(&other, &certificate(1)));
        assert!(verifies(&manager, "site.example"));
        assert!(!manager.is_accepted_despite_errors(&site, &certificate(1)));
    }
}
