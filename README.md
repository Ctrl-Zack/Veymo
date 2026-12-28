<div align="center">
  <img src="crates/gui/ui/logo.png" alt="Veymo logo" width="128">
  <h1>Veymo</h1>
  <p><strong>A lightweight, native settings app for keyboards and mice.</strong></p>

  <a href="#roadmap"><img alt="Status: early development" src="https://img.shields.io/badge/status-early_development-orange"></a>
  <a href="#building-from-source"><img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-0078D4"></a>
  <a href="https://www.rust-lang.org"><img alt="Rust 1.85 or newer" src="https://img.shields.io/badge/Rust-1.85%2B-B7410E?logo=rust&logoColor=white"></a>
  <a href="https://slint.dev"><img alt="User interface: Slint" src="https://img.shields.io/badge/UI-Slint-2379F4"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <a href="#resource-use"><img alt="Memory: about 6 MB" src="https://img.shields.io/badge/memory-~6_MB-2EA44F"></a>

  <p>
    <a href="#features">Features</a> ·
    <a href="#supported-devices">Supported devices</a> ·
    <a href="#building-from-source">Build</a> ·
    <a href="#usage">Usage</a> ·
    <a href="#roadmap">Roadmap</a>
  </p>

  <img src="docs/images/screenshot.png" alt="Veymo showing the DPI stages of an IGNIX F5V2 mouse" width="760">
</div>

Veymo replaces separate vendor utilities with one small program. It stores settings on the device and leaves nothing running when closed.

> [!NOTE]
> Veymo is in early development. One mouse and one keyboard are tested on Windows. Four related mice and four related keyboards have untested support.

## Features

### Mouse

- **DPI:** up to six stages, from 50 to 30,000 in steps of 50
- **Buttons:** mouse, media, browser and DPI actions, or any key combination
- **Scroll wheel:** invert the scroll direction, stored in the mouse
- **Performance:** polling rate, debounce, sleep timers, angle snapping and ripple control
- **Live monitor:** measured polling rate graph, hand speed, button presses and scroll wheel notches

### Keyboard

- **Keys:** make a key send another key or a shortcut
- **Macros:** record or build up to 30 steps per key, stored in the keyboard
- **Lighting:** effect, brightness and speed
- **Music sync:** the MONO light follows the sound playing on the PC while the app is open

### General

- **Profiles:** save named sets of settings for each device on the PC, and apply one when needed
- **Device detection:** shows the model that is connected, and names related devices that are not supported yet
- **Device status:** battery level, charging state and connection type
- **Command line:** read, change, back up and restore mouse settings with `km`

## Supported devices

All of these are VortexSeries models.

| Device | Connection | Status |
|---|---|---|
| IGNIX F5V2 | USB cable | Working. DPI, polling rate and scroll inversion verified on hardware; other settings still being tested |
| IGNIX F5V2 | 2.4 GHz receiver | Connects and reads settings; writes not yet verified |
| IGNIX F1V2, F3V2, F7V2, R1V2 | USB cable, 2.4 GHz receiver | Not tested on hardware. They use the same settings format as the F5V2 |
| MONO 65 | USB cable | Key replacement and shortcuts verified on hardware; lighting and macros still being tested |
| MONO 75, 80, 87, 100 | USB cable | Not tested on hardware. Their vendor apps build the same packets as the MONO 65 app |

## Resource use

Measured on one Windows 11 PC with an IGNIX F5V2 connected:

| | Veymo | IGNIX V2 1.0.0 |
|---|---|---|
| Private memory | 5.9 MB | 142.7 MB |
| Processes | 1 | 4 |

## Building from source

Requirements: Windows and [Rust](https://rustup.rs). The repository selects the GNU toolchain, so the Visual Studio C++ tools are not needed. If `windres` from MinGW-w64 is installed, the program file also gets its icon.

```sh
cargo build --release -p gui -p km
```

This creates `target/release/veymo.exe` (the app) and `target/release/km.exe` (the command-line tool). The first build takes several minutes.

While developing, use the `fast` profile. Its first build is also slow, but later ones take seconds. The program is larger and ends up in `target/fast/veymo.exe`:

```sh
cargo build --profile fast -p gui
```

Run the tests with:

```sh
cargo test
```

## Usage

Close the vendor's app first, connect the device, and start `veymo.exe`. Changes are sent only when you select **Apply**.

### Command line

```sh
km get                  # show current settings
km backup > mouse.txt   # save raw settings
km restore mouse.txt    # write them back
km rate 1000            # set the polling rate in Hz
km dpi 1 800            # set DPI stage 1 to 800
```

> [!TIP]
> Make a backup before changing anything for the first time. Restore a backup only to the model it came from.

## Safety

- Values are validated before anything is sent.
- Every write must be acknowledged by the device, and is then read back and compared.
- Data the project does not understand is preserved.
- A button layout without a left click is refused.
- Firmware updates are out of scope.

## Project structure

| Path | Purpose |
|---|---|
| `crates/core` | Shared types and HID access |
| `crates/drivers` | Device protocols |
| `crates/cli` | The `km` command-line tool |
| `crates/gui` | Desktop app, built with [Slint](https://slint.dev) |
| [`docs/protocols`](docs/protocols) | Protocol documentation |

## Roadmap

1. Complete hardware testing of the IGNIX F5V2
2. Complete hardware testing of the MONO 65
3. More device families, including VIA-compatible keyboards
4. Linux and macOS support

## License

Veymo is released under the [MIT License](LICENSE).

The interface is built with [Slint](https://slint.dev), used under its [royalty-free license](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).

<a href="https://slint.dev"><img alt="Made with Slint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" height="80"></a>

## Disclaimer

This is an independent project. It is not affiliated with or endorsed by VortexSeries or any other manufacturer. Product names belong to their respective owners and are used only to identify compatible hardware. Use it at your own risk.
