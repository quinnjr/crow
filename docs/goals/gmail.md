# Goal: load Gmail

Crow should be able to sign in to Google and use Gmail (read, search, compose and
send mail) with no uncaught errors in the console.

This document tracks that goal. It lists what is missing and the order to work
in. Tick an item off in the pull request that finishes it. For the full audit of
missing features, see [`MISSING_FEATURES_BASELINE.md`](../MISSING_FEATURES_BASELINE.md),
which is a fixed record and is not updated as features land.

## Definition of done

1. A headless run loads `https://mail.google.com/` while signed in and finishes
   with no uncaught exceptions and no unhandled promise rejections. Calls to
   APIs that are not implemented count as failures.
2. The inbox renders, opening a thread works, and search returns results.
3. Compose works: the formatting toolbar, lists, undo, paste, and sending a
   message.
4. Sign-in at `accounts.google.com` works with a password and with a passkey.
5. All of the above works with the default JavaScript engine, SpiderMonkey. Doing
   it with Spacey is a separate milestone (see [Spacey](#milestone-5-spacey)).

The list below comes from reading the code in December 2026. Nothing was loaded
to produce it. Milestone 1 replaces the guesswork with a measured list, so expect
this document to change once that harness exists.

## Milestone 1: measure

- [ ] An embedding test or example in `src/servo` that loads a URL headless and
      records console errors, uncaught exceptions, unhandled rejections, and
      reads of properties or calls to methods that are not implemented.
- [ ] A way to give that run a signed-in profile (cookies) without committing
      any credentials.
- [ ] A record of the first measured run against Gmail, added to this document.
- [ ] Find out whether Google's user-agent check blocks Crow at sign-in
      ("This browser may not be secure"), and decide what user agent to send.

## Milestone 2: crashes and quick wins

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

## Milestone 3: compose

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

## Milestone 4: sign-in, offline, and coordinating tabs

- [ ] Web Locks (`navigator.locks`): no WebIDL yet.
- [ ] WebAuthn (`PublicKeyCredential`) for passkey and security-key sign-in: no
      WebIDL yet.
- [ ] Service workers: `fetch` is a plain `Event`, not a `FetchEvent`, so a
      worker can't intercept requests (`serviceworkerglobalscope.rs`). Then turn
      on `dom_serviceworker_enabled`. This also gates `CacheStorage`.
- [ ] Push API (`PushManager`), for mail notifications while Gmail is closed.
- [ ] FedCM (`IdentityCredential`), if the measured run shows Google uses it.
- [ ] Navigation API, if the measured run shows Gmail uses it.

## Milestone 5: Spacey

Running Gmail on Spacey (`js_spacey_enabled`) first needs the language to reach
ES2017 or later. The work is in the [Spacey repository](https://github.com/quinnjr/spacey),
not here:

- [ ] Strict mode.
- [ ] Classes, template literals, spread and rest, destructuring, computed keys.
- [ ] Iterators and `for…of`, generators, `async` and `await`.
- [ ] Promise, Map, Set, WeakMap, WeakRef, Proxy, ArrayBuffer and typed arrays,
      Intl.
- [ ] Modules and dynamic `import()`.
- [ ] Stage D: Crow's DOM bindings ported to Spacey, and async script loading
      working with Spacey on (`htmlscriptelement.rs` turns it off today).
