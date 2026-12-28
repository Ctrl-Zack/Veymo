# BK mouse protocol (IGNIX V2 mice)

Facts gathered from the vendor app's behaviour and log, then checked by reading a real F5V2 over USB. Writing reports `04` and `06` has been tried on hardware.

## Models

From the vendor app's product table. Only the F5V2 has been tried on hardware.

| Model | Number | USB ID by cable | Side buttons in slots 3, 4 |
|---|---|---|---|
| F5V2 | 174 | `1D57:22AE` | back, forward |
| F1V2 | 173 | `1D57:22AD` | back, forward |
| F3V2 | 175 | `1D57:22AF` | back, forward |
| F7V2 | 211 | `1D57:22D3` | back, forward |
| R1V2 | 208 | `1D57:22D0` | forward, back |

The vendor app handles these five the same way: same reports, DPI from 50 to 30,000, four polling rates, six stages, and scroll up and down in slots 16 and 17. The F1V2 also has action type 60 in slot 8 and its DPI button in slot 9. The meaning of type 60 is unknown and the app leaves both slots alone.

The F7PRO V2 (168, `1D57:22A8`) is refused. It packs DPI, angle snapping and ripple control differently, goes up to 42,000 DPI, and has its default wheel slots the other way round.

## Interfaces

- USB: one ID per model by cable, `1D57:FA60` for the 2.4G receiver, which all models share.
- Settings: usage `000B:0000`, feature reports. Windows needs 64-byte buffers.
- Events: usage `000A:0000`, input report `03`.

## Reading

1. Set feature `A0, report, len lo, len hi, profile, 0, 0, 0`.
2. Get feature `A0` until byte 1 is `1`.
3. Get feature `report`. Each reply can be fetched once.

A request sent too soon after the last one fails (Windows error 31). Once, a reply had a stale header (`05 09 02` instead of `06 09 01`), so check ID, length, profile and checksum, and retry.

## Reports

Byte 0 is the report ID, 1 the length, 2 the profile (1-5). Checksums are the big-endian 16-bit sum of byte 3 up to the checksum.

| ID | Len | Contents |
|---|---|---|
| `04` | 56 | 3 angle snapping, 4 ripple control, 5 stage bit mask, 8-15 DPI low bytes, 16-23 DPI high bytes, 24 active stage from 1, 25-48 stage RGB, 49 indicator type, 50-51 checksum |
| `05` | 15 | 3 high nibble mode, 4 low nibble speed, 5 low nibble brightness, high nibbles of 4 and 5 deep sleep minutes, 6-8 RGB, 9 light sleep in half minutes (1-60), 10 debounce ms / 2 (4-20 ms), 11-12 checksum |
| `06` | 9 | 3 rate (1 = 1000 Hz, 2 = 500, 4 = 250, 8 = 125), 4 inverse of 3 |
| `08` | 59 | 18 button slots of 3 bytes from 3, 57-58 checksum |
| `0C` | 9 | 3 active profile |

The vendor app offers no lighting controls for the F5V2, so whether modes, speed, brightness and color do anything on it is unknown. This project leaves them unchanged.

Light modes: 0 static, 1 breathing, 2 single color cycle, 3 rainbow cycle, 4 marquee, 5 flow, 6 APM, 7 off.

Button slots: 0 left, 1 right, 2 middle, 3 back, 4 forward. Action types are in `bk_mouse.rs`. Slots 16 and 17 hold scroll up (9) and scroll down (10) on a real F5V2. The app inverts the wheel by swapping them, which works on hardware. Type 17 is a key: modifiers (Ctrl 1, Shift 2, Alt 4, Win 8), then HID usage.

## Events

`03, model, kind, a, b`. Model `AE` (174) is the F5V2, also through the receiver, so this is what identifies the mouse.

| Kind | Meaning |
|---|---|
| `40`, `41` | a: 1 on battery, 2 full, 3 charging. b: percent |
| `10` | a: DPI stage |
| `50` | write result. a: status, 0 = OK. b: report ID |
