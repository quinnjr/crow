/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::File;
use std::future::{Future, ready};
use std::io::{BufReader, Seek, SeekFrom};
use std::pin::Pin;

use headers::{ContentLength, ContentRange, ContentType, HeaderMapExt, Range};
use http::Method;
use tokio::sync::mpsc::unbounded_channel;

use crate::config::pref;
use crate::net::fetch::methods::{DoneChannel, FetchContext};
use crate::net::filemanager_thread::FILE_CHUNK_SIZE;
use crate::net::local_directory_listing;
use crate::net::protocols::{
    ProtocolHandler, get_range_request_bounds, partial_content, range_not_satisfiable_error,
};
use crate::net_traits::request::{Origin, Request};
use crate::net_traits::response::{Response, ResponseBody};
use crate::net_traits::{NetworkError, ResourceFetchTiming};

/// Whether `request` was made by a `file:` page, or is for a page that the embedder opened.
///
/// Both come from the content process that made the request, which the network side trusts
/// for them, as it trusts `request.origin` throughout the engine. The decision that matters
/// is the constellation's: it tells the embedder whether a navigation came from a `file:`
/// page or the user, from what it knows itself, and only a navigation that it found to be
/// one gets `embedder_navigation`. This check is a second layer behind it, for content
/// processes that are not compromised.
fn is_from_file_or_embedder(request: &Request) -> bool {
    // A page can make its own origin opaque, with a sandbox, so only the flag tells the
    // embedder's loads apart.
    request.embedder_navigation ||
        matches!(&request.origin, Origin::Origin(origin) if origin.is_file_origin())
}

#[derive(Default)]
pub struct FileProtocolHander {}

impl ProtocolHandler for FileProtocolHander {
    fn load<'a>(
        &'a self,
        request: &'a mut Request,
        done_chan: &mut DoneChannel,
        context: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send + 'a>> {
        let url = request.current_url();

        if !pref!(network_file_urls_from_web_enabled) &&
            (url.host().is_some() || !is_from_file_or_embedder(request))
        {
            return Box::pin(ready(Response::network_error(
                NetworkError::UnsupportedScheme,
            )));
        }
        if request.method != Method::GET {
            return Box::pin(ready(Response::network_error(NetworkError::InvalidMethod)));
        }
        let response = if let Ok(file_path) = url.to_file_path() {
            if file_path.is_dir() {
                return Box::pin(async move {
                    local_directory_listing::fetch(request, url, file_path).await
                });
            }

            if let Ok(file) = File::open(&file_path) {
                // Get range bounds (if any) and try to seek to the requested offset.
                // If seeking fails, bail out with a NetworkError.
                let file_size = match file.metadata() {
                    Ok(metadata) => Some(metadata.len()),
                    Err(_) => None,
                };

                let mut response =
                    Response::new(url, ResourceFetchTiming::new(request.timing_type()));

                let range_header = request.headers.typed_get::<Range>();
                let is_range_request = range_header.is_some();
                let Ok(range) = get_range_request_bounds(range_header, file_size.unwrap_or(0))
                    .get_final(file_size)
                else {
                    range_not_satisfiable_error(&mut response);
                    return Box::pin(ready(response));
                };
                let mut reader = BufReader::with_capacity(FILE_CHUNK_SIZE, file);
                if reader.seek(SeekFrom::Start(range.start as u64)).is_err() {
                    return Box::pin(ready(Response::network_error(NetworkError::InvalidMethod)));
                }

                // Set response status to 206 if Range header is present.
                // At this point we should have already validated the header.
                if is_range_request {
                    partial_content(&mut response);
                }

                // Set Content-Length and Content-Range headers when end is determinable.
                let end_byte = range.end.map(|e| e as u64).or(file_size);
                if let Some(end_byte) = end_byte {
                    let start_byte = range.start as u64;

                    response
                        .headers
                        .typed_insert(ContentLength(end_byte - start_byte));
                    if is_range_request &&
                        let Ok(content_range) =
                            ContentRange::bytes(start_byte..end_byte, file_size)
                    {
                        response.headers.typed_insert(content_range);
                    }
                }

                // Set Content-Type header.
                let mime = mime_guess::from_path(&file_path).first_or_octet_stream();
                response.headers.typed_insert(ContentType::from(mime));

                // Setup channel to receive cross-thread messages about the file fetch
                // operation.
                let (mut done_sender, done_receiver) = unbounded_channel();
                *done_chan = Some((done_sender.clone(), done_receiver));

                *response.body.lock() = ResponseBody::Receiving(vec![]);

                context.filemanager.fetch_file_in_chunks(
                    &mut done_sender,
                    reader,
                    response.body.clone(),
                    context.cancellation_listener.clone(),
                    range,
                );

                response
            } else {
                Response::network_error(NetworkError::ResourceLoadError(
                    "Opening file failed".into(),
                ))
            }
        } else {
            Response::network_error(NetworkError::ResourceLoadError(
                "Constructing file path failed".into(),
            ))
        };

        Box::pin(ready(response))
    }
}
