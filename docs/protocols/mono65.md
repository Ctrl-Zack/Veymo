# MONO keyboard protocol

Facts gathered from a USB recording of the vendor app (version 1.0.3.6) and from how that app builds its packets. **Recorded** means seen on the wire. **Derived** means read from the app's behaviour and not yet tried on a keyboard. **Tried on hardware** means sent by this project and confirmed by the owner.

## Models

Only the MONO 65 has been tried on hardware. The rest comes from the vendor's setup files for each model, compared with the MONO 65 app without running them.

| Model | USB ID | Effect numbers | Keys that differ from the MONO 65 |
|---|---|---|---|
| MONO 65 | `1A2C:6180` | 0 to 18 | |
| MONO 75 | `1A2C:6380` | 0, then 2 to 19 | adds F1 to F12, Insert, `` ` ``, End, right Ctrl |
| MONO 80 | `1A2C:4568` | 0 to 18 | adds F1 to F12, Print Screen, Pause, `` ` ``, Insert, End; no Page Up or Page Down |
| MONO 87 | `1A2C:6280` | 0, then 2 to 19 | adds F1 to F12, Print Screen, Scroll Lock, Pause, `` ` ``, Insert, End, Menu, right Ctrl |
| MONO 100 | `1A2C:6480` | 0 to 18 | adds F1 to F12, Insert, Print Screen, Scroll Lock, Pause, `` ` `` and the number pad; no End |

- The MONO 75 and 87 apps have exactly the same program code as the MONO 65 app.
- The MONO 80 and 100 apps are later builds. The functions that build packets differ only in addresses and memory offsets.
- The MONO 80 and 100 layouts give right Ctrl the code `E7`, which is normally the right Win key, so the app leaves that key out.
- Unrelated keyboards share vendor ID `1A2C`, so every model except the MONO 65 must also have MONO in its USB product name. Other keyboards are shown with their USB ID and never written to.

## Interface

- The MONO 65 has the USB product name `MONO65`. Settings are on usage `FF01:0001`.
- Every command is a 64-byte report with ID `07`, sent as a control transfer (SET_REPORT).
- The recording has no settings reads, so the app never asks the keyboard for its current state. No read command is known.
- There is no checksum, and no reply was seen on the control channel.

## Lighting (recorded)

`07 FF FF, effect, brightness, speed`, then zeros. Brightness and speed are 0 to 4.

The effect is the `mode` in the vendor layout file minus one: 0 steady, 1 breathing, up to 18. Entry 19 is music mode, described below. There is no separate "off" entry, so brightness 0 is used. The keyboard has a single LED color, so there is no color setting.

## Music lighting

`07 23 45 67 89, mode, level`, then zeros, sent about every 40 ms while music mode is on. Mode is 1 or 2 and level is 0 to 255. Nothing else is sent to enter the mode.

The packet and its timing are recorded for mode 1 at level 0. Mode 2 and higher levels come from reading the vendor app, which sends the size of a sound sample multiplied by a sensitivity setting. This project sends the PC's output peak instead, scaled to the loudest recent moment. Sending a normal lighting packet afterwards restores the stored effect.

## Key table

The whole table is sent every time, so anything left out returns to its default. Order and framing are recorded, with an empty table:

| Step | Packet |
|---|---|
| 1 | `07 01 23 45 67` |
| 2 | 16 packets of macro data |
| 3 | `07 AB CD EF` |
| 4 | Wait about 50 ms, then `07 76 54 32 10` |
| 5 | 1 packet of single-key replacements |
| 6 | `07 FE DC BA` |

The app leaves about 35 ms between packets.

Data packets are split into eight groups of 8 bytes: a 2-byte marker (`07 88` for macros, `07 99` for replacements), then 6 data bytes. Join the data bytes to get the blocks below.

### Single-key replacements (tried on hardware)

48 bytes, 12 slots. Bytes 0-11 are the original keys and bytes 12-23 are the replacements, matched by position. The rest is zero. Original keys are HID usages, with modifiers as `E0` to `E7`. Replacements are HID usages too.

Checked on a real keyboard: Caps Lock (`39`) replaced with A (`04`) typed `a`, the A key was unaffected, and sending the empty table restored Caps Lock. Modifiers and other slots have not been tried.

### Macros and shortcuts (one shortcut tried on hardware)

768 bytes, 12 slots of 64 bytes: `00 00, key, repeat count (1-255)`, then up to 30 actions of 2 bytes.

An action is a HID usage, then a byte with bit 7 set for release and clear for press. Bits 0-4 are the delay count and bits 5-6 the unit: 0 is 10 ms, bit 5 is 50 ms, both bits are 1 s. The app uses the 50 ms marking for its 100 ms range too, so avoid delays from 1.55 to 3.1 s until measured. The byte is never 0.

Example, Ctrl+A: `E0 01, 04 01, 04 81, E0 81`. Checked on a real keyboard: assigned to Caps Lock, it selected all text. Longer macros, other delays and repeat counts have not been tried.

## Limits

- 12 single-key replacements, and 12 macros or shortcuts.
- Fn cannot be changed. The vendor app refuses to customize it.
- No known way to change what Fn combinations do:
  - The vendor app has an `fn_layer` database column, but every place found that sets the layer sets it to 0.
  - The firmware's command reader, found by static reading of the vendor's firmware update, has branches for the commands in this document and two more (below). None was seen to edit Fn combinations.
  - The owner reports that a firmware update made Fn+PgUp send End, which fits a list built into the firmware.
  - This comes from a partial reading of an undocumented instruction set, so it is strong evidence, not proof.
- The layout file gives PgDn and Del the same key index, but the table uses HID usages, so this should not matter.

## Do not send

- `07 12 34 56 78 FE`: live lighting mode (derived).
- `BB AA 99 88 AA`: another path the app uses for some lighting entries, purpose unknown.
- `07 EE DD` and `07 F0 AA`: accepted by the firmware but never seen from the vendor app. Their effect is unknown, and the first may enter update mode.
- Anything related to firmware.
