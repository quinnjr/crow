/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

use satellite::base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use satellite::base::{Epoch, generic_channel};
use satellite::config::prefs::Preferences;
use satellite::embedder_traits::{
    EmbedderControlId, EmbedderControlResponse, FilePickerRequest, FilterPattern,
};
use satellite::net::async_runtime::init_async_runtime;
use satellite::net::embedder::NetToEmbedderMsg;
use satellite::net::filemanager_thread::FileManager;
use satellite::net_traits::blob_url_store::{BlobTokenCommunicator, BlobURLStoreError};
use satellite::net_traits::filemanager_thread::{
    FileManagerThreadError, FileManagerThreadMsg, ReadFileProgress,
};
use satellite::profile_traits::generic_callback::GenericCallback;
use satellite::url::ServoUrl;

use crate::{create_generic_embedder_proxy_and_receiver, set_preferences};

/// net's tests run in the `satellite` package directory.
const TEST_JPEG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../net/tests/test.jpeg");

#[test]
fn test_filemanager() {
    let _runtime = init_async_runtime();
    let preferences = Preferences {
        dom_testing_html_input_element_select_files_enabled: true,
        ..Preferences::default()
    };
    let _preferences = set_preferences(preferences);

    let (embedder_proxy, embedder_receiver) = create_generic_embedder_proxy_and_receiver();
    let filemanager = FileManager::new(embedder_proxy, BlobTokenCommunicator::stub_for_testing());

    // Try to open a dummy file "src/net/tests/test.jpeg" in tree
    let mut handler = File::open(TEST_JPEG).expect("test.jpeg is stolen");
    let mut test_file_content = vec![];

    handler
        .read_to_end(&mut test_file_content)
        .expect("Read src/net/tests/test.jpeg error");

    let origin = ServoUrl::parse("http://test.com").unwrap().origin();

    {
        // Try to select a dummy file "src/net/tests/test.jpeg"
        let (result_sender, result_receiver) = crossbeam_channel::unbounded();
        let callback =
            satellite::profile_traits::generic_callback::GenericCallback::new(move |msg| {
                result_sender.send(msg.unwrap()).unwrap();
            })
            .unwrap();
        let control_id = EmbedderControlId {
            webview_id: TEST_WEBVIEW_ID,
            pipeline_id: TEST_PIPELINE_ID,
            index: Epoch(0),
        };
        let file_picker_request = FilePickerRequest {
            origin: origin.clone(),
            current_paths: vec![TEST_JPEG.into()],
            filter_patterns: vec![FilterPattern(".txt".to_string())],
            allow_select_multiple: false,
            accept_current_paths_for_testing: true,
            select_directory: false,
        };
        filemanager.handle(FileManagerThreadMsg::SelectFiles(
            control_id,
            file_picker_request,
            callback,
        ));

        loop {
            let message = embedder_receiver
                .recv()
                .expect("Should always read message properly");
            if let NetToEmbedderMsg::SelectFiles(_, file_picker_request, response_sender) = message
            {
                let _ = response_sender.send(Some(file_picker_request.current_paths));
                break;
            }
        }

        let selected_files = match result_receiver.recv().expect("Broken channel") {
            EmbedderControlResponse::FilePicker(selected_files) => selected_files,
            _ => unreachable!("Received unexpected EmbedderControlResponse"),
        }
        .expect("Expected to get a list of files from embedder.");

        let selected = selected_files
            .first()
            .expect("Should receive at least one file");

        // Expecting attributes conforming the spec
        assert_eq!(selected.filename, PathBuf::from("test.jpeg"));
        assert_eq!(selected.type_string, "image/jpeg".to_string());

        // Test by reading, expecting same content
        {
            let (tx2, rx2) =
                GenericCallback::new_blocking(satellite::profile_traits::time::ProfilerChan(None))
                    .unwrap();
            filemanager.handle(FileManagerThreadMsg::ReadFile(
                tx2,
                selected.id,
                origin.clone(),
            ));

            let msg = rx2.recv().expect("Broken channel");

            if let ReadFileProgress::Meta(blob_buf) =
                msg.expect("File manager reading failure is unexpected")
            {
                let mut bytes = blob_buf.bytes;

                loop {
                    match rx2
                        .recv()
                        .expect("Broken channel")
                        .expect("File manager reading failure is unexpected")
                    {
                        ReadFileProgress::Meta(_) => {
                            panic!("Invalid FileManager reply");
                        },
                        ReadFileProgress::Partial(mut bytes_in) => {
                            bytes.append(&mut bytes_in);
                        },
                        ReadFileProgress::EOF => {
                            break;
                        },
                    }
                }

                assert_eq!(test_file_content, bytes, "Read content differs");
            } else {
                panic!("Invalid FileManager reply");
            }
        }

        // Delete the id
        {
            let (tx2, rx2) = generic_channel::channel().unwrap();
            filemanager.handle(FileManagerThreadMsg::DecRef(
                selected.id,
                origin.clone(),
                tx2,
            ));

            assert!(rx2.recv().is_ok(), "DecRef is not okay");
        }

        // Test by reading again, expecting read error because we invalidated the id
        {
            let (tx2, rx2) =
                GenericCallback::new_blocking(satellite::profile_traits::time::ProfilerChan(None))
                    .unwrap();
            filemanager.handle(FileManagerThreadMsg::ReadFile(
                tx2,
                selected.id,
                origin.clone(),
            ));

            let msg = rx2.recv().expect("Broken channel");

            match msg {
                Err(FileManagerThreadError::BlobURLStoreError(
                    BlobURLStoreError::InvalidFileID,
                )) => {},
                other => {
                    panic!("Get unexpected response after deleting the id: {:?}", other);
                },
            }
        }
    }
}
