# Veymo

A lightweight, native settings app for keyboards and mice. It replaces separate vendor utilities with one small program that stores settings on the device and leaves nothing running when closed.

> **Status: early development.** One mouse and one keyboard are tested on Windows. Four related mice and four related keyboards have untested support.

## Features

- **DPI:** up to six stages, from 50 to 30,000 in steps of 50
- **Buttons:** mouse, media, browser and DPI actions, or any key combination
- **Scroll wheel:** invert the scroll direction, stored in the mouse
- **Performance:** polling rate, debounce, sleep timers, angle snapping and ripple control
- **Keyboard keys:** make a key send another key or a shortcut
- **Keyboard macros:** record or build up to 30 steps per key, stored in the keyboard
- **Keyboard lighting:** effect, brightness and speed
- **Profiles:** save named sets of settings for each device on the PC, and apply one when needed
- **Music sync:** the MONO light follows the sound playing on the PC while the app is open
- **Live monitor:** measured polling rate graph, hand speed, button presses and scroll wheel notches
- **Device detection:** shows the model that is connected, and names related devices that are not supported yet
- **Device status:** battery level, charging state and connection type
- **Command line:** read, change, back up and restore mouse settings with `km`

## Supported devices

| Device | Connection | Status |
|---|---|---|
| VortexSeries IGNIX F5V2 | USB cable | Working. DPI, polling rate and scroll inversion verified on hardware; other settings still being tested |
| VortexSeries IGNIX F5V2 | 2.4 GHz receiver | Connects and reads settings; writes not yet verified |
| VortexSeries IGNIX F1V2, F3V2, F7V2, R1V2 | USB cable, 2.4 GHz receiver | Not tested on hardware. They use the same settings format as the F5V2 |
| VortexSeries MONO 65 | USB cable | Key replacement and shortcuts verified on hardware; lighting and macros still being tested |
| VortexSeries MONO 75, 80, 87, 100 | USB cable | Not tested on hardware. Their vendor apps build the same packets as the MONO 65 app |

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

Command line:

```sh
km get                  # show current settings
km backup > mouse.txt   # save raw settings
km restore mouse.txt    # write them back
km rate 1000            # set the polling rate in Hz
km dpi 1 800            # set DPI stage 1 to 800
```

Make a backup before changing anything for the first time. Restore a backup only to the model it came from.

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
| `docs/protocols` | Protocol documentation |

## Roadmap

1. Complete hardware testing of the IGNIX F5V2
2. Complete hardware testing of the MONO 65
3. More device families, including VIA-compatible keyboards
4. Linux and macOS support

## License

No license has been chosen yet.

## Disclaimer

This is an independent project. It is not affiliated with or endorsed by VortexSeries or any other manufacturer. Product names belong to their respective owners and are used only to identify compatible hardware. Use it at your own risk.
