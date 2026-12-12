/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! WebExtensions for Satellite: Manifest V3, plus the parts of the older model
//! that content blockers such as uBlock Origin need.
//!
//! This crate is a spike. It holds the parts of extension support that do not
//! need a JavaScript engine:
//!
//! - [`manifest`]: parsing `manifest.json`.
//! - [`dnr`]: `declarativeNetRequest` rules and their matcher.
//! - [`web_request`]: blocking `webRequest.onBeforeRequest` listeners.
//! - [`registry`]: installed extensions, and the verdict for one request.
//! - [`crx`], [`zip`] and [`package`]: verifying and unpacking packages from
//!   the Chrome Web Store.
//!
//! Satellite departs from Chrome's Manifest V3 in two ways, both for content
//! blockers:
//!
//! - The `webRequestBlocking` permission is honoured in a Manifest V3
//!   extension, so a listener can cancel or redirect a request.
//! - There is no cap on the number of `declarativeNetRequest` rules.
//!
//! `net` asks the [`registry::ExtensionRegistry`] for a verdict on each
//! request before it is fetched.

pub mod crx;
pub mod dnr;
pub mod manifest;
pub mod match_pattern;
pub mod package;
pub mod registry;
pub mod request;
pub mod url_filter;
pub mod web_request;
pub mod zip;

pub use package::{ExtensionPackage, PackageError};
pub use registry::{ExtensionId, ExtensionRegistry, ExtensionSummary, Verdict};
pub use request::{RequestDetails, ResourceType};
