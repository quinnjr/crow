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
the C API symbols keep their upstream names.

For more detailed build instructions, see the Servo Book under [Getting the Code] and [Building Servo].

[Getting the Code]: https://book.servo.org/building/getting-the-code.html
[Building Servo]: https://book.servo.org/building/building.html

### macOS

- Download and install [Xcode](https://developer.apple.com/xcode/) and [`brew`](https://brew.sh/).
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `scripts/bootstrap.sh`
- Build the Crow library: `scripts/build.sh`

### Linux

- Install `curl`:
  - Arch: `sudo pacman -S --needed curl`
  - Debian, Ubuntu: `sudo apt install curl`
  - Fedora: `sudo dnf install curl`
  - Gentoo: `sudo emerge net-misc/curl`
- Install `rustup`: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Restart your shell to make sure `cargo` is available
- Install the other dependencies: `scripts/bootstrap.sh`
- Build the Crow library: `scripts/build.sh`

The build scripts are bash and support Linux, macOS, and WSL. Building also
needs `python3` (3.11 or newer) on `PATH`, which `scripts/bootstrap.sh`
installs on Linux. Windows, Android, and OpenHarmony builds are not supported
by the scripts.
