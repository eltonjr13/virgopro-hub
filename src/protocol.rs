use serde::{Deserialize, Serialize};

pub const VID_VIRGOPRO: u16 = 0x28E9;
pub const PID_VIRGOPRO: u16 = 0x31CB;
pub const REPORT_ID_CONTROL: u8 = 0x06;
pub const REPORT_ID_TELEMETRY: u8 = 0x07;
pub const PAYLOAD_LEN: usize = 63;
pub const REPORT_LEN: usize = 64; // 1 byte report ID + 63 bytes payload
pub const HEADER_LEN: usize = 7;
pub const CHUNK_DATA_LEN: usize = PAYLOAD_LEN - HEADER_LEN; // 56 bytes

/// GamingKeyboard2 command opcodes
#[allow(dead_code)]
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    BeginConnect = 0x10,
    EndConnect = 0x11,
    GetDeviceMessage = 0x12,
    SetDeviceMessage = 0x13,
    GetGeneralData = 0x14,
    SetGeneralData = 0x15,
    GetDefaultKeymap = 0x16,
    GetKeymap = 0x17,
    SetKeymap = 0x18,
    GetCustomRgb = 0x19,
    SetCustomRgb = 0x1A,
    GetMacros = 0x1B,
    SetMacros = 0x1C,
    SyncLiveRgb = 0x1D,
    CloseLiveRgb = 0x1E,
    GetPower = 0x1F,
    FactoryReset = 0x20,
    GetLightRect = 0x21,
    GetProfile = 0x30,
    SetProfile = 0x31,
    GetFnDefaultKeymap = 0x32,
    GetFnKeymap = 0x33,
    SetFnKeymap = 0x34,
    SetFnLockList = 0x35,
    MagneticSimTest = 0x36,
    MagneticCalibration = 0x37,
    ReadButtonTravel = 0x38,
    WriteButtonTravel = 0x39,
    ReadAdvancedKeys = 0x3A,
    WriteAdvancedKeys = 0x3B,
    GetStatus = 0x55,
}

/// Computes the 16-bit little-endian sum checksum of a 63-byte packet payload
/// with bytes 4 and 5 zeroed.
pub fn compute_checksum(payload: &[u8]) -> (u8, u8) {
    let sum: u32 = payload
        .iter()
        .enumerate()
        .map(|(i, &b)| if i == 4 || i == 5 { 0u32 } else { b as u32 })
        .sum();
    ((sum & 0xFF) as u8, ((sum >> 8) & 0xFF) as u8)
}

/// Builds a 64-byte HID output report (Report ID 0x06 + 63-byte framed payload).
pub fn build_packet(cmd: u8, addr: u16, data: &[u8], expected_len: usize) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID_CONTROL;

    let payload = &mut report[1..];
    payload[0] = cmd;
    payload[1] = (addr & 0xFF) as u8;
    payload[2] = ((addr >> 8) & 0xFF) as u8;
    payload[3] = expected_len.min(CHUNK_DATA_LEN) as u8;
    payload[4] = 0x00;
    payload[5] = 0x00;
    payload[6] = 0x00;

    let copy_len = data.len().min(CHUNK_DATA_LEN);
    payload[HEADER_LEN..HEADER_LEN + copy_len].copy_from_slice(&data[..copy_len]);

    let (sum_lo, sum_hi) = compute_checksum(payload);
    payload[4] = sum_lo;
    payload[5] = sum_hi;

    report
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub valid_data: bool,
    pub product_id: u16,
    pub key_rect_size: usize,
    pub macro_space_size: usize,
    pub key_size: usize,
    pub key_travel_size: usize,
    pub advanced_key_storage_size: usize,
    pub device_type: u8,
    pub firmware_version: String,
    pub light_rank_max: u8,
    pub speed_rank_max: u8,
    /// Precision step in mm (e.g. 0.1, 0.01, or 0.001)
    pub key_step_mm: f32,
    pub key_max_marker: u16,
    pub pr_max: u16,
    pub pr_min: u16,
    pub fast_pr_max: u16,
    pub fast_pr_min: u16,
    pub base_deadzone_max: u16,
    pub default_press_marker: u16,
    pub default_release_marker: u16,
    pub default_fast_trigger_en: bool,
    pub default_fast_press_marker: u16,
    pub default_fast_release_marker: u16,
    pub default_base_deadzone: u16,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            valid_data: false,
            product_id: PID_VIRGOPRO,
            key_rect_size: 225,
            macro_space_size: 1024,
            key_size: 69,
            key_travel_size: 750,
            advanced_key_storage_size: 1024,
            device_type: 0,
            firmware_version: "0.13".to_string(),
            light_rank_max: 4,
            speed_rank_max: 4,
            key_step_mm: 0.1,
            key_max_marker: 35,
            pr_max: 33,
            pr_min: 5,
            fast_pr_max: 31,
            fast_pr_min: 1,
            base_deadzone_max: 10,
            default_press_marker: 20,
            default_release_marker: 20,
            default_fast_trigger_en: false,
            default_fast_press_marker: 1,
            default_fast_release_marker: 1,
            default_base_deadzone: 0,
        }
    }
}

impl DeviceInfo {
    pub fn from_bytes(p: &[u8]) -> Self {
        let mut buf = [0u8; 64];
        let n = p.len().min(64);
        buf[..n].copy_from_slice(&p[..n]);

        let u16_le = |lo: usize, hi: usize| u16::from_le_bytes([buf[lo], buf[hi]]);

        let step_raw = buf[16];
        let unit = if (step_raw & 0x80) != 0 {
            0.001f32
        } else {
            0.01f32
        };
        let mult = (step_raw & 0x7F) as f32;
        let key_step_mm = if mult > 0.0 {
            ((mult * unit) * 1000.0).round() / 1000.0
        } else {
            0.01
        };

        let firmware_version = if buf[11] == 0 && buf[10] == 0 {
            "1.0".to_string()
        } else {
            format!("{:x}.{:x}", buf[11], buf[10])
        };

        Self {
            valid_data: u16_le(0, 1) == 0,
            product_id: u16_le(2, 3),
            key_rect_size: (buf[4] as usize) * 3,
            macro_space_size: (buf[5] as usize) * 256,
            key_size: buf[6] as usize,
            key_travel_size: (buf[7] as usize) * 10,
            advanced_key_storage_size: (buf[8] as usize) * 64,
            device_type: buf[9],
            firmware_version,
            light_rank_max: if buf[12] == 0 { 4 } else { buf[12] },
            speed_rank_max: if buf[13] == 0 { 4 } else { buf[13] },
            key_step_mm,
            key_max_marker: u16_le(17, 18),
            pr_max: u16_le(19, 20),
            pr_min: u16_le(21, 22),
            fast_pr_max: u16_le(23, 24),
            fast_pr_min: u16_le(25, 26),
            base_deadzone_max: u16_le(27, 28),
            default_press_marker: u16_le(29, 30),
            default_release_marker: u16_le(31, 32),
            default_fast_trigger_en: buf[33] != 0,
            default_fast_press_marker: u16_le(37, 38),
            default_fast_release_marker: u16_le(39, 40),
            default_base_deadzone: u16_le(41, 42),
        }
    }

    pub fn max_travel_mm(&self) -> f32 {
        (self.key_max_marker as f32) * self.key_step_mm
    }

    pub fn pr_min_mm(&self) -> f32 {
        (self.pr_min as f32) * self.key_step_mm
    }

    pub fn pr_max_mm(&self) -> f32 {
        (self.pr_max as f32) * self.key_step_mm
    }

    pub fn fast_pr_min_mm(&self) -> f32 {
        (self.fast_pr_min as f32) * self.key_step_mm
    }

    pub fn fast_pr_max_mm(&self) -> f32 {
        (self.fast_pr_max as f32) * self.key_step_mm
    }

    pub fn deadzone_max_mm(&self) -> f32 {
        (self.base_deadzone_max as f32) * self.key_step_mm
    }

    pub fn decimals(&self) -> usize {
        if self.key_step_mm < 0.009 {
            3
        } else {
            2
        }
    }

    /// Available precision modes filtered by `step >= key_step_mm` (matches official driver `lD`).
    pub fn performance_modes(&self) -> Vec<PerformanceMode> {
        let all = [
            ("Equilibrado (0.05 mm)", 0.05f32),
            ("Esports (0.01 mm)", 0.01f32),
            ("Frenético (0.005 mm)", 0.005f32),
            ("Extremo (0.001 mm)", 0.001f32),
        ];
        let filtered: Vec<_> = all
            .into_iter()
            .filter(|(_, step)| *step + 1e-6 >= self.key_step_mm)
            .collect();
        let len = filtered.len();
        filtered
            .into_iter()
            .enumerate()
            .map(|(idx, (name, step_mm))| PerformanceMode {
                name,
                step_mm,
                protocol_value: (len - idx - 1) as u8,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PerformanceMode {
    pub name: &'static str,
    #[allow(dead_code)]
    pub step_mm: f32,
    pub protocol_value: u8,
}

/// 19 onboard lighting modes (`Lo` for PID 0x31CB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightModeInfo {
    pub id: u8,
    pub name: &'static str,
    pub has_brightness: bool,
    pub has_speed: bool,
    pub has_direction: bool,
    pub has_rgb: bool,
}

pub const LIGHT_MODES: &[LightModeInfo] = &[
    LightModeInfo {
        id: 0,
        name: "Onda (Wave)",
        has_brightness: true,
        has_speed: true,
        has_direction: true,
        has_rgb: true,
    },
    LightModeInfo {
        id: 1,
        name: "Nuvem Colorida",
        has_brightness: true,
        has_speed: true,
        has_direction: true,
        has_rgb: true,
    },
    LightModeInfo {
        id: 2,
        name: "Neon",
        has_brightness: true,
        has_speed: true,
        has_direction: true,
        has_rgb: false,
    },
    LightModeInfo {
        id: 3,
        name: "Espiral (Swirl)",
        has_brightness: true,
        has_speed: true,
        has_direction: true,
        has_rgb: true,
    },
    LightModeInfo {
        id: 4,
        name: "Florescer (Bloom)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: false,
    },
    LightModeInfo {
        id: 5,
        name: "Voo (Fly)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 6,
        name: "Travessia (Cross)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 7,
        name: "Chuva (Rain)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 8,
        name: "Espectro (Spectrum)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: false,
    },
    LightModeInfo {
        id: 9,
        name: "Respiração",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 10,
        name: "Estático (Fixo)",
        has_brightness: true,
        has_speed: false,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 11,
        name: "Ondulação (Ripple)",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 12,
        name: "Laser",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 13,
        name: "Ponto Único",
        has_brightness: true,
        has_speed: true,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 14,
        name: "Difusão (Spread)",
        has_brightness: true,
        has_speed: false,
        has_direction: true,
        has_rgb: false,
    },
    LightModeInfo {
        id: 15,
        name: "Varredura (Scan)",
        has_brightness: true,
        has_speed: false,
        has_direction: false,
        has_rgb: true,
    },
    LightModeInfo {
        id: 16,
        name: "Gradiente",
        has_brightness: true,
        has_speed: false,
        has_direction: false,
        has_rgb: false,
    },
    LightModeInfo {
        id: 17,
        name: "Custom por Tecla",
        has_brightness: true,
        has_speed: false,
        has_direction: false,
        has_rgb: false,
    },
    LightModeInfo {
        id: 18,
        name: "Desligado",
        has_brightness: false,
        has_speed: false,
        has_direction: false,
        has_rgb: false,
    },
];

/// Wrapper around the 64-byte `getdData` / `setData` settings block.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GeneralSettings {
    pub raw: Vec<u8>,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        let mut raw = vec![0u8; 64];
        raw[2] = 0x04;
        raw[3] = 0x02;
        raw[4] = 0x01;
        raw[5] = 0x01;
        raw[6] = 0xFF;
        raw[15] = 0x78;
        raw[17] = 0x58;
        raw[18] = 0x02;
        raw[19] = 0x78;
        raw[21] = 0x58;
        raw[22] = 0x02;
        raw[23] = 0x58;
        raw[24] = 0x02;
        raw[27] = 0x01;
        raw[28] = 0xFF;
        raw[32] = 0x04;
        raw[33] = 0x01;
        raw[35] = 0x01;
        raw[36] = 0xFF;
        raw[40] = 0x04;
        Self { raw }
    }
}

impl GeneralSettings {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut raw = vec![0u8; 64];
        let n = bytes.len().min(64);
        raw[..n].copy_from_slice(&bytes[..n]);
        Self { raw }
    }

    pub fn light_mode(&self) -> u8 {
        self.raw[1]
    }
    pub fn set_light_mode(&mut self, mode: u8) {
        self.raw[1] = mode;
    }

    pub fn brightness(&self) -> u8 {
        self.raw[2]
    }
    pub fn set_brightness(&mut self, level: u8) {
        self.raw[2] = level;
    }

    /// UI speed 0 (slowest) ..= 4 (fastest), inverted in protocol byte `raw[3]`.
    pub fn speed_ui(&self) -> u8 {
        4u8.saturating_sub(self.raw[3].min(4))
    }
    pub fn set_speed_ui(&mut self, speed_ui: u8) {
        self.raw[3] = 4u8.saturating_sub(speed_ui.min(4));
    }

    pub fn direction(&self) -> u8 {
        self.raw[4]
    }
    pub fn set_direction(&mut self, dir: u8) {
        self.raw[4] = dir;
    }

    pub fn rainbow(&self) -> bool {
        self.raw[5] == 1
    }
    pub fn set_rainbow(&mut self, rainbow: bool) {
        self.raw[5] = if rainbow { 1 } else { 0 };
    }

    pub fn rgb(&self) -> [u8; 3] {
        [self.raw[6], self.raw[7], self.raw[8]]
    }
    pub fn set_rgb(&mut self, rgb: [u8; 3]) {
        self.raw[6] = rgb[0];
        self.raw[7] = rgb[1];
        self.raw[8] = rgb[2];
    }

    pub fn win_lock(&self) -> bool {
        self.raw[12] != 0
    }
    pub fn set_win_lock(&mut self, locked: bool) {
        self.raw[12] = if locked { 1 } else { 0 };
    }

    pub fn nkro(&self) -> bool {
        self.raw[13] == 0
    }
    pub fn set_nkro(&mut self, enabled: bool) {
        self.raw[13] = if enabled { 0 } else { 1 };
    }

    pub fn wired_backlight_timeout_min(&self) -> u16 {
        let secs = u16::from_le_bytes([self.raw[23], self.raw[24]]);
        secs / 60
    }
    pub fn set_wired_backlight_timeout_min(&mut self, mins: u16) {
        let secs = mins.saturating_mul(60);
        let [lo, hi] = secs.to_le_bytes();
        self.raw[23] = lo;
        self.raw[24] = hi;
    }

    pub fn performance_mode(&self) -> u8 {
        self.raw[63]
    }
    pub fn set_performance_mode(&mut self, mode: u8) {
        self.raw[63] = mode;
    }
}

/// Decoded 10-byte per-key magnetic switch configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyTravelConfig {
    pub press_marker: u16,
    pub release_marker: u16,
    pub rapid_trigger_en: bool,
    pub rt_press_marker: u16,
    pub rt_release_marker: u16,
    pub base_deadzone: u16,
    pub switch_type: u8,
    word2_bit15: bool,
    word2_bit13: bool,
    word3_top3: u16,
}

impl KeyTravelConfig {
    pub fn decode(slice: &[u8]) -> Self {
        let w0 = u16::from_le_bytes([slice[0], slice[1]]);
        let w1 = u16::from_le_bytes([slice[2], slice[3]]);
        let w2 = u16::from_le_bytes([slice[4], slice[5]]);
        let w3 = u16::from_le_bytes([slice[6], slice[7]]);
        let w4 = u16::from_le_bytes([slice[8], slice[9]]);

        Self {
            press_marker: w0,
            release_marker: w1,
            rapid_trigger_en: ((w2 >> 14) & 1) != 0,
            rt_press_marker: w2 & 0x1FFF,
            rt_release_marker: w3 & 0x1FFF,
            base_deadzone: w4 & 0x0FFF,
            switch_type: ((w4 >> 12) & 0x0F) as u8,
            word2_bit15: (w2 & 0x8000) != 0,
            word2_bit13: (w2 & 0x2000) != 0,
            word3_top3: w3 & 0xE000,
        }
    }

    pub fn encode(&self) -> [u8; 10] {
        let mut out = [0u8; 10];
        let mut w2 = self.rt_press_marker & 0x1FFF;
        if self.rapid_trigger_en {
            w2 |= 1 << 14;
        }
        if self.word2_bit15 {
            w2 |= 0x8000;
        }
        if self.word2_bit13 {
            w2 |= 0x2000;
        }

        let w3 = self.word3_top3 | (self.rt_release_marker & 0x1FFF);
        let w4 = (((self.switch_type as u16) & 0x0F) << 12) | (self.base_deadzone & 0x0FFF);

        out[0..2].copy_from_slice(&self.press_marker.to_le_bytes());
        out[2..4].copy_from_slice(&self.release_marker.to_le_bytes());
        out[4..6].copy_from_slice(&w2.to_le_bytes());
        out[6..8].copy_from_slice(&w3.to_le_bytes());
        out[8..10].copy_from_slice(&w4.to_le_bytes());
        out
    }

    pub fn from_defaults(info: &DeviceInfo) -> Self {
        Self {
            press_marker: info.default_press_marker,
            release_marker: info.default_release_marker,
            rapid_trigger_en: info.default_fast_trigger_en,
            rt_press_marker: info.default_fast_press_marker,
            rt_release_marker: info.default_fast_release_marker,
            base_deadzone: info.default_base_deadzone,
            switch_type: 0,
            word2_bit15: false,
            word2_bit13: false,
            word3_top3: 0,
        }
    }
}

/// Output key action used across DKS, Mod Tap (MT), Toggle (TGL), SOCD, and Rapid Shift (RS).
/// `code_type = 1` -> normal HID Usage ID (Page 0x07), `code_type = 2` -> modifier bitmask, `code_type = 3` -> mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyAction {
    pub code_type: u8,
    pub hid_code: u8,
}

#[allow(dead_code)]
impl KeyAction {
    pub fn normal(hid_usage: u8) -> Self {
        Self {
            code_type: 1,
            hid_code: hid_usage,
        }
    }

    pub fn modifier(mod_mask: u8) -> Self {
        Self {
            code_type: 2,
            hid_code: mod_mask,
        }
    }
}

/// Single trigger interval inside a DKS row.
/// Stages: `0` = Press Start (low↓), `1` = Bottom Out (high↓), `2` = Release Start (high↑), `3` = Release End (low↑).
/// `start_stage == end_stage` fires a tap/pulse at that stage; `start_stage < end_stage` holds between stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DksSegment {
    pub start_stage: u8,
    pub end_stage: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DksRow {
    pub action: Option<KeyAction>,
    pub segments: Vec<DksSegment>,
}

/// Dynamic Keystroke (`0x80` / 128) — up to 4 output actions triggered at 4 stroke stages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DksBinding {
    pub key_index: u8,
    /// Lower threshold in `key_step_mm` units (Stage 0 press & Stage 3 release)
    pub point_low_marker: u16,
    /// Upper/bottom threshold in `key_step_mm` units (Stage 1 press & Stage 2 release)
    pub point_high_marker: u16,
    pub rows: [DksRow; 4],
}

impl DksBinding {
    fn encode_stage_word(stage: u8, low: u16, high: u16) -> [u8; 2] {
        let marker = match stage {
            0 | 3 => low,
            _ => high,
        } & 0x7FFF;
        let word = match stage {
            0 | 1 => marker | 0x8000, // downward stroke bit 15 = 1
            _ => marker,              // upward release bit 15 = 0
        };
        word.to_le_bytes()
    }

    fn decode_stage_word(word: u16, low: u16, high: u16) -> u8 {
        let downward = (word & 0x8000) != 0;
        let val = word & 0x7FFF;
        let closer_to_high = val.abs_diff(high) < val.abs_diff(low);
        match (downward, closer_to_high) {
            (true, false) => 0,
            (true, true) => 1,
            (false, true) => 2,
            (false, false) => 3,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut counts = [0u8; 4];
        let mut seg_bytes = Vec::new();

        for (i, row) in self.rows.iter().enumerate() {
            if let Some(action) = row.action {
                for seg in &row.segments {
                    if counts[i] >= 4 {
                        break;
                    }
                    let s = Self::encode_stage_word(
                        seg.start_stage,
                        self.point_low_marker,
                        self.point_high_marker,
                    );
                    let e = Self::encode_stage_word(
                        seg.end_stage,
                        self.point_low_marker,
                        self.point_high_marker,
                    );
                    seg_bytes.push(action.code_type);
                    seg_bytes.push(action.hid_code);
                    seg_bytes.push(s[0]);
                    seg_bytes.push(s[1]);
                    seg_bytes.push(e[0]);
                    seg_bytes.push(e[1]);
                    counts[i] += 1;
                }
            }
        }

        let [low_lo, low_hi] = self.point_low_marker.to_le_bytes();
        let [high_lo, high_hi] = self.point_high_marker.to_le_bytes();
        seg_bytes.extend_from_slice(&[low_lo, low_hi, high_lo, high_hi]);

        let c01 = ((counts[1] & 0x0F) << 4) | (counts[0] & 0x0F);
        let c23 = ((counts[3] & 0x0F) << 4) | (counts[2] & 0x0F);
        let payload_len = (2 + seg_bytes.len()) as u8;

        let mut out = Vec::with_capacity(4 + seg_bytes.len());
        out.push(128);
        out.push(payload_len);
        out.push(c01);
        out.push(c23);
        out.extend_from_slice(&seg_bytes);
        out
    }

    pub fn from_bytes(key_index: u8, slice: &[u8]) -> Option<Self> {
        if slice.len() < 8 || slice[0] != 128 {
            return None;
        }
        let c0 = (slice[2] & 0x0F) as usize;
        let c1 = ((slice[2] >> 4) & 0x0F) as usize;
        let c2 = (slice[3] & 0x0F) as usize;
        let c3 = ((slice[3] >> 4) & 0x0F) as usize;
        let counts = [c0, c1, c2, c3];
        let total_segs: usize = counts.iter().sum();
        let expected_min = 4 + total_segs * 6 + 4;
        if slice.len() < expected_min {
            return None;
        }
        let tail = &slice[slice.len() - 4..];
        let point_low_marker = u16::from_le_bytes([tail[0], tail[1]]);
        let point_high_marker = u16::from_le_bytes([tail[2], tail[3]]);

        let mut rows: [DksRow; 4] = Default::default();
        let mut cursor = 4usize;
        for (row_idx, &cnt) in counts.iter().enumerate() {
            for _ in 0..cnt {
                let code_type = slice[cursor];
                let hid_code = slice[cursor + 1];
                let sw = u16::from_le_bytes([slice[cursor + 2], slice[cursor + 3]]);
                let ew = u16::from_le_bytes([slice[cursor + 4], slice[cursor + 5]]);
                cursor += 6;

                rows[row_idx].action = Some(KeyAction {
                    code_type,
                    hid_code,
                });
                rows[row_idx].segments.push(DksSegment {
                    start_stage: Self::decode_stage_word(sw, point_low_marker, point_high_marker),
                    end_stage: Self::decode_stage_word(ew, point_low_marker, point_high_marker),
                });
            }
        }

        Some(Self {
            key_index,
            point_low_marker,
            point_high_marker,
            rows,
        })
    }
}

/// Mod Tap (`0x81` / 129) — Hold >= `hold_ms` triggers `hold_action`, Tap triggers `tap_action`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModTapBinding {
    pub key_index: u8,
    pub hold_ms: u16,
    pub hold_action: KeyAction,
    pub tap_action: KeyAction,
}

impl ModTapBinding {
    pub fn to_bytes(&self) -> Vec<u8> {
        let [t_lo, t_hi] = self.hold_ms.to_le_bytes();
        vec![
            129,
            6,
            t_lo,
            t_hi,
            self.hold_action.code_type,
            self.hold_action.hid_code,
            self.tap_action.code_type,
            self.tap_action.hid_code,
        ]
    }

    pub fn from_bytes(key_index: u8, slice: &[u8]) -> Option<Self> {
        if slice.len() < 8 || slice[0] != 129 {
            return None;
        }
        Some(Self {
            key_index,
            hold_ms: u16::from_le_bytes([slice[2], slice[3]]),
            hold_action: KeyAction {
                code_type: slice[4],
                hid_code: slice[5],
            },
            tap_action: KeyAction {
                code_type: slice[6],
                hid_code: slice[7],
            },
        })
    }
}

/// Toggle Key (`0x82` / 130) — Tap toggles continuous hold ON/OFF; hold >= `hold_ms` acts normally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleBinding {
    pub key_index: u8,
    pub hold_ms: u16,
    pub action: KeyAction,
}

impl ToggleBinding {
    pub fn to_bytes(&self) -> Vec<u8> {
        let [t_lo, t_hi] = self.hold_ms.to_le_bytes();
        vec![
            130,
            4,
            t_lo,
            t_hi,
            self.action.code_type,
            self.action.hid_code,
        ]
    }

    pub fn from_bytes(key_index: u8, slice: &[u8]) -> Option<Self> {
        if slice.len() < 6 || slice[0] != 130 {
            return None;
        }
        Some(Self {
            key_index,
            hold_ms: u16::from_le_bytes([slice[2], slice[3]]),
            action: KeyAction {
                code_type: slice[4],
                hid_code: slice[5],
            },
        })
    }
}

/// SOCD / Snappy Tappy priority mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocdPriority {
    LastInput = 0,
    Neutral = 1,
    FirstKey = 2,
    SecondKey = 3,
}

impl SocdPriority {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::LastInput,
            1 => Self::Neutral,
            2 => Self::FirstKey,
            3 => Self::SecondKey,
            _ => Self::LastInput,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LastInput => "Última tecla (Last Input / Snap Tap)",
            Self::Neutral => "Neutro (ambas cancelam)",
            Self::FirstKey => "Prioridade Tecla 1",
            Self::SecondKey => "Prioridade Tecla 2",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SocdBinding {
    pub key1_index: u8,
    pub key1_code_type: u8,
    pub key1_hid_code: u8,
    pub key2_index: u8,
    pub key2_code_type: u8,
    pub key2_hid_code: u8,
    pub priority: SocdPriority,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RapidShiftBinding {
    pub key1_index: u8,
    pub key1_code_type: u8,
    pub key1_hid_code: u8,
    pub key2_index: u8,
    pub key2_code_type: u8,
    pub key2_hid_code: u8,
}

/// Decoded advanced key entry from the `advancedKeys` storage area + keymap pointers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AdvancedKeyEntry {
    Dks(DksBinding),
    ModTap(ModTapBinding),
    Toggle(ToggleBinding),
    Socd(SocdBinding),
    RapidShift(RapidShiftBinding),
}

impl AdvancedKeyEntry {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Dks(d) => d.to_bytes(),
            Self::ModTap(m) => m.to_bytes(),
            Self::Toggle(t) => t.to_bytes(),
            Self::Socd(s) => vec![
                131,
                (((s.priority as u8) & 0x0F) << 4) | 6,
                s.key1_index,
                s.key1_code_type,
                s.key1_hid_code,
                s.key2_index,
                s.key2_code_type,
                s.key2_hid_code,
            ],
            Self::RapidShift(r) => vec![
                132,
                6,
                r.key1_index,
                r.key1_code_type,
                r.key1_hid_code,
                r.key2_index,
                r.key2_code_type,
                r.key2_hid_code,
            ],
        }
    }

    pub fn type_tag(&self) -> u8 {
        match self {
            Self::Dks(_) => 128,
            Self::ModTap(_) => 129,
            Self::Toggle(_) => 130,
            Self::Socd(_) => 131,
            Self::RapidShift(_) => 132,
        }
    }

    pub fn key_indices(&self) -> Vec<u8> {
        match self {
            Self::Dks(d) => vec![d.key_index],
            Self::ModTap(m) => vec![m.key_index],
            Self::Toggle(t) => vec![t.key_index],
            Self::Socd(s) => vec![s.key1_index, s.key2_index],
            Self::RapidShift(r) => vec![r.key1_index, r.key2_index],
        }
    }
}

/// Parses existing advanced key entries from `(keymap, advanced_storage)`.
pub fn parse_advanced_keys(keymap: &[u8], adv_storage: &[u8]) -> Vec<AdvancedKeyEntry> {
    let mut entries = Vec::new();
    let mut seen_offsets = std::collections::HashSet::new();

    for key_idx in 0..(keymap.len() / 3) {
        let tag = keymap[key_idx * 3];
        if !(128..=132).contains(&tag) {
            continue;
        }
        let off = u16::from_le_bytes([keymap[key_idx * 3 + 1], keymap[key_idx * 3 + 2]]) as usize;
        if off + 2 > adv_storage.len() {
            continue;
        }
        let payload_len = (adv_storage[off + 1] & 0x0F) as usize;
        let full_len = if tag == 131 {
            8
        } else {
            2 + (adv_storage[off + 1] as usize)
        };
        if off + full_len > adv_storage.len() {
            continue;
        }
        let slice = &adv_storage[off..off + full_len];

        match tag {
            128 => {
                if let Some(dks) = DksBinding::from_bytes(key_idx as u8, slice) {
                    entries.push(AdvancedKeyEntry::Dks(dks));
                }
            }
            129 => {
                if let Some(mt) = ModTapBinding::from_bytes(key_idx as u8, slice) {
                    entries.push(AdvancedKeyEntry::ModTap(mt));
                }
            }
            130 => {
                if let Some(tgl) = ToggleBinding::from_bytes(key_idx as u8, slice) {
                    entries.push(AdvancedKeyEntry::Toggle(tgl));
                }
            }
            131 if slice.len() >= 8 && payload_len == 6 => {
                if seen_offsets.insert(off) {
                    entries.push(AdvancedKeyEntry::Socd(SocdBinding {
                        priority: SocdPriority::from_u8((slice[1] >> 4) & 0x0F),
                        key1_index: slice[2],
                        key1_code_type: slice[3],
                        key1_hid_code: slice[4],
                        key2_index: slice[5],
                        key2_code_type: slice[6],
                        key2_hid_code: slice[7],
                    }));
                }
            }
            132 if slice.len() >= 8 && seen_offsets.insert(off) => {
                entries.push(AdvancedKeyEntry::RapidShift(RapidShiftBinding {
                    key1_index: slice[2],
                    key1_code_type: slice[3],
                    key1_hid_code: slice[4],
                    key2_index: slice[5],
                    key2_code_type: slice[6],
                    key2_hid_code: slice[7],
                }));
            }
            _ => {}
        }
    }

    entries
}

/// Serializes `entries` back into `(updated_keymap, updated_advanced_storage)`.
pub fn encode_advanced_keys(
    entries: &[AdvancedKeyEntry],
    default_keymap: &[u8],
    current_keymap: &[u8],
    storage_size: usize,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut keymap = current_keymap.to_vec();
    for i in (0..keymap.len()).step_by(3) {
        if i + 2 < keymap.len() && (128..=132).contains(&keymap[i]) && i + 2 < default_keymap.len()
        {
            keymap[i] = default_keymap[i];
            keymap[i + 1] = default_keymap[i + 1];
            keymap[i + 2] = default_keymap[i + 2];
        }
    }

    let mut storage = Vec::new();
    for entry in entries {
        let bytes = entry.to_bytes();
        let off = storage.len();
        if off + bytes.len() > storage_size {
            return Err(format!(
                "Tamanho das teclas avançadas ({}) excede o limite ({} bytes)",
                off + bytes.len(),
                storage_size
            ));
        }
        let [off_lo, off_hi] = (off as u16).to_le_bytes();
        let tag = entry.type_tag();
        for k_idx in entry.key_indices() {
            let pos = (k_idx as usize) * 3;
            if pos + 2 < keymap.len() {
                keymap[pos] = tag;
                keymap[pos + 1] = off_lo;
                keymap[pos + 2] = off_hi;
            }
        }
        storage.extend_from_slice(&bytes);
    }

    storage.resize(storage_size, 0);
    Ok((keymap, storage))
}

/// Decoded live events arriving asynchronously on Report ID `0x07` during
/// simulation test (`0x36`) or Hall calibration (`0x37`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TelemetryEvent {
    Travel { key_index: u8, depth_mm: f32 },
    CalibrationAdc { key_index: u8, raw_adc: u16 },
    CalibrationDone { key_index: u8 },
}

/// Stateful decoder for live Hall-sensor travel & calibration reports on Report ID `0x07`.
#[derive(Debug, Default)]
pub struct TelemetryDecoder {
    pending_travel_key: Option<u8>,
    pending_travel_lo: u16,
    pending_adc_key: Option<u8>,
    pending_adc_lo: u16,
}

impl TelemetryDecoder {
    pub fn reset(&mut self) {
        self.pending_travel_key = None;
        self.pending_travel_lo = 0;
        self.pending_adc_key = None;
        self.pending_adc_lo = 0;
    }

    /// Feeds payload bytes (excluding leading Report ID `0x07`) and returns decoded events.
    pub fn feed(&mut self, data: &[u8], key_step_mm: f32) -> Vec<TelemetryEvent> {
        let mut events = Vec::new();
        if data.len() > 2 {
            for chunk in data.split(|&b| b == REPORT_ID_TELEMETRY) {
                if chunk.len() >= 2 {
                    self.feed_pair(chunk[0], chunk[1], key_step_mm, &mut events);
                }
            }
        } else if data.len() == 2 {
            self.feed_pair(data[0], data[1], key_step_mm, &mut events);
        }
        events
    }

    fn feed_pair(&mut self, key_idx: u8, val: u8, key_step_mm: f32, out: &mut Vec<TelemetryEvent>) {
        // Calibration confirmed flag (0x24 = 36)
        if val == 36 {
            out.push(TelemetryEvent::CalibrationDone { key_index: key_idx });
            return;
        }

        // 14-bit raw ADC frame during calibration (bit 7 = 1)
        if (val & 0x80) != 0 {
            if self.pending_adc_key != Some(key_idx) {
                self.pending_adc_key = Some(key_idx);
                self.pending_adc_lo = (val & 0x7F) as u16;
            } else {
                let raw_adc = (((val & 0x7F) as u16) << 7) | self.pending_adc_lo;
                self.pending_adc_key = None;
                self.pending_adc_lo = 0;
                out.push(TelemetryEvent::CalibrationAdc {
                    key_index: key_idx,
                    raw_adc,
                });
            }
            return;
        }

        // 12-bit live travel frame (bit 6 = 1)
        if (val & 0x40) != 0 {
            if self.pending_travel_key != Some(key_idx) {
                self.pending_travel_key = Some(key_idx);
                self.pending_travel_lo = (val & 0x3F) as u16;
            } else {
                let raw = (((val & 0x3F) as u16) << 6) | self.pending_travel_lo;
                self.pending_travel_key = None;
                self.pending_travel_lo = 0;
                let mm = (raw as f32) * key_step_mm;
                if mm <= 4.5 {
                    out.push(TelemetryEvent::Travel {
                        key_index: key_idx,
                        depth_mm: mm,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_and_packet_framing_match_js_reference() {
        let pkt = build_packet(Command::GetDeviceMessage as u8, 0, &[], 56);
        assert_eq!(pkt[0], 0x06);
        assert_eq!(pkt[1], 0x12);
        assert_eq!(pkt[2], 0x00);
        assert_eq!(pkt[3], 0x00);
        assert_eq!(pkt[4], 56);
        assert_eq!(pkt[5], 0x4A);
        assert_eq!(pkt[6], 0x00);
        assert_eq!(pkt[7], 0x00);
    }

    #[test]
    fn key_travel_roundtrip() {
        let cfg = KeyTravelConfig {
            press_marker: 15,
            release_marker: 18,
            rapid_trigger_en: true,
            rt_press_marker: 2,
            rt_release_marker: 3,
            base_deadzone: 1,
            switch_type: 2,
            word2_bit15: false,
            word2_bit13: false,
            word3_top3: 0,
        };
        let bytes = cfg.encode();
        let decoded = KeyTravelConfig::decode(&bytes);
        assert_eq!(cfg, decoded);
    }

    #[test]
    fn dks_mt_tgl_socd_roundtrip() {
        let default_keymap = vec![
            0x02, 0x00, 0x1A, // 0: W
            0x02, 0x00, 0x39, // 1: Caps
            0x02, 0x00, 0x06, // 2: C
            0x02, 0x00, 0x04, // 3: A
            0x02, 0x00, 0x07, // 4: D
        ];

        // DKS: press low -> hold W (0..3), press bottom -> hold LShift (1..2)
        let dks = AdvancedKeyEntry::Dks(DksBinding {
            key_index: 0,
            point_low_marker: 10,
            point_high_marker: 30,
            rows: [
                DksRow {
                    action: Some(KeyAction::normal(0x1A)),
                    segments: vec![DksSegment {
                        start_stage: 0,
                        end_stage: 3,
                    }],
                },
                DksRow {
                    action: Some(KeyAction::modifier(0x02)),
                    segments: vec![DksSegment {
                        start_stage: 1,
                        end_stage: 2,
                    }],
                },
                DksRow::default(),
                DksRow::default(),
            ],
        });

        // Mod Tap: Caps -> Hold LCtrl, Tap Esc (200ms)
        let mt = AdvancedKeyEntry::ModTap(ModTapBinding {
            key_index: 1,
            hold_ms: 200,
            hold_action: KeyAction::modifier(0x01),
            tap_action: KeyAction::normal(0x29),
        });

        // Toggle: C -> toggle crouch (150ms)
        let tgl = AdvancedKeyEntry::Toggle(ToggleBinding {
            key_index: 2,
            hold_ms: 150,
            action: KeyAction::normal(0x06),
        });

        // SOCD: A + D Last Input
        let socd = AdvancedKeyEntry::Socd(SocdBinding {
            key1_index: 3,
            key1_code_type: 1,
            key1_hid_code: 0x04,
            key2_index: 4,
            key2_code_type: 1,
            key2_hid_code: 0x07,
            priority: SocdPriority::LastInput,
        });

        let all = vec![dks, mt, tgl, socd];
        let (km, adv) = encode_advanced_keys(&all, &default_keymap, &default_keymap, 256)
            .expect("encode all advanced keys");
        let parsed = parse_advanced_keys(&km, &adv);
        assert_eq!(parsed, all);
    }

    #[test]
    fn telemetry_decoder_handles_travel_adc_and_calibration_done() {
        let mut dec = TelemetryDecoder::default();
        // Travel 20 (2.0mm at 0.1mm step) -> lo=20 (0x14), hi=0
        assert!(dec.feed(&[17, 0x40 | 0x14], 0.1).is_empty());
        let evs = dec.feed(&[17, 0x40], 0.1);
        assert_eq!(evs.len(), 1);
        match evs[0] {
            TelemetryEvent::Travel {
                key_index,
                depth_mm,
            } => {
                assert_eq!(key_index, 17);
                assert!((depth_mm - 2.0).abs() < 1e-4);
            }
            _ => panic!("expected Travel"),
        }

        // Calibration ADC 1000 = (7 << 7) | 104
        assert!(dec.feed(&[17, 0x80 | 104], 0.1).is_empty());
        let evs2 = dec.feed(&[17, 0x80 | 7], 0.1);
        assert_eq!(
            evs2,
            vec![TelemetryEvent::CalibrationAdc {
                key_index: 17,
                raw_adc: 1000
            }]
        );

        // Calibration confirmed (0x24 = 36)
        let evs3 = dec.feed(&[17, 36], 0.1);
        assert_eq!(
            evs3,
            vec![TelemetryEvent::CalibrationDone { key_index: 17 }]
        );
    }
}
