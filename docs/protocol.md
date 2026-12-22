# Pichau Virgo Pro Magnetic — USB HID Protocol Specification

Reverse-engineered from the official WebHID configurator (`pichau.i-game.tech`, protocol family `GamingKeyboard2`) and verified against the physical `VIRGOPRO` keyboard.

## 1. USB Identity

| Field | Value |
|---|---|
| Product String | `VIRGOPRO` |
| Vendor ID (VID) | `0x28E9` (`10473`, GigaDevice Semiconductor) |
| Product ID (PID) | `0x31CB` (`12747`) |
| Protocol Family | `GamingKeyboard2` |
| Report ID (Control) | `0x06` on `MI_01` `UsagePage 0xFF87 / Usage 0x0020` (64 bytes total: 1-byte Report ID + 63-byte payload) |
| Report ID (Async Telemetry) | `0x07` on `MI_01` (`UsagePage 0xFF87`/`0xFF88`, live Hall-sensor travel & keyboard sync events) |

### Verified Hardware Values (FW `0.13`)
- `key_size`: `69`, matrix slots: `75` (`key_rect_size = 225`, `key_travel_size = 750`)
- `advanced_key_storage_size`: `1024`, `macro_space_size`: `1024`
- `key_step_mm`: `0.1 mm`, `key_max_marker`: `35` (`3.5 mm`)
- Actuation range: `0.5 mm – 3.3 mm` (`5..=33`), Rapid Trigger range: `0.1 mm – 3.1 mm` (`1..=31`), Bottom Deadzone: `0.0 mm – 1.0 mm` (`0..=10`)

## 2. Packet Framing

Every control request is a 64-byte HID Output Report (`[0x06, payload[0..63]]`):

| Offset (in payload) | Size | Field | Description |
|---|---:|---|---|
| `0` | 1 | `cmd` | Command opcode |
| `1..=2` | 2 | `addr` | Little-endian byte offset for chunked reads/writes |
| `3` | 1 | `data_len` | Payload length in this chunk (`0..=56`) |
| `4..=5` | 2 | `checksum` | Little-endian 16-bit sum of all bytes in `payload[0..63]` with bytes `4..=5` set to `0` |
| `6` | 1 | `reserved` | Always `0x00` |
| `7..63` | 56 | `data` | Up to 56 bytes of chunk data (zero-padded) |

Responses arrive as HID Input Reports (Report ID `0x06`, `0x00`, or `0x07`) where `resp[0] == req[0]` and `resp[1] == req[1]`. Response data starts at `resp[7..]`.

## 3. Command Opcodes (`GamingKeyboard2`)

| Opcode | Name | Purpose |
|---|---|---|
| `0x10` | `beginConnect` | Handshake start |
| `0x11` | `endConnect` | Handshake end |
| `0x12` | `getDeviceMessage` | Read 64-byte device metadata & Hall sensor limits |
| `0x14` | `getdData` | Read 64-byte general settings & lighting state |
| `0x15` | `setData` | Write 64-byte general settings & lighting state |
| `0x16` | `getKeyboard` | Read factory default keymap (`key_rect_size` bytes) |
| `0x17` | `getkeyMessage` | Read active keymap (`key_rect_size` bytes) |
| `0x18` | `setkeyMessage` | Write active keymap (`key_rect_size` bytes) |
| `0x19` | `getlightMessage` | Read per-key custom RGB (`key_rect_size` bytes) |
| `0x1A` | `setlightMessage` | Write per-key custom RGB (`key_rect_size` bytes) |
| `0x1B` | `gethongMessage` | Read macros (`hong_space_size` bytes) |
| `0x1C` | `sethongMessage` | Write macros (`hong_space_size` bytes) |
| `0x1D` | `tbLightSetting` | Real-time RGB frame streaming |
| `0x1E` | `closetbLightSetting` | Exit real-time RGB streaming |
| `0x20` | `restKeyBoard` | Factory reset |
| `0x21` | `getLightRect` | Read LED matrix coordinates |
| `0x30` | `getProFile` | Get active onboard profile |
| `0x31` | `setProFile` | Set active onboard profile |
| `0x32` | `getFnDefaultMessage` | Read default Fn layer keymap |
| `0x33` | `getFnMessage` | Read active Fn layer keymap |
| `0x34` | `setFnMessage` | Write active Fn layer keymap |
| `0x36` | `magneticAxisEnterOrExitButtonSimulationTest` | Payload `[0x01]` start / `[0x00]` stop live travel stream on Report ID `0x07` |
| `0x37` | `magneticAxisEnterOrExitButtonCalibrationMode` | Payload `[0x01]` start / `[0x00]` stop Hall calibration |
| `0x38` | `magneticAxisReadButtonTravelArea` | Read per-key magnetic config (`keyTraveSize` bytes, 10 B/key) |
| `0x39` | `magneticAxisWriteButtonTravelArea` | Write per-key magnetic config (`keyTraveSize` bytes, 10 B/key) |
| `0x3A` | `magneticAxisReadAdvancedKeyStorageArea` | Read advanced magnetic keys (DKS/MT/TGL/SOCD/RS) |
| `0x3B` | `magneticAxisWriteAdvancedKeyStorageArea` | Write advanced magnetic keys |
| `0x55` | `getDongleAndKeyboardStatus` | Check sleep / connection status |

> Bootloader/DFU opcodes (`0xB0`–`0xB7`) are intentionally omitted from write paths to prevent bricking risk.

## 4. Data Structures

### 4.1 `getDeviceMessage` (`0x12`, 64 bytes)

- `0..2` (`u16` LE): `valid_data` (`0` = valid)
- `2..4` (`u16` LE): `product_id`
- `4`: `key_rect_size = p[4] * 3`
- `5`: `hong_space_size = p[5] * 256`
- `6`: `key_size` (number of physical keys)
- `7`: `key_travel_size = p[7] * 10`
- `8`: `advanced_key_storage_size = p[8] * 64`
- `9`: `device_type` (`0`=wired, `1`=2.4G, `2`=BT, `3`=tri-mode)
- `10..12`: Firmware version `"{p[11]:x}.{p[10]:x}"`
- `12`: `light_rank_max` (default `4`)
- `13`: `speed_rank_max` (default `4`)
- `16`: `key_step_marker`: bit 7 = unit (`0` -> `0.01 mm`, `1` -> `0.001 mm`), bits `6..0` = step count
- `17..19` (`u16` LE): `key_max_marker`
- `19..21` (`u16` LE): `set_pr_max`
- `21..23` (`u16` LE): `set_pr_min`
- `23..25` (`u16` LE): `set_fast_pr_max`
- `25..27` (`u16` LE): `set_fast_pr_min`
- `27..29` (`u16` LE): `set_base_dead_zone_max`
- `29..31`, `31..33`, `33`, `37..39`, `39..41`, `41..43`: Factory default actuation, release, RT enable, RT press, RT release, and bottom deadzone.

### 4.2 General Settings (`0x14` / `0x15`, 64 bytes)

- `1`: Main RGB mode (`0..=18`; `17` = per-key custom, `18` = off)
- `2`: Brightness (`0..=light_rank_max`)
- `3`: Speed (`4`=slowest .. `0`=fastest)
- `4`: Direction (`0` or `1`)
- `5`: Rainbow mode (`1`=rainbow, `0`=solid RGB)
- `6..=8`: RGB color `(R, G, B)`
- `10`: Gradient preset index
- `12`: Win Lock (`1`=locked, `0`=unlocked)
- `13`: NKRO (`0`=NKRO enabled, `1`=6KRO)
- `23..25` (`u16` LE): Wired backlight sleep timeout (seconds)
- `63`: Performance precision mode index

### 4.3 Per-Key Magnetic Travel (`0x38` / `0x39`, 10 bytes per key)

For key index `k`, offset `off = k * 10`:
- `off+0..off+2` (`u16` LE): Actuation point (`press_marker`)
- `off+2..off+4` (`u16` LE): Release point (`release_marker`)
- `off+4..off+6` (`u16` LE): Bit 14 = Rapid Trigger enabled; bits `12..0` = RT press sensitivity
- `off+6..off+8` (`u16` LE): Bits `12..0` = RT release sensitivity
- `off+8..off+10` (`u16` LE): Bits `15..12` = switch type; bits `11..0` = bottom deadzone

### 4.4 Live Travel & Calibration Telemetry (`0x36` / `0x37` + Input Report ID `0x07`)

When simulation mode (`0x36`, `[0x01]`) or calibration mode (`0x37`, `[0x01]`) is enabled, the keyboard streams Input Reports with Report ID `0x07` as 2-byte pairs `[key_idx, val]` (or multiple pairs separated by `0x07`):
- **Travel reading (`(val & 0x40) != 0`):** two consecutive frames for the same `key_idx` form a 12-bit value `raw = ((hi & 0x3F) << 6) | (lo & 0x3F)`, `depth_mm = raw * key_step_mm`.
- **Calibration raw ADC (`(val & 0x80) != 0`):** two consecutive frames for the same `key_idx` form a 14-bit ADC value `raw = ((hi & 0x7F) << 7) | (lo & 0x7F)`.
- **Calibration confirmed (`val == 0x24` / `36`):** firmware confirms `key_idx` has finished Hall-sensor calibration.

### 4.5 Advanced Magnetic Keys (`0x3A` / `0x3B`)

Referenced from the 3-byte keymap entry as `[adv_type, offset_lo, offset_hi]`:
- `128` (`0x80`): **DKS (Dynamic Keystroke)** — `[128, payload_len, (row1_cnt << 4) | row0_cnt, (row3_cnt << 4) | row2_cnt, ...segments(6B each), low_lo, low_hi, high_lo, high_hi]`.
  - Each 6-byte segment is `[code_type, hid_code, start_lo, start_hi, end_lo, end_hi]`, where bit 15 of the 16-bit threshold word is `1` for downward stroke stages (`0`=press start, `1`=bottom out) and `0` for upward release stages (`2`=release start, `3`=release end).
- `129` (`0x81`): **MT (Mod Tap)** — `[129, 6, hold_ms_lo, hold_ms_hi, hold_type, hold_code, tap_type, tap_code]`
- `130` (`0x82`): **TGL (Toggle)** — `[130, 4, hold_ms_lo, hold_ms_hi, key_type, key_code]`
- `131` (`0x83`): **SOCD (Snappy Tappy)** — `[131, (priority << 4) | 6, key1_idx, key1_type, key1_code, key2_idx, key2_type, key2_code]`
- `132` (`0x84`): **RS (Rapid Shift)** — `[132, 6, key1_idx, key1_type, key1_code, key2_idx, key2_type, key2_code]`
