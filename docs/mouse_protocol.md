# AJAZZ AJ139 V2 MC — USB HID Protocol Specification

Reverse-engineered from the official YJX WebHID configurator (`139v2mc.yjx2012.com`) and verified against the physical AJAZZ AJ139 V2 MC (`VID 0xA8A5 / PID 0x2255`).

## 1. USB Identity

| Mode | VID | PID | HID Control Collection |
|---|---|---|---|
| USB Wired | `0xA8A4` | `0x2255` | `UsagePage 0xFF01`, `Usage 0x0010` |
| 2.4 GHz Dongle | `0xA8A5` | `0x2255` | `MI_02`, `UsagePage 0xFF01`, `Usage 0x0010` |

- Report size: **64 bytes** (no Report ID — prepend `0x00` on Windows `hidapi` -> 65-byte write buffer).

## 2. Packet Framing

Request (64-byte report):
`[0x55, CMD, HEAD, CHK, LEN, ...]`
- `HEAD`: `0xA5` for read / button write, `0xAE` for config write.
- `CHK`: low 8 bits of `sum(report[4..64])`.

Response:
`[0xAA, CMD, HEAD, ...]`
- Unsolicited notifications arrive with `[0xAA, 0xFA, ...]` (`resp[8] == 0xD0` for battery, otherwise DPI/polling change) or `[0xAA, 0xED, ...]`.

## 3. Commands

| CMD | Purpose | Notes |
|---|---|---|
| `0x03` | Firmware version | ASCII digits at `resp[23..26]` |
| `0x08` | Read 8 button bindings | 8 × 4 bytes starting at `resp[8..40]` (`[type, code1, code2, code3]`) |
| `0x09` | Write 8 button bindings | 8 × 4 bytes starting at `req[8..40]` |
| `0x0E` | Read config block | 64-byte config block |
| `0x0F` | Write config block | `HEAD = 0xAE`, `LEN = 0x30` |
| `0x21` | Set lighting mode | `req[10] = mode (0..6)` |
| `0x30` | Battery status | `resp[8] = percent (0..100)`, `resp[9] = charging (!= 0)` |
| `0xED` | Wireless online status | `resp[8] == 2` -> awake/online |

## 4. Config Block Offsets (`0x0E` / `0x0F`, 0-based inside 64-byte report)

- `9`: `light_mode` (`0..6`)
- `10`: `report_rate + 1` (`1`=125Hz, `2`=250Hz, `3`=500Hz, `4`=1000Hz)
- `11`: `dpi_count` (`1..=6`)
- `12`: `dpi_index + 1` (`1..=6`, active stage)
- `13..25`: `dpi1..dpi6` (six `u16` LE values, `50..=26000` DPI)
- `48`: `scroll_flag` (`0`=Forward, `1`=Reverse)
- `49`: `lod_value` (`1`=1.0 mm, `2`=2.0 mm)
- `50`: `sensor_flag` bitmask:
  - Bit 0 (`0x01`): **Ripple Control**
  - Bit 4 (`0x10`): **Angle Snapping / Linear Correction**
  - Bit 5 (`0x20`): **Motion Sync**
- `51`: `key_respond` (click debounce in ms)
- `52`: `sleep_light` (sleep timer in minutes: `1, 3, 5, 10, 20, 30, 60`)
- `53`: `highspeed_mode`
- `55`: `wakeup_flag` (`0`=Move to wake, `1`=Click to wake)
