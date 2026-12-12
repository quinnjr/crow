# System packages

The packages that `scripts/bootstrap.sh` and `scripts/bootstrap.ps1` install
before Satellite can be built, one file per package manager:

| File | Package manager | Systems |
|------|-----------------|---------|
| `apt.txt` | `apt-get` | Debian, Ubuntu and their derivatives |
| `dnf.txt` | `dnf` | Fedora, CentOS |
| `pacman.txt` | `pacman` | Arch Linux and its derivatives |
| `xbps.txt` | `xbps-install` | Void Linux |
| `Brewfile` | Homebrew | macOS |
| `winget.json` | `winget import` | Windows (used by `bootstrap.ps1`) |

The text files have one package per line. Lines that start with `#` are
comments.

`apt.txt` also lists packages that only Ubuntu has. `scripts/bootstrap.sh`
skips the packages that the system's package index doesn't know.

`pacman.txt` was derived from `apt.txt` and has not been tested on a clean
Arch install.

Upstream Servo generates the package lists in the Servo Book from these files
with a `generate_pkg_list.sh` script. This fork doesn't have that script.
