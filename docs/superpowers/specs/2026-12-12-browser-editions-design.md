# Two editions of the browser: Satellite and Satellite Developer Edition

Date: 2026-12-12. Branch: `feature/browser-editions-spike`.

## Intent

Satellite's main audience is people who don't write software. They should not be able to hurt
themselves with a browser feature they never needed, even while someone on the phone tells
them what to click. People who do need developer tools get a separate program.

## The threat

The attacker here persuades the user, rather than breaking the engine:

- "Paste this into the console / address bar to unlock the feature" (self-XSS).
- "Export your cookies and send me the file", which hands over every signed-in session.
- "Click *Accept the risk* on the warning", on a fake or intercepted site.
- "Open the attached web page", a phishing form that has no site or address behind it.
- "Install this extension", which then reads every page.

A warning does not stop an attacker who is talking the user through it. So the rule for
the everyday edition is: **if a layperson never needs it and a scammer can use it, it is
not in the program.** There is no hidden switch, preference, flag or environment variable.

## Decision: the edition is chosen at build time

| Option | Verdict |
|---|---|
| A setting in one program | Rejected. The scammer's first step becomes "turn on developer mode". |
| One program, two modes by flag or profile | Rejected for the same reason, and the dangerous code ships to everyone. |
| **One code base, two builds** | Chosen. The tools are absent, which can be checked. The cost is a second build in CI. |
| Two code bases | Rejected. The security fixes would drift apart. |

`satellite-chrome` builds Satellite, the everyday edition. The `dev-tools` Cargo feature builds Satellite
Developer Edition. The safe edition is the default, so forgetting a flag is harmless.
`Edition` in `chrome/edition.rs` holds every difference in policy, and is tested for both
editions in either build.

Cargo merges features across everything it builds together, which could silently put the
devtools server back. `satellite::REMOTE_CONTROL_BUILT_IN` says whether the engine contains one,
and the everyday build does not compile if it does.

## What each edition does

| | Satellite | Developer Edition |
|---|---|---|
| JavaScript console | Not built | F12. Pasting, or more than 32 characters at once as from an IME, is refused until the user types `allow pasting` |
| Devtools server, for Firefox's `about:debugging` | Not built | Off. `SATELLITE_DEVTOOLS_PORT=<port>` starts it on loopback, and each connection asks |
| `javascript:` in the location bar | Refused, with an explanation | Refused. Use the console |
| `file:` in the location bar | Allowed, marked "File, not a website" | The same |
| `file://host/share`, a file on another computer | Refused | Refused |
| `data:` and `about:memory` in the location bar | Refused | Allowed |
| A website opening or embedding a `file:` address | Refused. Local pages can | The same |
| A page filling the window with a `data:` address, or a `blob:` one that has no site | Refused | Refused |
| Other schemes opened by a page | Refused | Left to the engine |
| Invalid certificate | No way past the page, except on this computer, private and link-local IP addresses, and `.local`, `.home.arpa` and `.internal` names | "Allow certificate temporarily", except for a host on the HSTS list |
| `http:` | Upgraded to `https:`, except on this computer, the local network and ports other than 80 | The same |
| Third-party cookies | Blocked | Allowed, the engine's default |
| Exporting cookies | No such feature | No such feature |

Neither edition has a way to export cookies, and none should be added to the everyday one.
`SiteDataManager::cookies_for_url` can read `HttpOnly` cookies, so any interface built on
it belongs behind `dev-tools`. The same goes for `WebView::evaluate_javascript`, whose only
caller in `chrome/` is the console.

The Developer Edition keeps a paste guard because a scammer can also say "first install
the Developer Edition". That costs the attacker a download and an unfamiliar program, and
the guard is one more place to stop.

## HTTPS everywhere, except the local network

Both editions upgrade every request to `https:`, including what pages load and WebSockets.
There is no fallback to `http:` when a public site fails, since someone on the network can
cause that failure. Routers and printers rarely have a certificate that a browser accepts,
so local hosts are left out: private and link-local IP addresses, names without a dot, and
`.local`, `.home.arpa` and `.internal`. `is_local_network_host` judges the host as written,
not what it resolves to, so a public name that points at `192.168.1.1` is still upgraded.

An address with a port other than 80, such as `http://example.org:8080/`, is left alone
too. Upgrading only the scheme would ask for TLS on that same port, which such servers
rarely serve, so the page could not be opened at all. These pages are still marked
"Not secure". A host on the HSTS list, from a header or the preload list, is upgraded on
any port, as before. This exception is the `network_enforce_tls_other_ports` preference,
which both editions turn off; for other embedders `network_enforce_tls_enabled` upgrades
every port, as its documentation says.

The preload list names whole top-level domains too, such as `app` and `dev`, with their
subdomains. The engine looked such entries up only from the registrable domain, so
`www.example.app` was never upgraded. It now checks every suffix of the host, down to its
top-level domain.

A host on the HSTS list fails hard on a certificate error, in both editions: the page has
no button, the network side makes no token for it, and the verifier refuses a certificate
that the user accepted before the host joined the list (RFC 6797, section 12.1). The
blanket upgrade above is the user's own setting, not the site's, so a page that it
upgraded keeps the button where the edition allows one. A `Strict-Transport-Security`
header that comes over a connection that only the user's acceptance of the certificate
for that host let through is ignored (section 8.1), or accepting a router's certificate
could lock the router out. The verifier records that per host and certificate, so another
host that presents the same certificate without an error still sets HSTS. A trailing dot
doesn't take a host off the list: `servo.org.` is `servo.org` to the HSTS list, both for
the upgrade and the hard fail, and a header from `example.org.` is stored as
`example.org`. rustls drops the dot from the name that it verifies, so the certificate
checks drop it from the hosts of URLs too: a certificate accepted for `example.org.` is
accepted for `example.org`, which is the same host.

A name without a dot, such as `router`, counts as local only for these conveniences. The
system's resolver may add the network's search domain to it, `router.isp.example`, and
reach a public host. So the everyday edition doesn't let a certificate be accepted for one:
only for this computer, private and link-local IP addresses, and `.local`, `.home.arpa`
and `.internal` names (`is_local_network_address_or_reserved_name`).

An address typed without a scheme gets `http://` if it is local, and `https://` otherwise.
Pages on `http:` are marked "Not secure" next to the location bar.

## What the spike found

- `satellite-chrome` was shipping the devtools server, compiled in but switched off, through
  the engine's default features.
- Any web page could load images from `file:` addresses. The engine has no origin check
  there. `network_file_urls_from_web_enabled` closes it, and both editions use it. It also
  refuses `file:` addresses that name a host, because Windows sends the user's credentials
  to that host.
- The button on the page for an invalid certificate did nothing: the engine refused its
  request as mixed content, and then for its scheme. Had it worked, the certificate would
  have been good for every host, so a device on the network could have passed for a bank.
  It works now, for the one host that the user accepted it for. The page starts with the
  origin of the URL that failed, but the engine makes its origin opaque before parsing it,
  as for every page that it makes, so its request has an opaque origin. The engine takes
  the host from the URL that the page was created from (its creation URL), and only from a
  top-level page with an `https:` one. That URL was the one where the navigation started,
  so after a redirect the page would have accepted the certificate for the wrong host. It
  is now the URL of the request that failed. The page needed a secret that was one value
  for the process, so in multiprocess mode, where the page's process is not the network's,
  the button never worked. Now the network side makes a random 128-bit token for each
  certificate that it offers with an error, and remembers it with the host and the
  certificate (the last few of each host). It offers one only with the error of a
  top-level navigation (mode `navigate`, destination `document`, a client that is not
  nested), for a host that may accept a certificate and is not on the HSTS list. At first
  every request's error carried a token, so a page's own `fetch()` of a host got one; a
  compromised content process could have read it and accepted the certificate unseen.
  Any other request's error now has no token. Only the page for that error gets the
  token, and only when it is a top-level page for an `https:` host that may accept a
  certificate. The engine trusts the content process for the request's client fields, as
  it trusts a request's origin everywhere. A compromised process could still build a
  top-level navigation of its own and get a token, for a host where the user could
  accept the certificate anyway; a page's script can't. It sends `chrome:allowcert?<token>` with no body. The engine accepts the
  certificate that the token was made for, for its host only, when the page's creation
  URL has that host, and then forgets the token, so it works once. A page can't choose a
  certificate whose key it holds, to pass for its host later. A page of the same origin
  can still read the token: when the page replaces the initial `about:blank` page of a
  window that the other page opened, it keeps that window and whatever the opener changed
  in it. That is acceptable, because that page is of the same host, and the token only
  accepts the certificate that the host itself presented, for that host. The page keeps
  the fragment of the address that failed, so reloading it after accepting returns to the
  same place.
  The engine let any page's request to `chrome:allowcert` through, and then waited for
  its body on a thread that runs fetches, so a page that sent a body that never ends
  could stall every load. The engine no longer reads that body at all, and a request
  without a valid token, even from another page of the same host, fails like one for an
  unknown scheme.
  The verifier also remembered the last certificate that failed for each host, and the
  first request to the host whose error came took it. Another request that failed at the
  same time, such as a `fetch()` or a WebSocket that a page keeps reopening, could take
  the navigation's certificate, and the navigation then showed a network error with no
  button. A WebSocket's error never took it, so a page that opened `wss:` connections to
  many hosts grew the list, and a later error for one of those hosts offered a stale
  certificate. Now the verifier keeps nothing per host: it hands rustls its error wrapped
  with the host and the certificate (`CertificateError::Other`), and the request's error
  path finds it in the chain of its own connection's error. Only the token record of a
  certificate offered with a navigation's error stays.
  The reason on the certificate and network error pages is escaped. The details on the
  crash page are not: they follow a `<plaintext>` tag, which has no end tag and decodes
  no character references.
- An opaque origin did not tell the embedder's loads apart from a page's, since a sandboxed
  page has one too. A navigation request now says whether the embedder made it. A link
  that a page opens in a new webview is the page's, not the embedder's: its load starts
  from the page's origin, as when the link is followed in place, so a `file:` page's link
  can open a file in the new webview and a web page's can't. Before, "Open link in new
  webview" and middle-clicking a link loaded it with no origin, so on a `file:` page they
  opened a blank webview. A navigation from the developer tools counts as the user's, like
  a URL typed in the location bar.
  A reload by the user counted as the embedder's too, so that it recovers a `file:` page
  that showed an error page. That let a website navigate to a `file:` address, which
  showed the error page, and have the user's reload open the file. A reload now counts as
  the embedder's only when the embedder, or a `file:` page, started the load of the
  document being reloaded. Going back and forward reuses the load that made the entry, so
  it never had this problem.
  Whether a `file:` page or the user started a navigation came from the content process:
  the navigation's origin and a flag that script set. The constellation now decides it
  from what it knows itself, and replaces the flag in the navigation it creates the page
  from. A navigation is a `file:` page's when it says it comes from a `file:` origin and
  the document that sent it was loaded from a `file:` URL, or, for the first `about:blank`
  page of a frame or of a webview that a page opened, its parent's or opener's document
  was, in whose event loop the blank page runs (a new auxiliary webview must start at
  `about:blank`, and a frame's first page runs in its parent's event loop). So a link in
  a `file:` page that targets an empty named frame loads the file there. A later
  `about:blank` page, which a web page in the frame may navigate it to, can run in that
  web page's event loop, so it doesn't count. It is the user's when it comes from the embedder,
  from the developer tools, which now send their navigations and reloads to the
  constellation instead of the page's process, or when it is the reload that the user
  asked the constellation for, through the embedder or the context menu, of a page that
  the user or a `file:` page opened. Both the URL that the constellation created the
  pipeline with and the one it has now must be `file:` URLs. For a top-level page the
  first was approved by the embedder, but for a frame it comes from the parent's script,
  so a compromised process can still claim a `file:` page in a frame of its own. The
  network side's own check, whether the request
  says it is such a navigation or comes from a `file:` origin, trusts the content process,
  as `request.origin` does throughout the engine; it is a second layer for processes that
  are not compromised.
- Text typed into the location bar with a scheme and no host, such as
  `paypal.com:signin@evil.com` or `mailto:me@example.com`, got `https://` in front, so
  the first opened `evil.com` with the credentials `paypal.com:signin`. The location bar
  now refuses such text, unless it is a host and a port such as `localhost:8000`, and
  refuses any typed address with a user name or password.
- `javascript://host/%0a…` got through the location bar, because it has a host. It did not
  run in the open page, because the engine doesn't run script URLs that the embedder
  loads. The location bar no longer depends on that.
- The certificate page offered a button to continue to everyone.

## Costs to accept

- Public sites that only speak `http:` on port 80 don't open, in either edition.
- A web page that arrives by email can be opened as a file, and can be a fake sign-in
  form. The label next to the location bar is the only defence.
- A public site with an expired certificate is unreachable until its owner fixes it.

## Before the everyday edition can be given to anyone

The editions remove the tools that people are tricked into using. They don't make the
engine safe, and these matter more than any of the above once real users are involved:

1. **Sandboxed content processes.** `satellite-chrome` runs pages in its own process, so one
   memory-safety bug gives a page everything the user has. The engine has a multi-process
   mode, with no sandbox on Windows or ARM.
2. **Signed automatic updates.** A browser that is not patched is not safe.
3. **A malicious-site list**, such as Safe Browsing. This does more against phishing than
   anything in this document.
4. **Downloads and extensions.** Neither has an interface yet. The everyday edition should
   warn about or refuse programs, and install extensions only from a list that we review:
   `ExtensionManager` accepts any extension in the Chrome Web Store.
5. **Separate profiles.** Nothing is stored on disk yet. When it is, each edition needs its
   own `Opts::config_dir`, or the Developer Edition becomes the way to read the everyday
   edition's cookies.
