# Changelog

All notable changes to Satellite are recorded in this file. It covers changes made
in this fork only. For the history of the engine before the fork, see
[Servo's releases](https://github.com/servo/servo/releases).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Satellite has not made a release yet, so everything so far is under "Unreleased".

## [Unreleased]

Satellite forked from Servo 0.9.0, at upstream commit `1a23561f3fd` (dated 2026-12-01).

### Added

- From upstream Servo: vertical writing modes in layout (vertical font
  metrics and baselines, painting and selecting vertical text), synthetic
  oblique fonts, `FontFaceSet.check()`, `CSSPositionTryRule`,
  `CacheStorage.keys()`, `<a>` in SVG, `SVGElement.ownerSVGElement`, the Cookie
  Store API in service workers, WebGL 2 in workers, WebGL canvases as a
  `drawImage` source, a stub of the Speech Synthesis API (behind
  `dom_speech_synthesis_enabled`), CSS anchor positioning (behind
  `layout_css_anchor_positioning_enabled`), a GStreamer WebRTC backend, a shared
  worker manager in the constellation, and C API functions to evaluate
  JavaScript, send input events and serve custom URL schemes.
- Canvas fingerprinting protection, off by default. The
  `privacy_canvas_fingerprint_protection` pref selects `off`, `noise`, or
  `block`. `noise` adds sparse keyed noise to pixels that script reads back
  (`toDataURL`, `toBlob`, `getImageData`, `OffscreenCanvas.convertToBlob`, and
  WebGL `readPixels`, including into pixel pack buffers) and scales
  `measureText` results by small factors keyed by the system fonts that
  draw the text. `block` returns black pixels
  instead, transparent unless the surface has no alpha. Results are stable for
  a site within a session and differ across top-level sites, also for the same
  third-party frame. The noise
  depends on each pixel's value, not its position, so shifted or repeated
  reads of the same content give the same bytes. `noise` stops scripts that
  hash what they read back; a script written to undo it, by reading back
  colours it drew itself or by averaging, can remove much of it, so use
  `block` where that matters. Text is drawn at its exact width, so in
  `noise` mode a script can also find a text's exact width from where it
  draws, as with `textAlign` or `fillText`'s `maxWidth`, rather than from
  `measureText`. Frames whose top-level site is not known get
  `block` for pixels and text metrics rounded to a sixteenth of the font size,
  at least a whole pixel, or to six significant bits, whichever is coarser,
  and WebGL `readPixels` of
  integer, floating-point, packed 16-bit (such as `UNSIGNED_SHORT_5_6_5`)
  and two-channel formats reads back as in `block`. In both modes, GPU output
  read from buffers (WebGL 2 transform feedback via `getBufferSubData`, and
  WebGPU storage, query, and texture data via `mapAsync`) reads back as
  zeroes, WebGL 2 occlusion queries always report that samples passed,
  `WEBGL_debug_renderer_info` reports a masked renderer, and
  `GPUAdapterInfo` strings are empty and its subgroup sizes span the
  widest range allowed. The mode can be changed at runtime, also
  in multiprocess mode.
- The `privacy_fingerprinting_key` pref, the secret behind fingerprinting
  protection keys. Setting it to 0 keeps the key in use, or picks a random
  one if there is none yet; embedders can store their own to keep results
  stable across restarts, or set a new one to change them.
- A font allowlist against font fingerprinting, off by default. With
  `privacy_font_allowlist_enabled`, a font family that a page names in CSS,
  or the family of a face it names in `@font-face` `local()`, only matches a
  system font if it is on `privacy_font_allowlist` (comma-separated; empty
  means a built-in list of common families). Web fonts, generic families, and fallback fonts for
  missing characters are not affected.
- A `webdriver` feature of `satellite`, off by default, that builds the WebDriver
  server (`satellite::webdriver_server`, formerly the servo-webdriver-server package).
- Git hooks installed with cargo-husky by `cargo test -p satellite-git-hooks`:
  `pre-commit` checks formatting, `commit-msg` checks the sign-off and runs
  commitlint, and `pre-push` runs `scripts/check.sh`.
- `AGENTS.md`, with guidance for AI coding agents working in the repository.
- `docs/MISSING_FEATURES_BASELINE.md`, a baseline of missing web platform
  features recorded before AI-assisted development began.
- `docs/goals/gmail.md`, a roadmap toward loading Gmail without errors on the
  Spacey JavaScript engine.
- `scripts/page-errors.sh` and `scripts/page-errors.ps1`, which load a page
  headless with the `page_errors` example of the `satellite` crate and report the
  syntax errors, uncaught exceptions, unhandled rejections and console errors
  it raises.
- A Credits section in the README that attributes the engine to the Servo
  Project Developers.
- This changelog.
- `GOVERNANCE.md`, which states that Satellite is run by a single maintainer acting
  as benevolent dictator, with no committees, voting, or public comment
  periods. Optional RFCs can be filed as GitHub issues.
- The [Spacey](https://github.com/quinnjr/spacey) JavaScript engine, as a git
  dependency pinned in `Cargo.lock`.
- The `js_spacey_enabled` preference, off by default. When it is set, classic
  scripts are evaluated by Spacey. Scripts run by Spacey cannot reach the DOM
  yet. Since SpiderMonkey was removed, starting the engine panics whichever
  way it is set.
- TypeScript classic scripts, when `js_spacey_enabled` is set: a `<script>`
  whose type is `text/typescript`, `application/typescript`, their `x-`
  variants or `script/typescript` (or with `language="typescript"`) runs with
  its types erased by Spacey. Nothing is type-checked. An external script is
  still blocked when it is served with a media type such as `video/mp2t` or
  with `X-Content-Type-Options: nosniff`.
- An experimental `llm` feature on the `satellite` crate that runs a small language
  model, through the [llama-rs](https://crates.io/crates/llama-rs) crate, in a
  child process of the embedder. `LlmProcess::start` re-runs the embedder's
  executable with `--llm-process <token>`, and the embedder's `main` passes
  that token to `run_llm_process`. The child uses a GPU when one is available:
  Metal on macOS and DX12 on Windows come with `llm`, and the `llm-cuda` and
  `llm-vulkan` features add CUDA and Vulkan. It is not yet sandboxed, wired
  into `Servo`, or reachable from web content.
- Criterion benchmarks for the `satellite` crate in `src/servo/benches`. They drive
  the whole engine through the embedding API, headless, and measure page
  loads, JavaScript and DOM operations, style and layout, and painting. See
  `docs/benchmarking.md`.
- `scripts/bench.sh` and `scripts/bench.ps1` run the benchmarks, and can save
  and compare Criterion baselines.
- Fuzzing, in `fuzz/`: cargo-fuzz targets for URL parsing (`url_parse`), the
  WebVTT parser (`webvtt_parse`) and the XPath parser (`xpath_parse`), each with
  a dictionary, libFuzzer options and seed inputs. `scripts/fuzz.sh` and
  `scripts\fuzz.ps1` build and run them with AddressSanitizer, debug
  assertions, and time and memory limits. `smoke` fuzzes every target for a
  minute. A nightly workflow, `.github/workflows/fuzz.yml`, fuzzes each
  target for 30 minutes and keeps the corpus between runs. See
  `fuzz/README.md`.
- `satellite-chrome`, an experimental browser window for Windows, macOS and Linux
  in `chrome/`, with an [egui](https://github.com/emilk/egui) toolbar: back,
  forward, reload and a location bar over a tabbed webview. The tabs run across
  the top or down the left side, and each tab has its own webview. Build it with
  `scripts/build.sh -p satellite-chrome`. It is a spike, not a replacement for
  servoshell: it has no dialogs, context menus, IME, accessibility or
  media playback yet.
  On Windows it renders through ANGLE: before running `satellite-chrome.exe`
  directly, copy `libEGL.dll` and `libGLESv2.dll` from
  `target/debug/build/mozangle-*/out/` (or `target/release/...` for a
  release build) next to it. `cargo run` finds them
  without the copy. Release builds have no console window, so startup
  errors don't show: run a debug build to see them.
- A Report button in the `satellite-chrome` toolbar, for pages that don't work
  correctly. It opens a new GitHub issue form, "Broken web page", in the
  system's browser, with the page's address, the Satellite version and the platform
  filled in. Nothing is filed until you submit the form. The address leaves out
  any credentials, query and fragment, because issues are public.
- Two editions of `satellite-chrome`. The default build, Satellite, is for people who don't need
  developer tools: it has no console and no devtools server, refuses `javascript:` and
  `data:` addresses, lets an invalid certificate be accepted only on this computer and
  the local network, and blocks third-party cookies. `--features dev-tools`
  builds Satellite Developer Edition, which has a JavaScript console (F12), and the devtools
  server when `SATELLITE_DEVTOOLS_PORT` is set. Both upgrade `http:` to `https:` except on this
  computer, the local network and a port other than 80, and mark `http:` pages
  "Not secure". In both, websites can't open `file:` addresses or fill the window with a
  `data:` one, or a `blob:` one that has no site. A `file:` page can open other files,
  in a new window too. The location bar refuses typed text with a scheme and no host,
  such as `mailto:me@example.com` or `paypal.com:signin@evil.com`, unless it is a host
  and port such as `localhost:8000`, and any address with a user name or password. The
  console refuses pasted text, and more than 32 characters at once from an IME, until
  the user types `allow pasting`.
- Preferences for invalid certificates. Without `network_certificate_error_override_enabled`,
  which is on by default, the page for one can't be used to accept it.
  `network_certificate_error_override_local_enabled`, off by default, then still allows it
  for this computer, private and link-local IP addresses, and `.local`, `.home.arpa` and
  `.internal` names, and only there. A name without a dot, such as `router`, doesn't
  count: the system's resolver may add the network's search domain to it and reach a
  public host. Neither allows it for a host on the HSTS list, from the preload list or a
  `Strict-Transport-Security` header: see Security.
- The `network_file_urls_from_web_enabled` preference, on by default. Without it, websites
  can't load `file:` URLs, and nothing can load one that names another computer. The
  embedder's reload of a `file:` page still loads it after it showed an error page,
  when the embedder or a `file:` page opened it, but not when a website navigated to it.
- The `network_enforce_tls_local_network` preference, on by default. Without it,
  `network_enforce_tls_enabled` leaves out private and link-local IP addresses, names
  without a dot that are not top-level domains, and `.local`, `.home.arpa` and `.internal` names.
- The `network_enforce_tls_other_ports` preference, on by default. Without it,
  `network_enforce_tls_enabled` leaves alone an address with a port other than 80, such
  as `http://example.org:8080/`, since the server rarely serves TLS on that port. The
  HSTS list still upgrades it. Both editions of `satellite-chrome` turn it off.
- `EmbedderToConstellationMessage::NavigateFromDevtools`, which the developer tools now
  send to the constellation, rather than to the page's content process, to navigate or
  reload a page. `satellite::devtools::start_server` takes the constellation's sender.
- `NavigationRequest::is_for_main_frame`, `NavigationRequest::is_from_file_page`, which
  says whether a `file:` page started the navigation, even one that opens a new webview,
  or the user did, through a reload or the developer tools, for the main frame. The
  constellation decides this from what it knows itself: the URL of the document that
  started the navigation, or of the parent of a frame or the opener of a new webview
  while it still has its first `about:blank` page, and the reloads and
  developer-tools navigations that the user asked it for. What the page's content process
  says doesn't count,
  and `satellite::REMOTE_CONTROL_BUILT_IN`, which says
  whether the engine was built with the `devtools` or `webdriver` feature.
- The `network_cookies_block_third_party` preference, off by default. When it
  is set, cookies are not sent with or stored from requests to a site other
  than the one in the address bar, including requests from workers and
  WebSocket connections, and frames from other sites can't use
  `document.cookie` or the Cookie Store API. Such frames also can't register
  a service worker or find their site's registrations, since a service worker
  is first-party to its site and could pass them its cookies. Like the cookie
  checks, this is checked on every use, so it holds when the preference is set
  at runtime: a frame can no longer message or unregister a service worker it
  registered before, and gets no messages from it through the service worker
  API, though a `MessagePort` they exchanged earlier stays open. This stops
  trackers embedded across many sites, such as ad pixels and social media
  buttons, from using their cookies to follow you from one site to the next.
  It covers cookies and the service worker API only: third-party frames still
  share an unpartitioned HTTP cache, `localStorage`, IndexedDB, the Cache API,
  HTTP authentication and `BroadcastChannel`, so a page or service worker of
  the tracker's own site can still pass its cookies to them through those.
- A spike of WebExtensions support for content blockers, in the new
  `satellite-extensions` crate. It parses Manifest V3 manifests and
  `declarativeNetRequest` rulesets, and it accepts the `webRequestBlocking`
  permission, which Chrome refuses in Manifest V3, with no limit on the
  number of rules other than Chrome's 1,000 `regexFilter` rules per
  extension. `net` asks the installed extensions about each `http`,
  `https`, `ws` and `wss` request before Fetch's own checks, so a rule can
  block, upgrade or redirect it, and Content Security Policy, mixed content
  and the redirect limit apply to the target. Redirects go only to `http`,
  `https`, `ws` and `wss` URLs, and the target is checked by the
  extensions again. WebSocket requests can be blocked but not yet
  redirected. Blocking listeners exist in the crate but
  have no public API, since extension JavaScript cannot run yet.
  Rules are indexed by URL token and matched without regular expressions or
  backtracking. In the crate's benchmark, a synthetic list of 320,000 rules,
  a request takes under a microsecond.
- Installing extensions from the Chrome Web Store, through the new
  `Servo::extension_manager()`. `install_from_chrome_web_store` takes an
  extension id or store page, downloads the CRX3 package through Satellite's own
  network stack, checks its RSA and ECDSA signatures and the store's
  publisher signature, and installs its `declarativeNetRequest` rules.
  Installed extensions do not see the download, as in Chrome.
  `install_crx` installs a package from bytes. An older version of an
  installed extension is refused. uBlock Origin Lite installs with 18,141
  active rules.

### Changed

- Merged upstream Servo `main` up to commit `8866150d6dc` (dated 2026-12-11).
  Embedders will notice:
  - `Opts::config_dir` and `Opts::temporary_storage` are replaced by
    `Opts::storage_directory` (local storage, IndexedDB, cookies, HSTS and
    HTTP authentication) and `Opts::cache_directory` (the HTTP disk cache). When
    either is `None`, a temporary directory is used for the session.
  - `Opts::local_script_source` is now `Opts::local_script_source_override`,
    and unminified sources go to the new `Opts::unminification_output_directory`
    (a temporary directory when unset).
  - The encrypted cookie jar, the HTTP authentication cache and the HSTS list
    are kept in the storage directory, and only when that directory is
    persistent: a session with a temporary directory writes none of them to
    disk. Setting `storage_directory` to a former `config_dir` keeps its
    cookies, HTTP authentication cache, HSTS list and `localStorage` (the
    cookie jar's key in the credential store is tied to the directory's
    path). IndexedDB data is not carried over: it moved from
    `clientstorage/default_v1` to `client-storage-v1`.
  - The C API follows: `servo_options_set_config_dir` and
    `servo_options_set_temporary_storage` are replaced by
    `servo_options_set_storage_dir` and `servo_options_set_cache_dir`.
  - Preferences: `dom_cookiestore_enabled` is gone and the Cookie Store API is
    always exposed. `network_http_cache_disabled` is now
    `network_http_cache_enabled` (inverted), and `network_http_disk_cache`
    (a path) is now `network_http_disk_cache_enabled`, off by default; the disk
    cache lives in the cache directory. New: `dom_speech_synthesis_enabled` and
    `layout_css_anchor_positioning_enabled`.
  - Stylo, selectors and servo_arc come from a git revision of
    `servo/stylo` until its next crates.io release.
  - New modules: `satellite::speech_traits`, `satellite::vedro`,
    `satellite::vedro_types` and `satellite::webrtc`.
- WebGL 2 reports `MAX_COLOR_ATTACHMENTS` as no more than `MAX_DRAW_BUFFERS`,
  with or without fingerprinting protection, so that every color attachment
  can be cleared before its first use. On drivers that offer more color
  attachments than draw buffers, the extra attachments are no longer
  available.
- The engine is one crate, `satellite`. Each of these packages is a module of it,
  named after its crate without the `servo_` prefix (`satellite::url`,
  `satellite::script`, ...), and is no longer published or built on its own:
  servo-layout, servo-layout-api, servo-script, servo-script-traits,
  servo-script-bindings, servo-script-webcrypto, servo-script-webgpu,
  servo-constellation, servo-constellation-traits, servo-metrics, servo-net,
  servo-net-traits, servo-paint, servo-devtools, servo-devtools-traits,
  servo-canvas, servo-canvas-traits, servo-webgl, servo-webgpu, servo-webxr,
  servo-fonts, servo-storage, servo-bluetooth, servo-bluetooth-traits,
  servo-webxr-api, servo-webdriver-server, servo-wakelock, servo-paint-api,
  servo-default-resources, servo-media, servo-media-gstreamer-render-unix,
  servo-embedder-traits, servo-profile, servo-profile-traits, servo-pixels,
  servo-fonts-traits, servo-storage-traits, servo-webgpu-traits,
  servo-background-hang-monitor, servo-background-hang-monitor-api,
  servo-media-audio, servo-media-player, servo-media-webrtc,
  servo-media-gstreamer-render, servo-xpath, servo-url, servo-timers,
  servo-media-streams, servo-media-traits, servo-geometry, servo-base,
  servo-config, servo-malloc-size-of, servo-webvtt, servo-svg,
  servo-hyper-serde, servo-allocator and the servo-media backends (auto,
  dummy, GStreamer, OHOS, thread). `satellite`'s
  features and public API keep their names and effects, with these exceptions:
  - The implicit `servo-bluetooth-traits` feature is gone. Use `bluetooth`.
  - servo-allocator's `use-jemalloc` and `allocation-tracking` features are
    `satellite` features of the same names. servo-webvtt's test helpers are behind
    `satellite`'s `test-util` feature.
  - `satellite::media_auto` picks the GStreamer backend only when `media-gstreamer`
    is on, including on Android, and the dummy backend otherwise.
  - Log targets of engine code gain a `satellite::` prefix, for example
    `satellite::net::http_loader` in place of `net::http_loader`. Update
    `RUST_LOG` filters.
- The media examples package is renamed from `servo-media-examples` to
  `satellite-media-examples`.
- The C API package is renamed from `servo-capi` to `satellite-capi`. Its library
  is `satellite_capi` (`libsatellite_capi.so`, `satellite_capi.dll`, `libsatellite_capi.dylib`) and
  its header is installed as `satellite/satellite_capi.h`, in place of `servo_capi` and
  `servo/servo_capi.h`. The C functions and types keep their names. Its test
  package is `satellite-capi-tests`.
- The procedural macro packages servo-dom-struct, servo-jstraceable-derive,
  servo-deny-public-fields, servo-config-macro, servo-media-derive and
  servo-tracing are merged into one `satellite-macros` package. `satellite::servo_tracing`
  is now `satellite::tracing_macros`, and its attributes are written
  `#[satellite_macros::instrument]` in place of `#[servo_tracing::instrument]`.
- `#[derive(MallocSizeOf)]` comes from `satellite-macros` in place of the
  malloc_size_of_derive crate, and implements `satellite::malloc_size_of`'s traits.
  A crate outside `satellite` that derives it must have `use satellite::malloc_size_of;`
  at its root.
- The lint CI job runs clippy on tests, benchmarks and examples too
  (`scripts/lint.sh --all-targets`), and the existing lints in them are fixed.
  Test crates allow `clippy::redundant_clone`: dropping the last `WebView` or
  delegate handle closes the webview, so a clone clippy calls redundant can
  keep a test's webview alive.
- The experimental `llm` feature uses llama-rs 0.24. llama-rs now falls back to the
  CPU by itself when a GPU can't start the model or a CUDA library is missing,
  so `LlmProcess::start` no longer restarts the child on the CPU.
  `LlmProcess::wait_until_ready` returns the name of the backend that runs
  inference, such as `cuda`, `metal` or `cpu`.
- Dependencies are upgraded to their latest releases, including semver-major
  updates such as syn 3, nix 0.32, urlpattern 0.6, vello_cpu 0.4,
  zbus 6, accesskit 0.25 and egui 0.38 (for satellite-chrome). A few stay behind
  until their dependents catch up: icu 2.1, glow 0.17, gleam 0.15,
  parking_lot 0.12, num-derive 0.4, uuid 1.26 and windows-sys 0.61.
- The `satellite` crate re-exports accesskit, which is now 0.25. Embedders need an
  AccessKit platform adapter built for accesskit 0.25, and should use
  `accesskit::TreeInfo` (`accesskit::Tree` is now a deprecated alias).
- The persistent cookie jar is now stored encrypted, as `cookie_jar.pq` in the
  config directory, in place of plaintext `cookie_jar.json`. Each save uses a
  fresh ML-KEM-768 encapsulation and AES-256-GCM. The ML-KEM key is kept in
  the system credential store (Keychain on macOS and iOS, Credential Manager
  on Windows, the freedesktop Secret Service on Linux and the BSDs), never in
  the profile directory. An existing `cookie_jar.json` is read once and
  deleted at exit. Without a credential store, cookies last only for the
  session. A jar that can't be read for a reason that may pass (keyring
  locked or absent) is kept and not overwritten; one that can never be read
  is moved to `cookie_jar.pq.unreadable-*`.
- `localStorage` is now kept in one encrypted key-value store per profile, in
  the `kv` directory of the config directory, in place of a plaintext SQLite
  file per origin and `localstorage.json`. Entries are encrypted with
  AES-256-GCM, and origins and key names are hidden. The data key is sealed
  with ML-KEM-768, whose private key is in the system credential store.
  Changes are committed in the background about once a second, so `setItem`
  no longer waits for the disk, but a crash can lose the last second or so.
  Without a credential store, or while another process has the profile open,
  `localStorage` lasts only for the session. The store starts opening at
  startup; if the credential store is locked and not unlocked within five
  seconds, `localStorage` lasts only for that session. Data from before this change is
  not imported, and the old files are left in place: delete `webstorage/` and
  `localstorage.json` from the config directory to remove them. Clearing a
  site's data also removes it from those files, unless `localstorage.json` is
  damaged, and when the store can't be opened, from the store once it next can.
- IndexedDB databases are now kept in encrypted redb files
  (`indexeddb.redb`) in place of SQLite. The whole file is encrypted below
  redb, page by page, with AES-256-GCM, so keys stay in order for ranges and
  cursors while nothing is readable on disk. Each database's key is derived
  from one data key per profile, kept in `client-storage-v1/indexeddb-key`
  and sealed with ML-KEM-768 under the `org.satellite.indexeddb` entry of the
  system credential store; temporary storage, which includes private
  browsing, gets a key that is never written down. Without a credential store,
  IndexedDB can't open a database, except in such storage. A key that the
  credential store can't open is moved aside to `key.pq.unreadable-*` and
  `key.id.unreadable-*` and replaced, never deleted, since a locked credential
  store may answer as if it had no key. A database that can't be read with its
  key, because it is damaged or its key was replaced, is moved aside to
  `indexeddb.redb.unreadable-*` and starts over empty. Existing SQLite
  databases are neither imported nor removed.
  `cookie_jar_crypto::delete_key` also removes the IndexedDB key, which
  `storage::delete_indexeddb_key` removes on its own.
- An IndexedDB read/write transaction's changes, the key generators it moved
  included, are now written all at once when it commits, and dropped when it
  aborts. An aborted upgrade transaction undoes everything it changed, records
  included, also when its page goes away while its requests run, or when the
  browser exits or crashes before it ends, and no longer holds up later
  transactions. When an upgrade can't be started or made durable, the open
  request fails, and the database is opened again by the next one.
- IndexedDB transactions that overlap no longer generate the same key for two
  records of an object store with an in-line key generator, which made one
  replace the other. A key generator never goes back below what another
  transaction committed when a transaction aborts or commits after it.
- IndexedDB indexes now hold their records: a put stores the record's index
  keys, including each key of a `multiEntry` index, a `unique` index rejects a
  second record with the same key with a `ConstraintError`, and cursors opened
  on an index walk it in index key order. An index created on a store that
  already has records is filled in for them, and if it is `unique` and two of
  them have the same key in it, the upgrade transaction aborts with a
  `ConstraintError`.
- Temporary data directories, which hold what private browsing stores in
  IndexedDB and what a session without a `storage_directory` stores, are named
  `satellite-data-*`. One that a crash left behind is removed the next time the
  browser starts, unless another process is using it.
- `localStorage` in private browsing is never written to the profile, and with
  `temporary_storage` set, `localStorage` is no longer kept in it, though
  clearing a site's data still removes what it has stored there.
- Reading `localStorage` no longer lists the origin among those with local
  storage; only writing does.
- `cookie_jar_crypto::delete_key` also removes the key of the profile's
  `localStorage`.
- A damaged `localstorage.json` no longer crashes the storage thread when a
  site's data is cleared.
- Commit messages follow Conventional Commits (`type(scope): summary`) in
  place of Servo's `component: Summary` style, checked by commitlint on every
  pull request.
- The project is now called Satellite, after the Satellite of Love. It was
  called Crow for a short time after the fork, and everything named `crow` is
  renamed with no compatibility aliases: the crates, the C header
  (`satellite/satellite_capi.h`), the `SATELLITE_*` environment variables, the
  log target prefix, and the cookie jar's file marker and keyring entry.
- The embedding crate `servo` is renamed to `satellite`, so embedders write
  `use satellite::{...}`. The internal `servo-*` crates, the `Servo` and
  `ServoBuilder` types, and the C API symbols keep their names.
- The default user-agent string reports `Satellite/<version>` in place of
  `Servo/<version>`, and devtools reports the brand name `Satellite`.
- The GitHub repository moved from `quinnjr/servo` to `quinnjr/satellite`, and its
  default branch is `develop`.
- The README and `CONTRIBUTING.md` describe Satellite as an AI-assisted fork of
  Servo that is not intended to be upstreamed.
- Contributor documentation is rewritten for the fork: git-flow branching,
  one git worktree per branch, and pull requests against `develop`.
- Worktrees now live in `.worktrees/` at the root of the main checkout, in
  place of a `servo-worktrees` directory next to it. Git ignores `.worktrees/`.
- The `js` dependency is the in-tree `satellite-js` crate (`src/js`) in place
  of `mozjs`. It keeps the types, rooting, and value tagging that the DOM
  bindings use, and re-exports the Spacey engine. Every function that called
  into SpiderMonkey is a `todo!()`, so loading any page panics.
- The build scripts build the `satellite` crate with the engine features that
  servoshell used to enable (`background_hang_monitor`, `bluetooth`,
  `default_web_features`, `gamepad`, `testbinding`, and `media-gstreamer`).
- Builds, checks, lints, and tests run through bash scripts in `scripts/`
  (`build.sh`, `check.sh`, `clippy.sh`, `fmt.sh`, `lint.sh`, `test-unit.sh`,
  `doc.sh`, `clean.sh`, `bootstrap.sh`) in place of `./mach`. They support
  Linux, macOS, and WSL. Each has a PowerShell version (`build.ps1` and so on)
  with the same flags, for Windows. `bootstrap.ps1` installs the winget
  packages and GStreamer that `./mach bootstrap` installed. The PowerShell
  scripts have not been tested on Windows yet.
- `scripts/lint.sh` replaces `./mach test-tidy`. It checks formatting with
  `cargo fmt` and `taplo`, and runs clippy with `-D warnings`.
- The `script_bindings` build script finds Python through the `PYTHON3`
  environment variable, then `python3`, then `python`. It no longer uses `uv`.
- CI runs the Linux unit tests and the lints on pull requests and pushes. The
  merge queue and manual runs add macOS arm64, the MSRV build, and the C API
  tests.
- CI runs on pushes to `develop` as well as `main`.
- The minimum supported Rust version is 1.100, up from 1.88.0, and the
  pinned toolchain is 1.100.1, up from 1.99.1. Run `scripts/bootstrap.sh` after
  updating to rebuild `crown` for the new toolchain.
- SVG images are parsed and rasterized by
  [skia-rs](https://github.com/quinnjr/skia-rs) in place of `resvg`, `usvg`
  and `tiny-skia`. Visible differences: an SVG with no size and no `viewBox`
  is 300x150, as in other browsers; SVG text has no shaping or per-character
  font fallback; filter primitives other than `feGaussianBlur`, `feOffset`
  and `feDropShadow` are ignored, as is a filter with more than 16
  primitives; gzipped `.svgz` is not decoded; an SVG whose width or height
  is 0 is not drawn; elements nested deeper than 128 levels make the image
  fail to load; an embedded `<image>` is drawn only when it is a PNG, JPEG
  or GIF of at most 2^25 pixels; and a `<style>` sheet keeps at most 1024
  rules, ignoring selectors with more than 32 parts. Rasterizing one SVG image stops after two seconds or a fixed
  amount of pixel work, leaving out the elements not drawn by then, so a
  hostile document cannot occupy the engine indefinitely.
- `FontResolver` in `servo-net-traits` no longer uses `usvg` types. It takes
  an `SvgFontRequest` and returns an `SvgFontFace`: the font file, shared
  rather than copied, and the face's index in it.
- The engine crates moved from `components/` to `src/`, each at the same
  relative path, so `components/script` is now `src/script`. Crate names are
  unchanged. Upstream Servo still uses `components/`.

### Removed

- The `vello` feature and the vello canvas backend, which upstream Servo
  removed. Canvas uses vello_cpu.
- SpiderMonkey (`mozjs`), and the `debugmozjs`, `jitspew`, `js_jit`, and
  `profilemozjs` features of the `satellite` crate that configured it.
- Support for Intel Macs (`x86_64-apple-darwin`). macOS CI runs on Apple
  Silicon only, and nothing tests Intel builds any more.
- The servo-media-gstreamer-render-android package. Nothing used it: the
  GStreamer backend isn't built on Android.
- `./mach` and all Python build tooling: the `python/` directory, the `uv`
  environment (`pyproject.toml`, `uv.lock`, `.python-version`), and the Python
  scripts in `etc/`. A system `python3` is still needed at build time, for the
  WebIDL bindings generator and Stylo.
- The tidy linter's checks for license headers, WebIDL files, `Cargo.lock`,
  specification links, shell scripts, and `cargo deny`.
- Windows CI, and the build instructions for Android and OpenHarmony. The
  scripts don't set up cross-compilation.
- The `try` workflows, the coverage job, and the book export workflow.
- Mobile testing. Satellite now focuses fully on desktop development, and
  desktop stability is the primary driver of when it is ready to ship. This
  removes the test setup for Android and OpenHarmony devices: the OpenHarmony
  test group and test filter in `.config/nextest.toml`, and the Android and
  OpenHarmony skip of the Stylo `properties_list_json` test.
- The mach commands `update-wpt`, `update-webgl`, `update-webgpu`,
  `update-hsts-preload`, `update-pub-domains`, `clean-nightlies`,
  `clean-cargo-cache`, `coverage-report`, `rustc`, `cargo-fix`, `fetch`, and
  `try`, and the sanitizer and coverage build modes.
- The `.servobuild` configuration file. Set `RUSTFLAGS` or pass cargo
  arguments to the scripts instead.
- The scripts that generated `unicode_block.rs`, `full_width.rs`, and the
  cookie tests in `src/net/tests`. Those files are now maintained by
  hand.
- servoshell, the browser application, and everything that existed only for
  it. The repository builds the engine as a library, and the Web Platform
  Tests can no longer be run here.
- The dev container setup.
- `.github/FUNDING.yml` and `.github/CODEOWNERS`, which named the Servo
  project's funding accounts and reviewers.
- Unused license, duplicate-crate, and advisory exceptions in `deny.toml`.

### Fixed

- An invalid certificate from an IPv6 address shows the page for an invalid certificate,
  with its button, instead of a plain network error.
- "Allow certificate temporarily", on the page for an invalid certificate, works again. It
  accepts the certificate for that host only (on any of its ports, as Chrome does), not
  for every host that presents it, and only from the top-level page for that host, and
  only a certificate that the host presented and that failed verification, not one that
  the page sends of its own choosing. The page now has the address that failed, with its
  fragment, not the one where the navigation started, so after a redirect it accepts the
  certificate for the host that presented it, and the reload after accepting returns to
  the same place (such as `https://192.168.1.1/#/settings`). It works in multiprocess
  mode too, where it never did. The network side makes a random token for each
  certificate that it offers with the error of a top-level navigation, which only the
  page for that error gets, and the page sends
  it as the query of its request to `chrome:allowcert`; each token works once. Embedders
  with their own `BadCertHTML` resource must use the new `${token}` placeholder, in place
  of `${secret}`, and send `chrome:allowcert?${token}` with no body. The engine never reads
  the body of a `chrome:allowcert` request, and any request without a valid token fails
  like one for an unknown scheme, so no page can hold up the network by sending a body that
  never ends.
- A certificate that failed verification is no longer kept for its host until a request's
  error takes it: the error of the connection that it failed on carries it. Another request
  to the host that failed at the same time, such as a `fetch()` or a WebSocket that a page
  keeps reopening, took it first, and the top-level navigation to the host showed a network
  error in place of the page for an invalid certificate. A WebSocket's failure also left
  its certificate for a later error of the host to offer, and a page that connected to many
  hosts grew the list.
- "Open link in new webview" and middle-clicking a link on a `file:` page open the link,
  even a `file:` one, as following the link in place does; a web page's link still can't
  open a file. A navigation from the developer tools may open a `file:` address, as one
  typed in the location bar may.
- The pages for a network error or an invalid certificate escape the reason that they
  show, which can quote what a server sent. The crash page shows its details as plain
  text, as before.
- `0.0.0.0`, `::` and `localhost.` count as this computer, like `localhost`, so enforced
  TLS leaves them out unless `network_enforce_tls_localhost` is set.
- WebGL 2 `readPixels` into an array could make the WebGL thread write past
  its buffer when an earlier `readPixels` into a pixel pack buffer had set
  `PACK_ROW_LENGTH`, `PACK_SKIP_ROWS`, or `PACK_SKIP_PIXELS`. Web content could
  use this to corrupt memory.
- WebGL 1 `readPixels` with a negative `y` put rows at the wrong offset when
  `PACK_ALIGNMENT` padded them.
- `toDataURL` and `toBlob` of a WebGL 2 canvas returned the wrong image while a
  pixel pack buffer was bound.
- `toDataURL` and `toBlob` of a WebGL canvas returned the contents of the bound
  framebuffer object, at its size, instead of the drawing buffer, and
  failed after `readBuffer(NONE)` on the default framebuffer.
- WebGL 2 `readPixels` and `copyTexImage2D` checked the framebuffer bound to
  `DRAW_FRAMEBUFFER` instead of `READ_FRAMEBUFFER`, which they read from.
- WebGL 2 `getParameter` for `PACK_ROW_LENGTH`, `PACK_SKIP_ROWS`, and
  `PACK_SKIP_PIXELS` returned 0 instead of the values the page set.
- Resizing a WebGL 2 canvas bound the draw framebuffer for reading too, so
  later reads came from the wrong framebuffer.
- WebGL 2 `getParameter(DRAW_BUFFER0)` on the default framebuffer returned its
  read buffer, and `getParameter(IMPLEMENTATION_COLOR_READ_FORMAT)` and
  `IMPLEMENTATION_COLOR_READ_TYPE` checked the draw framebuffer's completeness.
- An integer preference above `i64::MAX`, given as JSON or a string, was read
  as a float and could not be set.
- A float preference given as an integer, as JSON or a string, could not be
  set.
- WebGL 2 `getBufferSubData` now fails with `INVALID_OPERATION` for
  `TRANSFORM_FEEDBACK_BUFFER` while any transform feedback is active.
- `@font-face` `local()` sources now match an installed face by its full
  font name or PostScript name, ignoring ASCII case, as the specification
  requires, rather than by family name.
- On Android and OpenHarmony, every face of a font collection (`.ttc`), such
  as the Noto CJK families, was loaded as the collection's first face, so text
  in those families was drawn with the wrong face and `local()` could not find
  the later faces by name. Android now reads the `index` of each `<font>` in
  `fonts.xml`, and OpenHarmony records the index of each face it finds.
- `getImageData` of a rectangle that runs past the canvas edge returned
  its pixels packed at the start of the result, and `putImageData` put
  pixels at the wrong place when the dirty rectangle or the canvas edge
  clipped them. Each pixel is now at its place.
- WebGL 2 `copyTexImage2D` and `copyTexSubImage2D` now fail with
  `INVALID_OPERATION` after `readBuffer(NONE)` on the default framebuffer.
- `putImageData` now throws an `InvalidStateError` for image data whose
  buffer is detached, as the specification requires, rather than reading
  an empty buffer.
- Shared workers are now partitioned by top-level site also when the
  top-level document is in another process.
- WebGL 2 `pauseTransformFeedback` now pauses: it set the wrong flag, so
  `resumeTransformFeedback` and binding another transform feedback object
  while paused failed with `INVALID_OPERATION`.
- WebGL 2 `deleteTransformFeedback` no longer unbinds the current
  transform feedback object when another one is deleted.
- WebGL 2 now models the default transform feedback object:
  `bindTransformFeedback(TRANSFORM_FEEDBACK, null)` and deleting the bound
  object bind it, and `beginTransformFeedback` works on it rather than
  failing with `INVALID_OPERATION`. Binding fails while the current object
  is active and not paused.
- WebGL 2 `readPixels` could crash the content process when large
  `PACK_ROW_LENGTH` and `PACK_SKIP_ROWS` values made its offsets overflow,
  or, with overflow checks on, when `x` or `y` was `-2147483648`. The same
  origin no longer crashes `getImageData` or WebGL 1 `readPixels` either,
  nor does a width or height of `-2147483648` crash `getImageData` or
  `putImageData`.
- WebGL 2 `readPixels`, `bufferData`, `bufferSubData`, `getBufferSubData`, and
  texture uploads with a source offset crashed the content process when given
  a `DataView`. A `DataView` now counts as bytes.
- WebGL 2 `readPixels`, `copyTexImage2D`, and `copyTexSubImage2D` from a
  framebuffer with a multisampled renderbuffer now fail with
  `INVALID_OPERATION`, as the specification requires, instead of sending the
  read to GL.
- Largest Contentful Paint reports each candidate once. Every frame rendered
  after a click or scroll halted it reported the last candidate again, and a
  frame that painted nothing larger dropped the current candidate, so a smaller
  element painted later was reported as the largest.
- Largest Contentful Paint and Container Timing measure paints against the
  current viewport, not the size it had at the first paint, so content a resize
  brings into view is reported. A document that is not eligible for paint
  timing, such as a cross-origin iframe, no longer keeps a record of every image
  and text element it lays out in every frame it renders.
- Paint timing forgets elements that have left the page's flat tree (removed,
  adopted into another document, or no longer slotted) by the time the page
  next lays out. One that comes back later can be reported again. An element
  moved, or still slotted after a slot change, is not reported again. Every element
  ever painted was remembered, by its address, for the life of the page, so a
  page that kept adding elements grew without bound, and a new element that
  reused a removed one's address could never become the largest contentful paint
  or add to a container's painted area, or took over its first render time.
- A page whose viewport `<meta>` tag sets an initial scale could keep reporting
  the unscaled visual viewport (`visualViewport.width` and `height`) when the
  scale was applied before the page was shown.
- Largest Contentful Paint compares content in a same-origin iframe with the
  top-level page's visual viewport, as the specification says, instead of the
  iframe's own viewport: an image that fills an iframe is now a candidate.
- Container Timing is not reported for documents that are not eligible for
  paint timing, such as cross-origin iframes, like the other paint timings.
- The incremental WebVTT parser (`parse` in chunks; track loading uses
  `parse_sync` on the whole file and was not affected) gives the same cues as
  parsing at once. A CRLF split between two chunks no longer ends the cue
  early, even when the LF is a chunk of its own, an error such as an invalid header is final for later chunks, and only
  the first character of the input can be a BOM to skip.
- `scripts/fuzz.sh` and `scripts/fuzz.ps1` build the fuzz targets for the
  host target. A cargo-fuzz installed with cargo-binstall is a musl build,
  which built them for musl by default, and the sanitizers refuse its
  statically linked libc: the nightly fuzz workflow had never built.
- `scripts/bootstrap.sh` no longer stops on Ubuntu 26.04, where apt still
  knows `libgstreamer-plugins-good1.0-dev` but can't install it. It now leaves
  out the packages that apt says it has no candidate for or can't find, and
  installs `libgstreamer-plugins-extra1.0-dev`, which replaces it, where that
  exists. Any other apt problem, such as a dependency conflict, still stops
  the install with apt's own error.
- Unit tests pass the engine features when the `satellite` crate is among the
  packages under test, so they cover WebGL, WebGPU and the other optional
  features again. The other scripts do the same: with `-p`, the features go to
  the `satellite` crate as `satellite/<feature>` when it is one of the packages.
- Code that clippy rejects under Rust 1.100.1: redundant clones, `if` blocks
  that only return `true` or `false`, two index loops, and lint expectations
  that no longer apply. Behaviour is unchanged.

### Security

- The token that accepts an invalid certificate went with the error of every request that
  the certificate failed for, including a page's own `fetch()`, XHR and images. A
  compromised content process could have fetched a host, read the token and accepted the
  certificate without the user seeing anything. Only the error of a top-level navigation
  now has a token; any other request's error has none.
- A host on the HSTS list, from the preload list or a `Strict-Transport-Security` header,
  showed "Allow certificate temporarily" on a certificate error. It now fails hard, with
  no way past the page (RFC 6797, section 12.1), and a certificate accepted before the host
  joined the list no longer works for it. `network_enforce_tls_enabled` is the user's
  setting, not the site's, so the page for an address that it upgraded keeps the button.
  A `Strict-Transport-Security` header that comes over a connection that only the user's
  acceptance of the certificate for that host let through is ignored (RFC 6797, section
  8.1), so accepting one doesn't lock the host out. Another host that presents the same
  certificate without an error still sets HSTS.
- The HSTS preload list's entries for a whole top-level domain, such as `app` and `dev`,
  with their subdomains, were never applied: `http://www.example.app/` was not upgraded.
  Every suffix of a host is now checked, down to its top-level domain.
- A host written with a trailing dot, such as `servo.org.`, names the same host, but the
  HSTS list didn't match it: `http://servo.org./` was not upgraded, and a
  `Strict-Transport-Security` header from `example.org.` was stored under a name that
  nothing looked up. The HSTS list now ignores one trailing dot when it looks a host up,
  and stores a host without it. rustls already drops the dot from the name that it
  verifies, so the certificate checks now compare the hosts of URLs without it too: the
  page for an invalid certificate of `https://example.org./` can accept it, and a
  connection through that acceptance still ignores the host's HSTS header.

- serde_json is raised to 1.0.157, which fixes RUSTSEC-2026-0649 (a
  `RawValue` deserialized from a map skips JSON validation) and
  RUSTSEC-2026-0650 (parsing a `Value` from untrusted input can overflow the
  stack).
- zbus 6 drops `zvariant`, `zvariant_derive` and `zbus_names`, which are
  unmaintained (RUSTSEC-2026-0370, -0371 and -0372).
- p521 is raised to 0.14.1, with ecdsa 0.17.1, which fixes RUSTSEC-2026-0662:
  signing with a P-521 key through the digest or prehash signing APIs could
  leak the private key.
- rusqlite is raised to 0.43, which bundles SQLite 3.54. Older bundled
  SQLite could return uninitialized memory when it opened a database whose
  `-wal` file has a different page size (RUSTSEC-2026-0459). The HTTP disk
  cache and IndexedDB open such files from the profile directory. The
  `sea-query-rusqlite` crate, which held rusqlite at 0.38, is replaced by a
  small binder in `crate::base::sqlite`.

[Unreleased]: https://github.com/quinnjr/satellite/compare/main...develop
