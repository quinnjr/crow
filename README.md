# Crow

Crow is an AI-assisted fork of the [Servo](https://github.com/servo/servo) web
browser engine, written in [Rust](https://github.com/rust-lang/rust). It is
developed separately from the Servo project and is not affiliated with or
endorsed by it. The name is a nod to its origin: Servo is named after Tom
Servo, and Crow is his fellow robot.

Much of the work in this repository is written with AI coding agents, under
human direction and review. This project is not intended to be upstreamed to
Servo, out of respect for the Servo authors, who do not want AI-generated
submissions. See
[AI-assisted contributions](CONTRIBUTING.md#ai-assisted-contributions).

Crow is developed in the [quinnjr/crow](https://github.com/quinnjr/crow)
repository. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute.
Most of the engine documentation still lives upstream, in the
[Servo Book](https://book.servo.org).

## Credits

Crow exists because of the Servo project. The engine in this repository,
including its architecture, DOM implementation, layout, networking, and
graphics code, is the work of
[the Servo Project Developers](https://github.com/servo/servo/graphs/contributors)
and the organizations that have supported them over more than a decade. The
changes made in this fork are small next to that work.

Servo is licensed under the [Mozilla Public License 2.0](LICENSE), and Crow
keeps that license and the original copyright notices. If you want to support
or contribute to the engine itself, go to [servo.org](https://servo.org).

## Getting started

This repository builds the Crow engine as a library (the `crow` crate in
`components/servo`). It does not include a browser application, so there is
nothing to run after building. To display web pages, embed the library in your
own application. `components/servo/examples` has a minimal example.

Only the embedding crate and the user-visible branding have been renamed so
far. The internal `servo-*` crates, the `Servo` and `ServoBuilder` types, and
the build tooling keep their upstream names.

For more detailed build instructions, see the Servo Book under [Getting the Code] and [Building Servo].

[Getting the Code]: https://book.servo.org/building/getting-the-code.html
[Building Servo]: https://book.servo.org/building/building.html

### macOS

- Download and install [Xcode](https://developer.apple.com/xcode/) and [`brew`](https://brew.sh/).
- Install `uv`: `curl -LsSf https://astral.sh/uv/install.sh | sh` 
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `./mach bootstrap`
- Build the Crow library: `./mach build`

### Linux

- Install `curl`:
  - Arch: `sudo pacman -S --needed curl`
  - Debian, Ubuntu: `sudo apt install curl`
  - Fedora: `sudo dnf install curl`
  - Gentoo: `sudo emerge net-misc/curl`
- Install `uv`: `curl -LsSf https://astral.sh/uv/install.sh | sh` 
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `./mach bootstrap`
- Build the Crow library: `./mach build`

### Windows

- Download [`uv`](https://docs.astral.sh/uv/getting-started/installation/#standalone-installer), and [`rustup`](https://win.rustup.rs/)
  - Be sure to select *Quick install via the Visual Studio Community installer*
- Ensure that [`winget`](https://learn.microsoft.com/en-us/windows/package-manager/winget/) is available. It should be preinstalled on Windows 10 1809+ and Windows 11, otherwise can be [`manually installed`](https://github.com/microsoft/winget-cli#installing-the-client).
- In the Visual Studio Installer, ensure the following components are installed:
  - **Windows 10/11 SDK (anything >= 10.0.19041.0)** (`Microsoft.VisualStudio.Component.Windows{10, 11}SDK.{>=19041}`)
  - **MSVC v143 - VS 2022 C++ x64/x86 build tools (Latest)** (`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`)
  - **C++ ATL for latest v143 build tools (x86 & x64)** (`Microsoft.VisualStudio.Component.VC.ATL`)
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `.\mach bootstrap`
- Build the Crow library: `.\mach build`

### Android

- Ensure that the following environment variables are set:
  - `ANDROID_SDK_ROOT`
  - `ANDROID_NDK_ROOT`: `$ANDROID_SDK_ROOT/ndk/28.2.13676358/`
 `ANDROID_SDK_ROOT` can be any directory (such as `~/android-sdk`).
  All of the Android build dependencies will be installed there.
- Install the latest version of the [Android command-line
  tools](https://developer.android.com/studio#command-tools) to
  `$ANDROID_SDK_ROOT/cmdline-tools/latest`.
- Run the following command to install the necessary components:
  ```shell
  sudo $ANDROID_SDK_ROOT/cmdline-tools/latest/bin/sdkmanager --install \
   "ndk;29.0.14206865" \
   "platforms;android-37.2"
  ```
- Follow the instructions above for the platform you are building on
- Cross-compile the library with `./mach build --android`. This fork has no
  Android app project, so no `.apk` is produced.

### OpenHarmony

- Follow the instructions above for the platform you are building on to prepare the environment.
- Depending on the target distribution (e.g. `HarmonyOS NEXT` vs pure `OpenHarmony`) the build configuration will differ slightly.
- Ensure that the following environment variables are set
  - `DEVECO_SDK_HOME` (Required when targeting `HarmonyOS NEXT`)
  - `OHOS_BASE_SDK_HOME` (Required when targeting `OpenHarmony`)
  - `OHOS_SDK_NATIVE` (e.g. `${DEVECO_SDK_HOME}/default/openharmony/native` or `${OHOS_BASE_SDK_HOME}/${API_VERSION}/native`)
- Review the detailed instructions at [Building for OpenHarmony].
- Cross-compile the library with `./mach build --ohos`. This fork has no
  OpenHarmony app project, so no `.hap` is produced.
