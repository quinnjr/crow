# Security Policy

This policy covers [quinnjr/satellite](https://github.com/quinnjr/satellite), a fork of
[Servo](https://github.com/servo/servo).

## Reporting a vulnerability

**Don't report security issues in public issues, pull requests, or
discussions.**

Report them privately through GitHub's private vulnerability reporting:

- [Report a vulnerability](https://github.com/quinnjr/satellite/security/advisories/new)

Include as much of the following as you can:

- the affected component or file, and the commit or branch you tested
- steps or a test case to reproduce the issue
- the impact: what an attacker could achieve
- any suggested fix or mitigation

The maintainer will acknowledge the report, look into it, and coordinate a fix
and disclosure with you through the advisory.

## Supported branches

| Branch | Supported |
|--------|-----------|
| `main` (latest release) | Yes |
| `develop` | Best effort |
| Older tags and releases | No |

Fixes for released code ship as git-flow `hotfix/*` branches that merge into
both `main` and `develop`.

## Issues that also affect upstream Servo

If the vulnerability is in code shared with upstream and isn't specific to this
fork, also report it to the Servo project through
[their security process](https://github.com/servo/servo/security/advisories/new).
Don't disclose it publicly until both projects have had a chance to fix it.

## Dependencies

Dependabot alerts are enabled for this repository. Vulnerabilities in
third-party crates should also be reported to the crate's maintainers and to the
[RustSec Advisory Database](https://rustsec.org/contributing.html).
