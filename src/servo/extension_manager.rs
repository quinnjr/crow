/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Installing WebExtensions, including from the Chrome Web Store.

use std::fmt;
use std::sync::Arc;

pub use extensions::crx::CrxError;
use extensions::crx::{chrome_web_store_download_url, parse_chrome_web_store_id};
pub use extensions::dnr::RulesetError;
pub use extensions::manifest::ManifestError;
pub use extensions::registry::RegistryError;
pub use extensions::zip::ZipError;
pub use extensions::{ExtensionId, ExtensionSummary, PackageError};
use extensions::{ExtensionPackage, ExtensionRegistry};
use log::{debug, warn};
use parking_lot::RwLock;

use crate::net_traits::blob_url_store::UrlWithBlobClaim;
use crate::net_traits::request::{
    CredentialsMode, InternalRequest, Referrer, RequestBuilder, RequestId, RequestMode,
};
use crate::net_traits::{
    FetchMetadata, FetchResponseMsg, ResourceThreads, cancel_async_fetch, fetch_async,
};
use crate::url::ServoUrl;

/// The largest package [`ExtensionManager::install_from_chrome_web_store`]
/// downloads.
const MAX_PACKAGE_SIZE: usize = 256 << 20;

#[derive(Debug)]
pub enum ExtensionInstallError {
    /// The input is neither an extension id nor a Chrome Web Store page.
    InvalidId(String),
    /// The package could not be downloaded.
    Download(String),
    /// The package is invalid or failed verification.
    Package(PackageError),
    /// The package does not carry the Chrome Web Store's signature.
    NotFromWebStore,
    /// The registry refused the package, for example an older version of an
    /// installed extension.
    Registry(RegistryError),
}

impl fmt::Display for ExtensionInstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExtensionInstallError::InvalidId(input) => {
                write!(
                    f,
                    "{input:?} is not an extension id or Chrome Web Store page"
                )
            },
            ExtensionInstallError::Download(reason) => write!(f, "download failed: {reason}"),
            ExtensionInstallError::Package(error) => error.fmt(f),
            ExtensionInstallError::NotFromWebStore => {
                f.write_str("the package is not signed by the Chrome Web Store")
            },
            ExtensionInstallError::Registry(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ExtensionInstallError {}

/// Installs, lists and removes WebExtensions. Installed extensions apply to
/// every request Satellite makes, through their `declarativeNetRequest` rules.
///
/// Extension JavaScript does not run yet, so an extension does only what its
/// rules do.
#[derive(Clone)]
pub struct ExtensionManager {
    registry: Arc<RwLock<ExtensionRegistry>>,
    resource_threads: ResourceThreads,
}

impl ExtensionManager {
    pub(crate) fn new(
        registry: Arc<RwLock<ExtensionRegistry>>,
        resource_threads: ResourceThreads,
    ) -> Self {
        Self {
            registry,
            resource_threads,
        }
    }

    /// The installed extensions, in the order they were installed.
    pub fn installed(&self) -> Vec<ExtensionSummary> {
        self.registry.read().summaries()
    }

    /// Installs a CRX3 package, verifying its signatures. The package need
    /// not come from the Chrome Web Store. An installed extension with the
    /// same id is replaced.
    pub fn install_crx(&self, bytes: &[u8]) -> Result<ExtensionSummary, ExtensionInstallError> {
        let package =
            ExtensionPackage::from_crx(bytes, None).map_err(ExtensionInstallError::Package)?;
        self.install(package)
    }

    /// Downloads an extension from the Chrome Web Store, verifies it, and
    /// installs it. `id_or_url` is an extension id or a store page such as
    /// `https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh`.
    ///
    /// `on_complete` is called exactly once, always on a background thread
    /// and never before this returns: with an error if the input is not an
    /// extension id, if the download fails or is dropped, or if the package
    /// is invalid.
    pub fn install_from_chrome_web_store<F>(&self, id_or_url: &str, on_complete: F)
    where
        F: FnOnce(Result<ExtensionSummary, ExtensionInstallError>) + Send + 'static,
    {
        let completion = Completion(Some(Box::new(on_complete)));
        let Some(id) = parse_chrome_web_store_id(id_or_url) else {
            completion.finish(Err(ExtensionInstallError::InvalidId(id_or_url.to_owned())));
            return;
        };
        let url = ServoUrl::from_url(chrome_web_store_download_url(&id));
        debug!("Downloading extension {id} from {url}");
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::from_url_without_having_claimed_blob(url.clone()),
            Referrer::NoReferrer,
        )
        .origin(url.origin())
        .mode(RequestMode::NoCors)
        .credentials_mode(CredentialsMode::Omit)
        // Extensions do not see the download, as in Chrome, so an installed
        // extension cannot block it or swap in another package.
        .is_internal_request(InternalRequest::Yes)
        .policy_container(Default::default());

        let manager = self.clone();
        let core_thread = self.resource_threads.core_thread.clone();
        let mut completion = Some(completion);
        let mut body = Vec::new();
        // Ends the download: cancels the fetch if it is still going, then
        // verifies and installs off the fetch thread, which other requests
        // share.
        let mut finish =
            move |request_id: RequestId,
                  cancel: bool,
                  result: Result<Vec<u8>, ExtensionInstallError>| {
                let Some(completion) = completion.take() else {
                    return;
                };
                if cancel {
                    cancel_async_fetch(vec![request_id], &core_thread);
                }
                let manager = manager.clone();
                let id = id.clone();
                // If the thread cannot start, the closure is dropped and
                // `completion` reports an error.
                let _ = std::thread::Builder::new()
                    .name("ExtensionInstall".into())
                    .spawn(move || {
                        let result = result.and_then(|bytes| {
                            let package = ExtensionPackage::from_crx(&bytes, Some(&id))
                                .map_err(ExtensionInstallError::Package)?;
                            if !package.signed_by_web_store {
                                return Err(ExtensionInstallError::NotFromWebStore);
                            }
                            manager.install(package)
                        });
                        if let Err(error) = &result {
                            warn!("Installing extension {id} failed: {error}");
                        }
                        completion.call(result);
                    });
            };

        fetch_async(
            &self.resource_threads.core_thread,
            request,
            None,
            Box::new(move |message| {
                let request_id = message.request_id();
                match message {
                    FetchResponseMsg::ProcessResponse(_, Ok(metadata)) => {
                        let metadata = match &metadata {
                            FetchMetadata::Unfiltered(metadata) |
                            FetchMetadata::Filtered {
                                unsafe_: metadata, ..
                            } => metadata,
                        };
                        if !metadata.status.is_success() {
                            let status = metadata.status.raw_code();
                            finish(
                                request_id,
                                true,
                                Err(ExtensionInstallError::Download(format!(
                                    "the store answered {status}"
                                ))),
                            );
                        }
                    },
                    FetchResponseMsg::ProcessResponse(_, Err(error)) => {
                        let error = ExtensionInstallError::Download(format!("{error:?}"));
                        finish(request_id, false, Err(error));
                    },
                    FetchResponseMsg::ProcessResponseChunk(_, chunk) => {
                        if body.len() + chunk.len() > MAX_PACKAGE_SIZE {
                            body = Vec::new();
                            let error =
                                ExtensionInstallError::Download("the package is too large".into());
                            finish(request_id, true, Err(error));
                        } else {
                            body.extend_from_slice(&chunk);
                        }
                    },
                    FetchResponseMsg::ProcessResponseEOF(_, result, _) => {
                        let result = result
                            .map(|()| std::mem::take(&mut body))
                            .map_err(|error| ExtensionInstallError::Download(format!("{error:?}")));
                        finish(request_id, false, result);
                    },
                    _ => {},
                }
            }),
        );
    }

    /// Removes the extension with Chrome id `chrome_id`. Returns whether one
    /// was installed.
    pub fn uninstall(&self, chrome_id: &str) -> bool {
        let mut registry = self.registry.write();
        match registry.find(chrome_id) {
            Some(id) => registry.uninstall(id).is_ok(),
            None => false,
        }
    }

    fn install(
        &self,
        package: ExtensionPackage,
    ) -> Result<ExtensionSummary, ExtensionInstallError> {
        let mut registry = self.registry.write();
        let id = registry
            .install_package(package)
            .map_err(ExtensionInstallError::Registry)?;
        registry
            .summaries()
            .into_iter()
            .find(|summary| summary.id == id)
            .ok_or(ExtensionInstallError::Registry(
                RegistryError::UnknownExtension(id),
            ))
    }
}

type Callback = Box<dyn FnOnce(Result<ExtensionSummary, ExtensionInstallError>) + Send + 'static>;

/// An install's completion callback. Dropping it unused, as when a fetch is
/// abandoned at shutdown or verification panics, reports an error, so the
/// callback is always called once.
struct Completion(Option<Callback>);

impl Completion {
    /// Calls the callback on this thread.
    fn call(mut self, result: Result<ExtensionSummary, ExtensionInstallError>) {
        if let Some(callback) = self.0.take() {
            callback(result);
        }
    }

    /// Calls the callback on a new thread.
    fn finish(self, result: Result<ExtensionSummary, ExtensionInstallError>) {
        // If the thread cannot start, the closure is dropped with `self`
        // inside, and the drop reports an error on this thread instead.
        let _ = std::thread::Builder::new()
            .name("ExtensionInstall".into())
            .spawn(move || self.call(result));
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        if let Some(callback) = self.0.take() {
            callback(Err(ExtensionInstallError::Download(
                "the install was abandoned".into(),
            )));
        }
    }
}
