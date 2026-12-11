/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Blocking `webRequest.onBeforeRequest`.
//!
//! <https://developer.chrome.com/docs/extensions/reference/api/webRequest#event-onBeforeRequest>
//!
//! In an extension, a listener is a JavaScript function in the background
//! context. Until the script layer runs extensions, a listener is anything
//! that implements [`BeforeRequestListener`]; the binding for
//! `chrome.webRequest.onBeforeRequest.addListener(fn, filter, ["blocking"])`
//! will implement it by calling into the extension's realm.

use url::Url;

use crate::match_pattern::{InvalidMatchPattern, MatchPattern};
use crate::request::{RequestDetails, ResourceType};

/// `webRequest.BlockingResponse`: what a blocking listener decides.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum BlockingResponse {
    /// Let the request go ahead.
    #[default]
    Continue,
    /// `{cancel: true}`.
    Cancel,
    /// `{redirectUrl}`.
    Redirect(Url),
}

/// A blocking `onBeforeRequest` listener.
pub trait BeforeRequestListener: Send + Sync {
    fn on_before_request(&self, details: &RequestDetails) -> BlockingResponse;
}

impl<F> BeforeRequestListener for F
where
    F: Fn(&RequestDetails) -> BlockingResponse + Send + Sync,
{
    fn on_before_request(&self, details: &RequestDetails) -> BlockingResponse {
        self(details)
    }
}

/// `webRequest.RequestFilter`: which requests a listener sees.
#[derive(Clone, Debug)]
pub struct RequestFilter {
    pub urls: Vec<MatchPattern>,
    pub types: Option<Vec<ResourceType>>,
}

impl RequestFilter {
    /// A filter from `urls` patterns and optional `types`.
    pub fn new(
        urls: &[&str],
        types: Option<Vec<ResourceType>>,
    ) -> Result<RequestFilter, InvalidMatchPattern> {
        Ok(RequestFilter {
            urls: urls
                .iter()
                .map(|pattern| MatchPattern::parse(pattern))
                .collect::<Result<_, _>>()?,
            types,
        })
    }

    pub fn matches(&self, request: &RequestDetails) -> bool {
        self.urls
            .iter()
            .any(|pattern| pattern.matches(&request.url)) &&
            self.types
                .as_ref()
                .is_none_or(|types| types.contains(&request.resource_type))
    }
}
