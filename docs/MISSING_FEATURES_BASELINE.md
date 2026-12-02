# Missing features: baseline before AI-assisted development

> **Note:** This document is pinned to the commit it audited. Paths in it use the
> `components/` directory, which has since been renamed to `src/`.

This document records what the engine was missing for HTML compatibility at the
point where this fork started using AI coding agents. It is a fixed reference
point. Later work can be measured against it, so don't edit the findings as
features land. Track progress in a separate document or in issues.

## Baseline

| | |
|---|---|
| Baseline commit | `1a23561f3fd` (2026-12-01), the last commit from upstream `servo/servo` before any AI-assisted change in this fork |
| First AI-assisted commit | `798dab2f9c7` (adds `AGENTS.md`) |
| Audited commit | `3ac05673207`. It differs from the baseline only in four documentation files (`AGENTS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`), so the engine code is identical. |
| Audit date | 2026-12-01 |

"HTML compatibility" here means the HTML Living Standard and the specifications
it depends on to render and run real pages: DOM, CSS, Fetch, storage, media, and
the related web APIs.

## How this was produced, and its limits

- The audit was **static**. Nothing was built and no tests were run. Runtime
  behaviour was not observed.
- It was carried out by AI agents reading the source code, the WebIDL files, the
  preference defaults, and the Web Platform Tests (WPT) expectation files. It
  describes the code as it stood before AI-assisted changes, but no human has
  verified it.
- **Every finding was checked twice.** A first pass listed the gaps. A second,
  independent pass then tried to disprove each claim against the code. Of 133
  claims, 99 were confirmed (2 of them with corrected line references), 24 were
  overstated, 8 were wrong, and 2 could not be settled by reading the code.
  This document contains the corrected wording. Where a point still needs a
  running engine to settle, the text says so.
- Absence claims ("no implementation") mean no matching code or WebIDL was found
  after searching several names and spellings.
- The style system (stylo) is an external dependency. It rejects some CSS
  values at parse time unless a stylo preference is set, and Servo sets only a
  few. Where that applies, the feature is noted as "rejected at parse time".
- Line numbers refer to the audited commit.
- Sizes are rough: **S** (days), **M** (weeks), **L** (months or a new subsystem).

### Preferences and experimental mode

Many features exist behind a preference that defaults to off
(`components/config/prefs.rs`). servoshell's
`--enable-experimental-web-platform-features` flag turns some of them on
(`ports/servoshell/prefs.rs:34-56`). "Off by default" below means off without
that flag. Features the flag enables are marked **(experimental flag)**.

## Test evidence

Each count is the number of test files with a recorded expectation of not fully
passing (`.ini` files under `tests/wpt/meta/`, not counting directory-level
`__dir__.ini` files). There are 20,604 in total. The "test files" column is an
approximate count of `.html`, `.htm`, `.xhtml`, `.svg`, and `.js` files in the
test directory, which includes support files.

| Area | Not fully passing | Test files (approx.) |
|---|---|---|
| css | 10,549 | 39,700 |
| html | 3,417 | 13,900 |
| svg | 1,205 | 2,600 |
| mathml | 342 | 880 |
| fetch | 308 | 675 |
| service-workers | 289 | 690 (directory is skipped, so these may be stale) |
| content-security-policy | 262 | 1,100 |
| dom | 213 | 885 |
| referrer-policy | 205 | 1,500 |
| IndexedDB | 198 | 245 |
| shadow-dom | 155 | 425 |
| webaudio | 154 | 380 |
| editing | 153 | 400 |

Within `html`: canvas 1,185; browsers (navigation and browsing contexts) 350;
forms 277; embedded content 229; dom 198; rendering 171; interaction 141;
syntax 112; scripting 111; editing 102.

Within `css`, the worst directories: css-grid 1,415 (924 are grid-lanes);
css-break 894; css-writing-modes 864; css-overflow 669; css-gaps 586;
css-text 567; CSS2 399; css-flexbox 304; css-transforms 303.

### Areas not tested at all

`tests/wpt/include.ini` skips everything by default and enables 93 top-level
directories. These areas are not run, so the counts above understate the gap:

- **Explicitly skipped:** `service-workers`, `web-animations` (except
  interfaces), `webvtt` rendering, `html/cross-origin-embedder-policy`,
  `html/cross-origin-opener-policy`, shared array buffers, `cookies/samesite`,
  and these CSS directories: anchor-position, contain, counter-styles, multicol,
  ruby, page, printing, scroll-snap, scrollbars, scroll-anchoring, shapes,
  view-transitions, typed-om, highlight-api, scoping, viewport, zoom, and the
  flexbox, grid, and table parts of css-break.
- **Never enabled:** media-source, encrypted-media, navigation-api, webrtc,
  webcodecs, webtransport, storage, web-locks, permissions-policy, pointerlock,
  requestidlecallback, picture-in-picture, print, push-api, background-sync,
  file-system-access, speech-api, web-share, webusb, webhid, serial, webmidi.

## 1. Layout and rendering

Components: `components/layout`, `components/fonts`, `components/paint`,
`components/svg`.

### Lists, counters, generated content

- **CSS counters are not implemented, so every `<ol>` marker renders as "0."**
  `generate_counter_representation` assumes a value of 0
  (`components/layout/lists.rs:70`). `counter()`/`counters()` in `content` also
  give 0 (`components/layout/dom_traversal.rs:422`). **M**
- Nested quotes ignore depth (`components/layout/dom_traversal.rs:398`). **S**
- List-marker images only work with `url()`. Gradients, `image-set()`, and
  `cross-fade()` give no image (`components/layout/lists.rs:28-44`). **S**
- `::first-line` has no layout support. `::first-letter` is supported. **M**

### Layout modes

- **Multi-column:** no layout code. A multicol element only becomes a block
  formatting context (`components/layout/style_ext.rs:754`).
  `layout_css_columns_enabled` is off (experimental flag). **L**
- **Fragmentation, pagination, printing:** no implementation. **L**
- **Ruby:** not supported. `display: ruby*` is rejected at parse time, so ruby
  renders as plain inline text. **L**
- **MathML:** no MathML layout, only italic mapping
  (`components/layout/flow/inline/mathml_italics.rs`). `mathml_core_enabled` is
  off, and the experimental flag does not enable it. **L**
- **Writing modes and vertical text:** `layout_css_writing_mode_enabled` is off
  (experimental flag). Orthogonal flows are TODO
  (`components/layout/flow/mod.rs:1940`). **L**
- **Anchor positioning:** not supported. The properties are rejected at parse
  time. **L**
- **Container queries:** `layout_css_container_queries_enabled` is off, and
  `query_container_size` is a bare `todo!()`
  (`components/script/layout_dom/servo_dangerous_style_element.rs:467`). The
  experimental flag turns the pref on, which makes that panic reachable. **M**
- **`contain` and `content-visibility`:** not handled in layout
  (`components/layout/style_ext.rs:724`). **M**
- **`aspect-ratio` on non-replaced boxes:** gated off by
  `layout_css_aspect_ratio_enabled` (`style_ext.rs:1021`, experimental flag). **S**
- **Grid** (uses the Taffy library, always on):
  - no subgrid (`components/layout/taffy/stylo_taffy/wrapper.rs:291`);
  - min and max sizes are not passed to Taffy
    (`components/layout/taffy/layout.rs:193`, `:205`);
  - `overflow: auto` is treated as `scroll`
    (`components/layout/taffy/stylo_taffy/convert.rs:182`);
  - `grid-lanes` (masonry) is rejected at parse time and has no layout. **M**
- **Flexbox:**
  - not all alignment values are handled
    (`components/layout/flexbox/layout.rs:815`, `:1089`, `:1729`);
  - `visibility: collapse` items are not collapsed (`:1536`);
  - intrinsic inline sizing of column containers is approximate: it takes the
    largest item and does not distribute wrapped columns (`:434-470`). **M**
- **Not found in layout:** `text-overflow: ellipsis`, line-clamp, scroll snap,
  scrollbar styling, view transitions. **M each**

### Text and fonts

- No hyphenation and no `text-wrap: balance/pretty`. **M**
- Only `text-justify: none` is special-cased
  (`components/layout/flow/inline/mod.rs:1509`). **S**
- `font-display`, `size-adjust`, and the metric override descriptors are exposed
  through CSSOM and `FontFace`, but `components/fonts` never uses them. **M**
- Variable fonts are gated off by `layout_css_font_variations_enabled`
  (experimental flag). **S**
- `local()` matches family names instead of PostScript or full names
  (`components/fonts/font_context.rs:1128`). **S**

### Painting

- `clip-path` with `polygon()` or `path()`
  (`components/layout/display_list/clip.rs:110`) or `url()` (`:92`) is ignored.
  Circle, ellipse, `inset()`/rect, and box values work. **M**
- `mask-image` and `mask-border` are not painted
  (`components/layout/style_ext.rs:724`). **M**
- `filter: url()` (SVG filter references) becomes identity
  (`components/layout/display_list/conversions.rs:49`). **M**
- `background-clip: text` is not supported. It is rejected at parse time. **S**
- Perspective and 3D rendering contexts are partly TODO
  (`components/layout/fragment_tree/box_fragment.rs:692`). **M**
- `backdrop-filter` is implemented
  (`components/layout/display_list/mod.rs:1867`) but gated off by default
  (experimental flag). **S**

### HTML rendering

- **Inline SVG** is serialized, rasterized by `resvg`, and drawn as a replaced
  image. There is no live SVG layout or CSS-styled SVG. The `components/svg`
  crate is unused (`components/svg/Cargo.toml:10`). **L**
- **`<fieldset>`/`<legend>`:** UA stylesheet only
  (`components/layout/stylesheets/user-agent.css:403-414`). There is no
  legend-in-border layout. **M**
- **Date and time inputs:** only `type=date` gets text-field styling
  (`components/layout/stylesheets/servo.css:131`). Time inputs get no UA
  styling. There is no date or time picker. Whether these inputs show any
  editing UI could not be checked without running the engine. **M**

### Layout preferences off at baseline

All default to `false` in `components/config/prefs.rs:591-604`:
`layout_css_aspect_ratio_enabled`, `layout_css_backdrop_filter_enabled`,
`layout_css_columns_enabled`, `layout_css_container_queries_enabled`,
`layout_css_ellipse_corners_enabled`, `layout_css_font_variations_enabled`,
`layout_css_webkit_text_fill_color_enabled`, `layout_css_writing_mode_enabled`,
`mathml_core_enabled`.

The experimental flag enables all of these except
`layout_css_webkit_text_fill_color_enabled` and `mathml_core_enabled`.

## 2. DOM and HTML elements

Components: `components/script`, `components/script_bindings`.
`components/script` held 1,078 lines containing TODO, FIXME, or XXX at baseline
(`grep -rE "TODO|FIXME|XXX" components/script | wc -l`).

### Elements

- **`<object>` and `<embed>` are mostly stubs.** `data`, `contentDocument`, and
  `contentWindow` (object) and `src` (embed) are commented out in the WebIDL. No
  nested browsing context is created. The one exception is an `<object data>`
  with no `type`, which layout renders as an image
  (`components/layout/dom.rs:668`). **L**
- **`<img>` has no `loading`, `decoding`, or `fetchPriority`**
  (`HTMLImageElement.webidl`). `<iframe loading>` exists. **M**
- `<search>` and `<selectedcontent>` become `HTMLUnknownElement`
  (`components/script/dom/element/create.rs:493`). **S**
- `<iframe allow>` is commented out (`HTMLIFrameElement.webidl:14`). The
  recursive-src check only walks same-origin ancestors
  (`htmliframeelement.rs:547`), and the spec step is a TODO (`:173`). **M**
- `download` and `ping` on `<a>` and `<area>`, and `HTMLLinkElement.sizes`, are
  commented out. The "download the hyperlink" step is a TODO
  (`htmlhyperlinkelementutils.rs:637`). **M**
- `<meta http-equiv>` handles only `refresh`, `content-security-policy`, and
  `content-language` (`htmlmetaelement.rs:79-87`). **S**

### Forms

- **No validation UI.** `report_validity` prints to the console and focuses the
  field (`components/script/dom/form/validation.rs:79`). **M**
- `method=dialog` and `mailto:` submission are no-ops
  (`htmlformelement.rs:953`, `:985`). **S**
- `autocomplete` is commented out on input and textarea. It exists only on
  `<form>`. **S**
- `<datalist>` has no suggestion UI. Only `input.list` exists. **M**
- No date or time picker. `EmbedderControlRequest`
  (`components/shared/embedder/embedder_controls.rs:35`) has no variant for
  one. **M**

### Navigation and history

- **The Navigation API is missing entirely** (no WebIDL). **L**
- **The "allowed to navigate" check is missing**
  (`components/script/navigation.rs:398`). **M**
- Sandbox checks in target-name lookup are unimplemented
  (`windowproxy.rs:921-923`). **M**
- Ongoing-navigation tracking is partial. A per-window counter cancels pending
  form submissions (`window.rs:916`), but the tracking steps in `navigate`
  (`navigation.rs:478-481`, `:544`) are TODO. **M**
- `window.print()` is commented out (`Window.webidl:60`). **M**
- `history.scrollRestoration` is commented out (`History.webidl:13`). **S**
- `pagereveal` and `pageswap`: the handler attributes exist, but the events are
  never fired and there are no `PageRevealEvent`/`PageSwapEvent` interfaces. **M**
- Prompt to unload works for navigation (beforeunload plus an embedder
  message), but it is skipped in `document.open()` (`document.rs:7299`). **S**

### Scripting and workers

- **Service workers are off by default** (`dom_serviceworker_enabled`,
  `prefs.rs:494`). The experimental flag does not enable them. Even when on,
  `install` is never fired and `fetch` is a plain `Event`, not a `FetchEvent`.
  Only `activate` is dispatched. `clients`, `registration`, `skipWaiting`,
  `ready`, and `getRegistrations` are missing. **L**
- Worklets are off by default (`dom_worklet_enabled`). Only PaintWorklet
  exists. There is no AudioWorklet. **M**
- No `requestIdleCallback`. **S**
- XSLTProcessor is missing. **M**
- No speculative tree-building parser. A prefetch tokenizer (preload scanner)
  does exist (`components/script/dom/servoparser/prefetch.rs`). Performance
  only. **M**

### Editing and interaction

- **No drag and drop.** There is no `DragEvent` WebIDL, `draggable` is commented
  out (`HTMLElement.webidl:27`), and `dragstart` is never dispatched.
  `components/script/drag/` handles only text-selection drags. `DataTransfer`
  exists and backs the clipboard. **L**
- `execCommand` and `queryCommand*` are gated off by `dom_exec_command_enabled`
  (`Document.webidl:149-155`, `prefs.rs:470`). **M**
- `designMode` is commented out (`Document.webidl:148`). **M**
- **Autofocus on page load is not implemented.** `autofocus` is used only by
  the dialog and popover focusing steps. **M**
- `hidden=until-found` is missing. `hidden` is a boolean, and only an
  `onbeforematch` handler attribute exists. **M**
- Composition (IME) events are gated off by `dom_composition_event_enabled`. **M**
- `spellcheck`, `autocapitalize`, `autocorrect`, and `writingSuggestions` are
  commented out (`HTMLElement.webidl:28-31`). **S**
- No Pointer Lock. No find-in-page API. **M each**

### Commented-out WebIDL members (count per interface)

Counted as commented-out lines ending in `;`, with outliers checked by hand:
HTMLObjectElement 14 (13 without `legacycaller`), Window 11, Document 9,
HTMLFrameElement 9, HTMLMarqueeElement 9, HTMLTableCellElement 9, HTMLElement 7,
HTMLIFrameElement 6, ServiceWorkerGlobalScope 6, HTMLAreaElement 5,
HTMLEmbedElement 5, ServiceWorkerContainer 5.

## 3. Networking, storage, security

Components: `components/net`, `components/storage`, `components/constellation`.

### Fetch and HTTP

- **SameSite cookies are not enforced** (`components/net/cookie.rs:223`,
  `:379`). **M**
- No cookie partitioning (`cookie.rs:380`). **M**
- The HTTP cache is keyed by URL only, with no partitioning
  (`components/net/http_cache.rs:109`). It also lacks must-revalidate handling
  (`:662`), a full age calculation (`:451`), and combining of partial responses
  (`:188`, `:731`). A single partial response is served for range requests. **M**
- **No HTTP/3.** **L**
- **No downloads pipeline.** `Content-Disposition` is only parsed for multipart
  form data. **L**
- Mixed content checks exempt every request whose destination is `document`,
  without the "no parent browsing context" condition (TODO at
  `components/net/fetch/methods.rs:1276`, `:1310`). Iframe navigations are
  checked. **S**
- No 103 Early Hints. `Link:` response headers are processed
  (`components/script/dom/html/document_metadata/processingoptions.rs:376`),
  but only `rel=preload` is acted on. **M**
- `rel=preconnect` and `rel=dns-prefetch` are parsed but do nothing. **S**
- Fetch priority is ignored (`methods.rs:261`). **S**
- Fetch abort in HTTP-network fetch is incomplete
  (`components/net/http_loader.rs:1401`, `:1629`). **M**
- No `Clear-Site-Data` header handling. Only an embedder-facing clear function
  exists. **S**
- WebSocket has no permessage-deflate. **S**

### Security policy and process model

- **Multiprocess is off by default** (`components/config/opts.rs:249`), and so
  is the OS sandbox (`opts.rs:254`). Site isolation into separate processes only
  exists in multiprocess mode. In single-process mode, sites get separate
  event-loop threads. **L**
- **No COOP. COEP is partial:** the embedder policy is used in CORP checks
  (`http_loader.rs:2058`), but the `Cross-Origin-Embedder-Policy` header is
  never parsed, so the policy is always the default. `crossOriginIsolated` is
  absent. This blocks sites that depend on SharedArrayBuffer. **L**
- **No Permissions Policy.** `Document::allowed_to_use_feature`
  (`components/script/dom/document/document.rs:3734`, TODO at `:3748`) always
  allows features for fully active documents. Fullscreen uses an ad-hoc iframe
  attribute check. **L**
- No Origin-Agent-Cluster. **M**

### Storage

- **IndexedDB is off by default** (`dom_indexeddb_enabled`, experimental flag).
  Transaction abort is partial: key generators are restored, but rolling back
  the database changes is a TODO (`components/storage/indexeddb/mod.rs:774`).
  A multiEntry index key hits `unimplemented!`
  (`components/script/dom/indexeddb/key.rs:848`). **L**
- The Cache API is behind the service worker pref. **M**
- Web Storage is keyed by origin and not partitioned by top-level site. **M**
- No OPFS, File System Access, or Web Locks. Only the Entries API exists. **L**
- StorageManager is off by default (experimental flag). **S**

### Workers and background features

- **Service workers do not intercept fetches.** The "handle fetch" branch
  contains only comments (`http_loader.rs:903-947`). **L**
- No Push API or Background Sync. **L**

### Embedder and shell

- No date or time picker.
- No drag-and-drop events, and no drag input from the embedder.
- servoshell does not implement notifications (`show_notification` is not
  overridden).
- servoshell shows no beforeunload prompt. It does not implement
  `request_unload`, so the default is to allow.

### Preferences off at baseline

All default to `false` in `components/config/prefs.rs`:
`dom_serviceworker_enabled`, `dom_indexeddb_enabled`, `dom_permissions_enabled`,
`dom_notification_enabled`, `dom_geolocation_enabled`,
`dom_async_clipboard_enabled`, `dom_cookiestore_enabled`,
`dom_storage_manager_api_enabled`, `dom_credential_management_enabled`,
`dom_entries_api_enabled`, `dom_wakelock_enabled`, `dom_bluetooth_enabled`,
`dom_webrtc_enabled`, `accessibility_enabled`, `network_enforce_tls_enabled`.

The experimental flag enables six of them: async clipboard, entries API,
IndexedDB, notifications, permissions, and the storage manager API.

## 4. Media, graphics, and device APIs

Components: `components/media`, `components/webvtt`, `components/canvas`,
`components/webgl`, `components/webgpu`, `components/webxr`.

### Audio and video

- **No Media Source Extensions** (no WebIDL). Blocks most streaming video. **L**
- **No Encrypted Media Extensions.** **L**
- **No media on Android.** It always gets the dummy backend, even with the
  `media-gstreamer` feature (`components/servo/servo.rs:120-180`). OHOS uses its
  own backend. servoshell enables GStreamer by default on desktop, but
  embedders using the `servo` crate get the dummy backend unless they enable
  `media-gstreamer`. **L**
- No autoplay policy: `is_allowed_to_play()` always returns true
  (`htmlmediaelement.rs:972`). The sandbox flag for automatic features is
  honoured. **M**
- Media controls are a stopgap JS shim (`htmlmediaelement.rs:120`, `:354`; TODO
  at `:397`). **M**
- No picture-in-picture, `requestVideoFrameCallback`, or
  `getVideoPlaybackQuality`. **M**
- `<track>` reloading on `src` or mode change is TODO
  (`htmltrackelement.rs:552-558`). **M**
- The WebVTT parser skips `STYLE` and `REGION` blocks
  (`components/webvtt/src/lib.rs:357-360`). A `VTTRegion` interface exists. **M**
- No in-band text tracks. **S**

### Canvas

- 2D context: `filter`, `imageSmoothingQuality`, `isPointInStroke`,
  `drawFocusIfNeeded`, and `scrollPathIntoView` are commented out
  (`CanvasRenderingContext2D.webidl`). `createConicGradient`, `letterSpacing`,
  `wordSpacing`, `fontKerning`, `fontStretch`, `fontVariantCaps`,
  `textRendering`, and `isContextLost` are absent. **M**
- OffscreenCanvas is gated off by `dom_offscreen_canvas_enabled` (experimental
  flag). **S**
- Canvas accepts `colorSpace: "display-p3"` and `colorType: "float16"` and
  reports them back, but rendering ignores them. ImageData `rgba-float16` is
  commented out. **M**

### WebGL, WebGPU, WebXR

- WebGL2 is off by default (`dom_webgl2_enabled`, experimental flag).
  `texStorage3D` and one `texImage3D` overload exist. The other `texImage3D`
  overloads, `texSubImage3D`, `copyTexSubImage3D`, and the compressed 3D uploads
  are commented out (`WebGL2RenderingContext.webidl:320-363`). **L**
- 18 WebGL extensions are registered
  (`components/script/dom/webgl/extensions/extensions.rs:425-442`). **M**
- WebGPU is off by default (experimental flag). **S**
- WebXR layers are off (`dom_webxr_layers_enabled`). Core WebXR is on. **M**

### Other APIs

- **Web Animations is essentially empty.** `dom_web_animations_enabled` is off,
  and the experimental flag does not enable it. Every `Animation` member except
  `effect` and `timeline` is commented out, and so is `getAnimations()`
  (`Animatable.webidl:11`). **L**
- **IntersectionObserver is off by default**
  (`dom_intersection_observer_enabled`, experimental flag). **M**
- WebAudio lacks `WaveShaperNode`, `DynamicsCompressorNode`,
  `ScriptProcessorNode`, and `AudioWorklet`. **M**
- WebRTC and `getUserMedia` are off (`dom_webrtc_enabled`). There is no
  `getDisplayMedia`. **L**
- Missing entirely: MediaRecorder, Web Speech, WebCodecs, WebTransport, WebUSB,
  WebHID, Web Serial, Web MIDI, Web Share. **L each**
- Performance: no Event Timing, Long Tasks, or Element Timing. LCP and
  Container Timing exist. **M**
- Async Clipboard is off by default (experimental flag). `Clipboard` exposes
  only `readText()` and `writeText()`, with `read()` and `write()` commented
  out. The `ClipboardItem` interface exists. **M**
- Geolocation, Notifications, Permissions, and Screen Wake Lock are off by
  default. The experimental flag enables Notifications and Permissions only.

## Summary: largest gaps at baseline

1. Service workers (off, no fetch interception) and the Cache API.
2. Media Source Extensions and Encrypted Media.
3. Multi-column, pagination and printing, ruby, MathML layout.
4. Live SVG layout.
5. Drag and drop, `execCommand`, and `designMode`.
6. The Navigation API and navigation security checks.
7. Web Animations and IntersectionObserver.
8. COOP/COEP, Permissions Policy, and multiprocess site isolation off by default.
9. IndexedDB (off, incomplete rollback) and storage partitioning.
10. CSS counters (`<ol>` numbering), `text-overflow: ellipsis`, writing modes,
    container queries, SameSite cookies, `<img loading>`.
