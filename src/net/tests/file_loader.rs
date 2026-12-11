/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use url::Url;

#[test]
fn load_htm() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../net/tests/test.jpeg");

    let canon_path = path.canonicalize().expect("file path doesn't exist");
    let url = Url::from_file_path(canon_path);

    assert!(url.is_ok());
}
