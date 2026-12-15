# Goal: load Gmail on Spacey

Satellite, running JavaScript on [Spacey](https://github.com/quinnjr/spacey) rather
than SpiderMonkey, should be able to sign in to Google and use Gmail (read,
search, compose and send mail) with no uncaught errors in the console.

This document tracks that goal. It lists what is missing and the order to work
in. Tick an item off in the pull request that finishes it. Work on the language
and the engine belongs in the Spacey repository
([quinnjr/spacey](https://github.com/quinnjr/spacey)); the rest happens here. For the full audit of missing web platform features, see
[`MISSING_FEATURES_BASELINE.md`](../MISSING_FEATURES_BASELINE.md), which is a
fixed record and is not updated as features land.

## Definition of done

1. Spacey is Satellite's only JavaScript engine: `js_spacey_enabled` is on by
   default or removed, and Satellite no longer depends on mozjs.
2. A headless run loads `https://mail.google.com/` while signed in and finishes
   with no uncaught exceptions and no unhandled promise rejections. Syntax
   errors and calls to APIs that are not implemented count as failures.
3. The inbox renders, opening a thread works, and search returns results.
4. Compose works: the formatting toolbar, lists, undo, paste, and sending a
   message.
5. Sign-in at `accounts.google.com` works with a password and with a passkey.
6. Gmail can be used at interactive speed: switching threads, typing in
   compose, and scrolling the inbox don't stall.

The list below comes from reading the code in December 2026. Nothing was loaded
to produce it. Milestone 1 replaces the guesswork with a measured list, so expect
this document to change once that harness exists.

## Milestone 1: measure

`scripts/page-errors.sh` (or `scripts\page-errors.ps1`) loads a page headless,
keeps it running for a while after it loads, and sorts every console message
into syntax errors, missing APIs, other uncaught exceptions, unhandled promise
rejections, and `console.error` and `console.warn` messages. Since
SpiderMonkey was removed it panics while starting the engine, so it can't load
a page until milestone 2 is done:

```sh
scripts/page-errors.sh -r https://mail.google.com/
scripts/page-errors.sh -r --cookies ~/gmail-cookies.txt --screenshot gmail.png \
    https://mail.google.com/
```

`--json` prints the report as JSON, so two runs can be compared. To load Gmail
signed in, export the cookies of a signed-in session from a browser in the
Netscape `cookies.txt` format and pass the file with `--cookies`. Keep that file
outside the repository: it gives full access to the account. `.gitignore`
ignores `cookies.txt` and `*.cookies.txt` as a safety net.

- [x] An example in `src/servo` that loads a URL headless and records console
      errors, script syntax errors, uncaught exceptions, unhandled rejections,
      and calls to APIs that don't exist (`src/servo/examples/page_errors.rs`).
      "Missing API" is a guess from the message, such as `is not a function`
      or `is not defined`.
- [x] Run it with Spacey and with SpiderMonkey (`--engine`). Errors that appear
      on both engines are gaps in the platform; errors that appear only on
      Spacey are gaps in the engine. SpiderMonkey was only used for this
      comparison, and the `--engine` option went with it when SpiderMonkey was
      removed.
- [x] A way to give that run a signed-in profile without committing any
      credentials (`--cookies`).
- [x] A record of the first measured run against Gmail, signed out (below).
- [ ] A measured run signed in, with an exported `cookies.txt`.
- [ ] Find out whether Google's user-agent check blocks Satellite at sign-in
      ("This browser may not be secure"), and decide what user agent to send.

### First run, signed out (2026-12-11)

`scripts/page-errors.sh --wait 20 https://mail.google.com/`, a dev build, no
cookies. Signed out, Gmail redirects to the sign-in page at
`accounts.google.com/v3/signin/identifier`, so this measures that page.

| Engine | Loaded in | Errors | What the page does |
|---|---|---|---|
| SpiderMonkey | 4.8 s | none | Renders, and its script runs: the email field has focus |
| Spacey | 6.1 s | 15, all missing APIs | Renders the server's HTML, but none of its script runs |

On Spacey every error is `window is not defined`, `document is not defined`,
or a function that an earlier failing script should have defined
(`onCssLoad is not defined`). Spacey runs scripts in a realm with no DOM, which
is milestone 2. There are no syntax errors: for this user agent Google serves
an ES5 build of the sign-in bundle (`...AccountsSignInUi.en_US...es5...`), so the
sign-in page is not blocked on milestone 3. Gmail itself may still be.

Google did not reject the user agent on this page. Its "This browser may not be
secure" check comes after the email address is entered, which this run doesn't
reach.

## Milestone 2: Spacey runs Satellite's DOM (stage D)

SpiderMonkey is removed. `src/js` keeps its JSAPI-shaped interface for the DOM
bindings, with a `todo!()` for every engine function, so no page loads until
the bindings are ported to Spacey. The detailed list is stage D part 2 in
Spacey's `TODO.md`:

- [ ] `src/script_bindings` vocabulary modules (`root`, `reflector`, `trace`,
      `JSContext`) rewritten over `spacey_satellite::bindings`.
- [ ] `codegen/codegen.py` emitting bindings against Spacey for every kind of
      interface.
- [ ] The remaining `js::` users in `src/script_bindings` ported or removed.
- [ ] `[Global]` gaps: operations on `window` itself, `this` defaulting to the
      global (an unqualified `addEventListener(...)` throws today), and an
      immutable prototype on the global.
- [ ] Async and deferred script loading with Spacey on
      (`htmlscriptelement.rs` turns async off today).
- [ ] Workers, shared workers and service workers running on Spacey.
- [ ] Spacey's `console` goes through Satellite's `Console`. Today it prints to
      standard output, so the embedder, and `scripts/page-errors.sh`, never
      see `console.error` or `console.warn` from a page running on Spacey.
- [ ] `js` (mozjs) removed from `Cargo.toml`, with unit tests green.

## Milestone 3: the language Gmail is written in

Spacey implements ES5 with a few later additions. Gmail's bundles target
ES2017 or later, so they won't parse yet. Roughly in the order a script
needs them:

- [ ] Strict mode, in the parser and at run time.
- [ ] Classes, template literals, spread and rest, destructuring, default
      parameters, computed keys, shorthand methods.
- [ ] `const` that can't be reassigned, and block scoping that is correct in
      loops.
- [ ] Iterators, `Symbol.iterator`, `for…of`, and generators.
- [ ] Promise and job queues tied to Satellite's microtask checkpoint, then `async`
      and `await`.
- [ ] Map, Set, WeakMap, WeakSet, WeakRef, FinalizationRegistry.
- [ ] Proxy and Reflect.
- [ ] ArrayBuffer, DataView, and typed arrays, which Satellite's `BufferSource`
      bindings, `TextEncoder`, `fetch` and `crypto` need too.
- [ ] RegExp: the `u`, `y` and `s` flags, named groups, lookbehind.
- [ ] The ES2015 to ES2023 library methods (`Object.assign`, `Object.entries`,
      `Array.from`, `Array.prototype.includes`, `flat`, `String.prototype.padStart`,
      `replaceAll`, `Date.parse` for ISO 8601, and so on).
- [ ] BigInt literals and arithmetic.
- [ ] Intl, at least `DateTimeFormat`, `NumberFormat`, `Collator`,
      `PluralRules`, `RelativeTimeFormat`.
- [ ] Modules and dynamic `import()`, if the measured run shows Gmail uses them.
- [ ] Direct `eval` in the caller's scope.
- [ ] WebAssembly, if the measured run shows Gmail uses it. Stage D stubs it
      with `NotSupportedError`.
- [ ] Test262 runs in Spacey's CI for every feature above, so regressions show.

## Milestone 4: speed

Gmail loads several megabytes of JavaScript. A tree-walking or plain bytecode
interpreter may be too slow to use.

- [ ] Benchmarks of Spacey on Gmail-sized bundles: parse time, time to first
      render of the inbox, and GC pauses. `scripts/bench.sh` can host these.
- [ ] Bytecode caching for scripts loaded more than once.
- [ ] Inline caches for property access, then the JIT Spacey's README plans, if
      the numbers need it.

## Milestone 5: platform gaps (both engines)

These are missing in Satellite whichever engine runs the script. They can be worked
on in parallel with milestones 2 to 4.

### Crashes and features that are off by default

- [ ] IndexedDB multiEntry keys: `src/script/dom/indexeddb/key.rs` calls
      `unimplemented!` for a multiEntry index, so web content can make the
      engine panic. Implement "convert a value to a multiEntry key".
- [ ] Turn on features that are written but off by default
      (`src/config/prefs.rs`), and fix what breaks when they are on:
  - [ ] `dom_indexeddb_enabled`
  - [ ] `dom_intersection_observer_enabled`
  - [ ] `dom_permissions_enabled`
  - [ ] `dom_storage_manager_api_enabled`
  - [ ] `dom_notification_enabled`
  - [ ] `dom_async_clipboard_enabled`
  - [ ] `dom_fontface_enabled`
  - [ ] `dom_credential_management_enabled`
  - [ ] `layout_css_container_queries_enabled`, `layout_css_aspect_ratio_enabled`
- [ ] `requestIdleCallback` on `Window`.

### Compose

Compose is a `contenteditable` editor driven by `document.execCommand`.

- [ ] Turn on `dom_exec_command_enabled`.
- [ ] Commands that are not implemented in `src/script/dom/execcommand/commands/`:
  - [ ] `insertHTML`
  - [ ] `insertOrderedList`, `insertUnorderedList`
  - [ ] `justifyLeft`, `justifyCenter`, `justifyRight`, `justifyFull`
  - [ ] `formatBlock` (for quoted text)
  - [ ] `undo`, `redo`
  - [ ] `selectAll`
  - [ ] `copy`, `cut`, `paste`
- [ ] Drag-and-drop of attachments into compose (`DataTransfer` with files).

### Sign-in, offline, and coordinating tabs

- [ ] Web Locks (`navigator.locks`): no WebIDL yet.
- [ ] WebAuthn (`PublicKeyCredential`) for passkey and security-key sign-in: no
      WebIDL yet.
- [ ] Service workers: `fetch` is a plain `Event`, not a `FetchEvent`, so a
      worker can't intercept requests (`serviceworkerglobalscope.rs`). Then turn
      on `dom_serviceworker_enabled`. This also gates `CacheStorage`.
- [ ] Push API (`PushManager`), for mail notifications while Gmail is closed.
- [ ] FedCM (`IdentityCredential`), if the measured run shows Google uses it.
- [ ] Navigation API, if the measured run shows Gmail uses it.
