# Satellite

Satellite is an AI-assisted fork of the [Servo](https://github.com/servo/servo) web
browser engine, written in [Rust](https://github.com/rust-lang/rust). It is
developed separately from the Servo project and is not affiliated with or
endorsed by it. The name is a nod to its origin: Servo is named after Tom
Servo, the robot who lives aboard the Satellite of Love in *Mystery Science
Theater 3000*.

Much of the work in this repository is written with AI coding agents, under
human direction and review. This project is not intended to be upstreamed to
Servo, out of respect for the Servo authors, who do not want AI-generated
submissions. See
[AI-assisted contributions](CONTRIBUTING.md#ai-assisted-contributions).

Satellite is developed in the [quinnjr/satellite](https://github.com/quinnjr/satellite)
repository. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute.
Most of the engine documentation still lives upstream, in the
[Servo Book](https://book.servo.org).

## Credits

Satellite exists because of the Servo project. The engine in this repository,
including its architecture, DOM implementation, layout, networking, and
graphics code, is the work of
[the Servo Project Developers](https://github.com/servo/servo/graphs/contributors)
and the organizations that have supported them over more than a decade. The
changes made in this fork are small next to that work.

Servo is licensed under the [Mozilla Public License 2.0](LICENSE), and Satellite
keeps that license and the original copyright notices. If you want to support
or contribute to the engine itself, go to [servo.org](https://servo.org).

## Getting started

This repository builds the Satellite engine as a library (the `satellite` crate in
`src/servo`). It does not include a browser application, so there is
nothing to run after building. To display web pages, embed the library in your
own application. `src/servo/examples` has a minimal example.

The engine is one crate, `satellite`, with a module for each of upstream Servo's
crates (`satellite::script`, `satellite::net`, ...), and its procedural macros are in
`satellite-macros`. The `Servo` and `ServoBuilder` types and the C API's symbols keep
their upstream names.

For more detailed build instructions, see the Servo Book under [Getting the Code] and [Building Servo].

[Getting the Code]: https://book.servo.org/building/getting-the-code.html
[Building Servo]: https://book.servo.org/building/building.html

### macOS

Only Apple Silicon (arm64) Macs are supported.

- Download and install [Xcode](https://developer.apple.com/xcode/) and [`brew`](https://brew.sh/).
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `scripts/bootstrap.sh`
- Build the Satellite library: `scripts/build.sh`

### Linux

- Install `curl`:
  - Arch: `sudo pacman -S --needed curl`
  - Debian, Ubuntu: `sudo apt install curl`
  - Fedora: `sudo dnf install curl`
  - Gentoo: `sudo emerge net-misc/curl`
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `scripts/bootstrap.sh`
- Build the Satellite library: `scripts/build.sh`

### Windows

- Download [`rustup`](https://win.rustup.rs/)
  - Be sure to select *Quick install via the Visual Studio Community installer*
- Ensure that [`winget`](https://learn.microsoft.com/en-us/windows/package-manager/winget/) is available. It should be preinstalled on Windows 10 1809+ and Windows 11, otherwise can be [`manually installed`](https://github.com/microsoft/winget-cli#installing-the-client).
- In the Visual Studio Installer, ensure the following components are installed:
  - **Windows 10/11 SDK (anything >= 10.0.19041.0)** (`Microsoft.VisualStudio.Component.Windows{10, 11}SDK.{>=19041}`)
  - **MSVC v143 - VS 2022 C++ x64/x86 build tools (Latest)** (`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`)
  - **C++ ATL for latest v143 build tools (x86 & x64)** (`Microsoft.VisualStudio.Component.VC.ATL`)
- Install [Python](https://www.python.org/downloads/windows/) 3.10 or newer, and add it to `PATH`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `.\scripts\bootstrap.ps1`
- Build the Satellite library: `.\scripts\build.ps1`

If PowerShell refuses to run the scripts, allow local scripts once with
`Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`, or run one with
`powershell -ExecutionPolicy Bypass -File scripts\build.ps1`.

The PowerShell scripts take the same flags as the bash ones. Inside a
PowerShell session, quote a bare `--` as `'--'`, because PowerShell removes it
otherwise. CI does not build on Windows, and the PowerShell scripts have so
far only been tested with PowerShell 7 on Linux, not on Windows itself.

### Notes

The build scripts are bash for Linux, macOS, and WSL, and PowerShell for
Windows. Building also needs Python 3.10 or newer on `PATH`, which
`scripts/bootstrap.sh` installs on Linux. Android and OpenHarmony builds are
not supported by the scripts.
