/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::Path;
use std::{env, fs};

use jiff::Timestamp;

/// Writes `build_id.rs`, the build ID that devtools clients see, to `out_dir`.
pub(crate) fn write_build_id(out_dir: &Path) {
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    // Parsing as suggested on <https://reproducible-builds.org/docs/source-date-epoch/>
    let build_id = match env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => {
            let value = value
                .parse::<i64>()
                .expect("Could not parse SOURCE_DATE_EPOCH");
            Timestamp::from_second(value).expect("SOURCE_DATE_EPOCH is out of range")
        },
        Err(_) => Timestamp::now(),
    }
    .strftime("%Y%m%d%H%M%S")
    .to_string();

    std::fs::create_dir_all(out_dir).unwrap();
    let path = out_dir.join("build_id.rs");
    // The build ID is used in Firefox devtools, `getDateFromBuildID` function:
    // <https://searchfox.org/firefox-main/rev/be31b3948198286e39a9855e414823cb17b6e94c/devtools/client/shared/remote-debugging/version-checker.js#21-24>
    // The expected format is: yyyyMMddHHmmss.
    // The date is than later used to check devtools compatibility:
    // <https://searchfox.org/firefox-main/rev/be31b3948198286e39a9855e414823cb17b6e94c/devtools/client/shared/remote-debugging/version-checker.js#133-139>
    fs::write(path, format!("const BUILD_ID: &str = \"{build_id}\";")).unwrap();
}
