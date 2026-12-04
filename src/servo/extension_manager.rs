/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Installing WebExtensions, including from the Chrome Web Store.

use std::fmt;
use std::sync::Arc;

use extensions::ExtensionRegistry;
use extensions::crx::{chrome_web_store_download_url, parse_chrome_web_store_id};
pub use extensions::{ExtensionPackage, ExtensionSummary, PackageError};
use log::{debug, warn};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{CredentialsMode, Referrer, RequestBuilder, RequestMode};
use net_traits::{FetchMetadata, FetchResponseMsg, ResourceThreads, fetch_async};
use parking_lot::RwLock;
use servo_url::ServoUrl;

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
        }
    }
}

impl std::error::Error for ExtensionInstallError {}

/// Installs, lists and removes WebExtensions. Installed extensions apply to
/// every request Crow makes, through their `declarativeNetRequest` rules.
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
        Ok(self.install(package))
    }

    /// Downloads an extension from the Chrome Web Store, verifies it, and
    /// installs it. `id_or_url` is an extension id or a store page such as
    /// `https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh`.
    ///
    /// `on_complete` is called once, on a background thread.
    pub fn install_from_chrome_web_store<F>(&self, id_or_url: &str, on_complete: F)
    where
        F: FnOnce(Result<ExtensionSummary, ExtensionInstallError>) + Send + 'static,
    {
        let Some(id) = parse_chrome_web_store_id(id_or_url) else {
            on_complete(Err(ExtensionInstallError::InvalidId(id_or_url.to_owned())));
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
        .policy_container(Default::default());

        let manager = self.clone();
        let mut on_complete = Some(on_complete);
        let mut body = Vec::new();
        let mut finish = move |result: Result<Vec<u8>, ExtensionInstallError>| {
            let Some(on_complete) = on_complete.take() else {
                return;
            };
            let manager = manager.clone();
            let id = id.clone();
            // Verifying and indexing can take a while; keep it off the
            // fetch thread.
            std::thread::spawn(move || {
                let result = result.and_then(|bytes| {
                    let package = ExtensionPackage::from_crx(&bytes, Some(&id))
                        .map_err(ExtensionInstallError::Package)?;
                    if !package.signed_by_web_store {
                        return Err(ExtensionInstallError::NotFromWebStore);
                    }
                    Ok(manager.install(package))
                });
                if let Err(error) = &result {
                    warn!("Installing extension {id} failed: {error}");
                }
                on_complete(result);
            });
        };

        fetch_async(
            &self.resource_threads.core_thread,
            request,
            None,
            Box::new(move |message| match message {
                FetchResponseMsg::ProcessResponse(_, Ok(metadata)) => {
                    let metadata = match &metadata {
                        FetchMetadata::Unfiltered(metadata) |
                        FetchMetadata::Filtered {
                            unsafe_: metadata, ..
                        } => metadata,
                    };
                    if !metadata.status.is_success() {
                        finish(Err(ExtensionInstallError::Download(format!(
                            "the store answered {}",
                            metadata.status.raw_code()
                        ))));
                    }
                },
                FetchResponseMsg::ProcessResponse(_, Err(error)) => {
                    finish(Err(ExtensionInstallError::Download(format!("{error:?}"))));
                },
                FetchResponseMsg::ProcessResponseChunk(_, chunk) => {
                    if body.len() + chunk.len() > MAX_PACKAGE_SIZE {
                        finish(Err(ExtensionInstallError::Download(
                            "the package is too large".into(),
                        )));
                        body = Vec::new();
                    } else {
                        body.extend_from_slice(&chunk);
                    }
                },
                FetchResponseMsg::ProcessResponseEOF(_, result, _) => {
                    finish(
                        result
                            .map(|()| std::mem::take(&mut body))
                            .map_err(|error| ExtensionInstallError::Download(format!("{error:?}"))),
                    );
                },
                _ => {},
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

    fn install(&self, package: ExtensionPackage) -> ExtensionSummary {
        let mut registry = self.registry.write();
        let id = registry.install_package(package);
        registry
            .summaries()
            .into_iter()
            .find(|summary| summary.id == id)
            .expect("the extension was just installed")
    }
}
