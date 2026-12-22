use serde::{Deserialize, Serialize};

pub const VID_AJAZZ_WIRED: u16 = 0xA8A4;
pub const VID_AJAZZ_24G: u16 = 0xA8A5;
pub const PID_AJ139_V2_MC: u16 = 0x2255;
pub const AJAZZ_USAGE_PAGE: u16 = 0xFF01;
pub const AJAZZ_USAGE: u16 = 0x0010;
pub const AJAZZ_REPORT_SIZE: usize = 64;

pub const DPI_MIN: u16 = 50;
pub const DPI_MAX: u16 = 26000;
pub const DPI_STAGE_COUNT: usize = 6;
pub const SLEEP_OPTIONS_MIN: &[u8] = &[1, 3, 5, 10, 20, 30, 60];

pub const SENSOR_BIT_RIPPLE: u8 = 0x01;
pub const SENSOR_BIT_ANGLE_SNAP: u8 = 0x10;
pub const SENSOR_BIT_MOTION_SYNC: u8 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MousePollingRate {
    Hz125 = 0,
    Hz250 = 1,
    Hz500 = 2,
    Hz1000 = 3,
}

impl MousePollingRate {
    pub const ALL: [Self; 4] = [Self::Hz125, Self::Hz250, Self::Hz500, Self::Hz1000];

    pub fn from_proto_byte(b: u8) -> Self {
        match b.saturating_sub(1) {
            0 => Self::Hz125,
            1 => Self::Hz250,
            2 => Self::Hz500,
            _ => Self::Hz1000,
        }
    }

    pub fn to_proto_byte(self) -> u8 {
        (self as u8) + 1
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hz125 => "125 Hz (8 ms)",
            Self::Hz250 => "250 Hz (4 ms)",
            Self::Hz500 => "500 Hz (2 ms)",
            Self::Hz1000 => "1000 Hz (1 ms)",
        }
    }

    pub fn hz(self) -> u16 {
        match self {
            Self::Hz125 => 125,
            Self::Hz250 => 250,
            Self::Hz500 => 500,
            Self::Hz1000 => 1000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseBattery {
    pub percent: u8,
    pub charging: bool,
}

/// 4-byte button binding entry (`0x08` read / `0x09` write)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseButtonBinding {
    pub kind: u8,
    pub code1: u8,
    pub code2: u8,
    pub code3: u8,
}

impl MouseButtonBinding {
    pub fn preset_label(self) -> String {
        for p in MOUSE_BUTTON_PRESETS {
            if p.binding == self {
                return p.label.to_string();
            }
        }
        if self.kind == 16 && self.code2 != 0 {
            return format!("Tecla HID 0x{:02X} (mod 0x{:02X})", self.code2, self.code1);
        }
        format!(
            "Custom ({:02X} {:02X} {:02X} {:02X})",
            self.kind, self.code1, self.code2, self.code3
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MouseButtonPreset {
    pub label: &'static str,
    pub binding: MouseButtonBinding,
}

pub const MOUSE_BUTTON_NAMES: [&str; 8] = [
    "Botão Esquerdo (LMB)",
    "Botão Direito (RMB)",
    "Botão do Meio (MMB)",
    "Lateral Voltar (Back)",
    "Lateral Avançar (Forward)",
    "Botão DPI",
    "Scroll Cima (+)",
    "Scroll Baixo (-)",
];

pub const MOUSE_BUTTON_PRESETS: &[MouseButtonPreset] = &[
    MouseButtonPreset {
        label: "Clique Esquerdo",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 1,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Clique Direito",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 2,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Clique do Meio",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 4,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Voltar (Back)",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 8,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Avançar (Forward)",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 16,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "DPI Loop +",
        binding: MouseButtonBinding {
            kind: 33,
            code1: 85,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Scroll Cima",
        binding: MouseButtonBinding {
            kind: 33,
            code1: 56,
            code2: 1,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Scroll Baixo",
        binding: MouseButtonBinding {
            kind: 33,
            code1: 56,
            code2: 255,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Desativar Botão",
        binding: MouseButtonBinding {
            kind: 32,
            code1: 0,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Volume +",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 233,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Volume -",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 234,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Mute",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 226,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Play/Pause",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 205,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Próxima Faixa",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 181,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Mídia: Faixa Anterior",
        binding: MouseButtonBinding {
            kind: 48,
            code1: 182,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Tecla: Space",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 0,
            code2: 44,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Tecla: LCtrl",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 1,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Tecla: LShift",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 2,
            code2: 0,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Tecla: Esc",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 0,
            code2: 41,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Atalho: Copiar (Ctrl+C)",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 1,
            code2: 6,
            code3: 0,
        },
    },
    MouseButtonPreset {
        label: "Atalho: Colar (Ctrl+V)",
        binding: MouseButtonBinding {
            kind: 16,
            code1: 1,
            code2: 25,
            code3: 0,
        },
    },
];

pub fn default_mouse_buttons() -> [MouseButtonBinding; 8] {
    [
        MouseButtonBinding {
            kind: 32,
            code1: 1,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 32,
            code1: 2,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 32,
            code1: 4,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 32,
            code1: 8,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 32,
            code1: 16,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 33,
            code1: 85,
            code2: 0,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 33,
            code1: 56,
            code2: 1,
            code3: 0,
        },
        MouseButtonBinding {
            kind: 33,
            code1: 56,
            code2: 255,
            code3: 0,
        },
    ]
}

/// Wrapper over the 64-byte AJ139 V2 MC configuration block (`0x0E` / `0x0F`).
/// Preserving the raw 64 bytes ensures unknown fields remain untouched on write-back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseConfig {
    pub raw: Vec<u8>,
}

impl Default for MouseConfig {
    fn default() -> Self {
        let mut raw = vec![0u8; AJAZZ_REPORT_SIZE];
        raw[9] = 2; // light_mode
        raw[10] = 4; // 1000 Hz
        raw[11] = 6; // 6 stages
        raw[12] = 2; // active stage 1 (800 DPI)
        let dpis: [u16; 6] = [400, 800, 1200, 1600, 2400, 3200];
        for (i, d) in dpis.iter().enumerate() {
            let [lo, hi] = d.to_le_bytes();
            raw[13 + i * 2] = lo;
            raw[14 + i * 2] = hi;
        }
        raw[48] = 0; // scroll forward
        raw[49] = 1; // LOD 1mm
        raw[50] = 53; // Ripple + Angle + MotionSync bits
        raw[51] = 4; // debounce 4ms
        raw[52] = 10; // sleep 10min
        raw[53] = 0; // highspeed_mode
        raw[55] = 0; // move to wake
        Self { raw }
    }
}

impl MouseConfig {
    pub fn from_response(resp: &[u8]) -> Self {
        let mut raw = vec![0u8; AJAZZ_REPORT_SIZE];
        let n = resp.len().min(AJAZZ_REPORT_SIZE);
        raw[..n].copy_from_slice(&resp[..n]);
        // Guard against uninitialized flash response
        if (raw[13] == 0 && raw[14] == 0 && raw[15] == 0)
            || (raw[13] == 0xFF && raw[14] == 0xFF && raw[15] == 0xFF)
        {
            return Self::default();
        }
        Self { raw }
    }

    pub fn polling_rate(&self) -> MousePollingRate {
        MousePollingRate::from_proto_byte(self.raw[10])
    }
    pub fn set_polling_rate(&mut self, rate: MousePollingRate) {
        self.raw[10] = rate.to_proto_byte();
    }

    pub fn dpi_count(&self) -> u8 {
        self.raw[11].clamp(1, DPI_STAGE_COUNT as u8)
    }
    pub fn set_dpi_count(&mut self, count: u8) {
        let c = count.clamp(1, DPI_STAGE_COUNT as u8);
        self.raw[11] = c;
        if self.active_dpi_index() >= c as usize {
            self.set_active_dpi_index((c - 1) as usize);
        }
    }

    pub fn active_dpi_index(&self) -> usize {
        (self.raw[12].saturating_sub(1) as usize).min(DPI_STAGE_COUNT - 1)
    }
    pub fn set_active_dpi_index(&mut self, idx: usize) {
        self.raw[12] = (idx.min(DPI_STAGE_COUNT - 1) as u8) + 1;
    }

    pub fn dpi(&self, stage: usize) -> u16 {
        let idx = stage.min(DPI_STAGE_COUNT - 1);
        u16::from_le_bytes([self.raw[13 + idx * 2], self.raw[14 + idx * 2]])
    }
    pub fn set_dpi(&mut self, stage: usize, value: u16) {
        let idx = stage.min(DPI_STAGE_COUNT - 1);
        let clamped = value.clamp(DPI_MIN, DPI_MAX);
        let [lo, hi] = clamped.to_le_bytes();
        self.raw[13 + idx * 2] = lo;
        self.raw[14 + idx * 2] = hi;
    }

    pub fn active_dpi(&self) -> u16 {
        self.dpi(self.active_dpi_index())
    }

    pub fn reverse_scroll(&self) -> bool {
        self.raw[48] != 0
    }
    pub fn set_reverse_scroll(&mut self, rev: bool) {
        self.raw[48] = if rev { 1 } else { 0 };
    }

    /// 1 = 1.0 mm (Low), 2 = 2.0 mm (High)
    pub fn lod_mm(&self) -> u8 {
        if self.raw[49] == 2 {
            2
        } else {
            1
        }
    }
    pub fn set_lod_mm(&mut self, mm: u8) {
        self.raw[49] = if mm >= 2 { 2 } else { 1 };
    }

    pub fn ripple_control(&self) -> bool {
        (self.raw[50] & SENSOR_BIT_RIPPLE) != 0
    }
    pub fn set_ripple_control(&mut self, on: bool) {
        if on {
            self.raw[50] |= SENSOR_BIT_RIPPLE;
        } else {
            self.raw[50] &= !SENSOR_BIT_RIPPLE;
        }
    }

    pub fn angle_snapping(&self) -> bool {
        (self.raw[50] & SENSOR_BIT_ANGLE_SNAP) != 0
    }
    pub fn set_angle_snapping(&mut self, on: bool) {
        if on {
            self.raw[50] |= SENSOR_BIT_ANGLE_SNAP;
        } else {
            self.raw[50] &= !SENSOR_BIT_ANGLE_SNAP;
        }
    }

    pub fn motion_sync(&self) -> bool {
        (self.raw[50] & SENSOR_BIT_MOTION_SYNC) != 0
    }
    pub fn set_motion_sync(&mut self, on: bool) {
        if on {
            self.raw[50] |= SENSOR_BIT_MOTION_SYNC;
        } else {
            self.raw[50] &= !SENSOR_BIT_MOTION_SYNC;
        }
    }

    pub fn debounce_ms(&self) -> u8 {
        self.raw[51]
    }
    pub fn set_debounce_ms(&mut self, ms: u8) {
        self.raw[51] = ms.min(30);
    }

    pub fn sleep_minutes(&self) -> u8 {
        let v = self.raw[52];
        if SLEEP_OPTIONS_MIN.contains(&v) {
            v
        } else {
            10
        }
    }
    pub fn set_sleep_minutes(&mut self, mins: u8) {
        self.raw[52] = mins;
    }

    /// `true` = Move to wake (`raw[55] == 0`), `false` = Click to wake (`raw[55] == 1`)
    pub fn move_to_wake(&self) -> bool {
        self.raw[55] == 0
    }
    pub fn set_move_to_wake(&mut self, move_wake: bool) {
        self.raw[55] = if move_wake { 0 } else { 1 };
    }
}

pub fn ajazz_checksum(report: &[u8; AJAZZ_REPORT_SIZE]) -> u8 {
    let sum: u32 = report[4..].iter().map(|&b| b as u32).sum();
    (sum & 0xFF) as u8
}

pub fn build_simple_cmd(cmd: u8, head: u8, len: u8) -> [u8; AJAZZ_REPORT_SIZE] {
    let mut p = [0u8; AJAZZ_REPORT_SIZE];
    p[0] = 0x55;
    p[1] = cmd;
    p[2] = head;
    p[4] = len;
    p[3] = ajazz_checksum(&p);
    p
}

pub fn build_read_version() -> [u8; AJAZZ_REPORT_SIZE] {
    let mut p = [0u8; AJAZZ_REPORT_SIZE];
    p[0] = 0x55;
    p[1] = 0x03;
    p
}

pub fn build_read_online() -> [u8; AJAZZ_REPORT_SIZE] {
    let mut p = [0u8; AJAZZ_REPORT_SIZE];
    p[0] = 0x55;
    p[1] = 0xED;
    p[3] = 0x01;
    p[4] = 0x2E;
    p
}

pub fn build_read_battery() -> [u8; AJAZZ_REPORT_SIZE] {
    build_simple_cmd(0x30, 0xA5, 0x2E)
}

pub fn build_read_config() -> [u8; AJAZZ_REPORT_SIZE] {
    build_simple_cmd(0x0E, 0xA5, 0x30)
}

pub fn build_write_config(cfg: &MouseConfig) -> [u8; AJAZZ_REPORT_SIZE] {
    let mut p = [0u8; AJAZZ_REPORT_SIZE];
    let n = cfg.raw.len().min(AJAZZ_REPORT_SIZE);
    p[..n].copy_from_slice(&cfg.raw[..n]);
    p[0] = 0x55;
    p[1] = 0x0F;
    p[2] = 0xAE;
    p[4] = 0x30;
    p[5] = 0x00;
    p[6] = 0x00;
    p[7] = 0x00;
    p[3] = ajazz_checksum(&p);
    p
}

pub fn build_read_buttons() -> [u8; AJAZZ_REPORT_SIZE] {
    build_simple_cmd(0x08, 0xA5, 0x20)
}

pub fn build_write_buttons(buttons: &[MouseButtonBinding; 8]) -> [u8; AJAZZ_REPORT_SIZE] {
    let mut p = [0u8; AJAZZ_REPORT_SIZE];
    p[0] = 0x55;
    p[1] = 0x09;
    p[2] = 0xA5;
    p[4] = 0x31; // 49
    for (i, b) in buttons.iter().enumerate() {
        p[8 + i * 4] = b.kind;
        p[8 + i * 4 + 1] = b.code1;
        p[8 + i * 4 + 2] = b.code2;
        p[8 + i * 4 + 3] = b.code3;
    }
    p[3] = ajazz_checksum(&p);
    p
}

pub fn parse_buttons_response(resp: &[u8]) -> [MouseButtonBinding; 8] {
    let mut out = default_mouse_buttons();
    if resp.len() >= 40 {
        for (i, slot) in out.iter_mut().enumerate() {
            let kind = resp[8 + i * 4];
            let code1 = resp[8 + i * 4 + 1];
            let code2 = resp[8 + i * 4 + 2];
            let code3 = resp[8 + i * 4 + 3];
            // Factory-uninitialized flash returns 0xFF 0xFF 0xFF 0xFF (or all 0x00); keep factory defaults.
            if kind == 0xFF || (kind == 0 && code1 == 0 && code2 == 0 && code3 == 0) {
                continue;
            }
            slot.kind = kind;
            slot.code1 = code1;
            slot.code2 = code2;
            slot.code3 = code3;
        }
    }
    out
}

pub fn parse_version_response(resp: &[u8]) -> String {
    if resp.len() < 26 {
        return "0.0.0".to_string();
    }
    let digit = |b: u8| {
        if b.is_ascii_digit() {
            b as char
        } else {
            '0'
        }
    };
    format!(
        "{}.{}.{}",
        digit(resp[23]),
        digit(resp[24]),
        digit(resp[25])
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajazz_config_and_checksum_roundtrip() {
        let mut cfg = MouseConfig::default();
        cfg.set_polling_rate(MousePollingRate::Hz500);
        cfg.set_dpi(0, 800);
        cfg.set_dpi(1, 1600);
        cfg.set_active_dpi_index(1);
        cfg.set_lod_mm(2);
        cfg.set_ripple_control(true);
        cfg.set_angle_snapping(false);
        cfg.set_motion_sync(true);
        cfg.set_debounce_ms(2);
        cfg.set_sleep_minutes(5);
        cfg.set_move_to_wake(false);

        let pkt = build_write_config(&cfg);
        assert_eq!(pkt[0], 0x55);
        assert_eq!(pkt[1], 0x0F);
        assert_eq!(pkt[2], 0xAE);
        assert_eq!(pkt[3], ajazz_checksum(&pkt));

        let parsed = MouseConfig::from_response(&pkt);
        assert_eq!(parsed.polling_rate(), MousePollingRate::Hz500);
        assert_eq!(parsed.dpi(0), 800);
        assert_eq!(parsed.dpi(1), 1600);
        assert_eq!(parsed.active_dpi_index(), 1);
        assert_eq!(parsed.lod_mm(), 2);
        assert!(parsed.ripple_control());
        assert!(!parsed.angle_snapping());
        assert!(parsed.motion_sync());
        assert_eq!(parsed.debounce_ms(), 2);
        assert_eq!(parsed.sleep_minutes(), 5);
        assert!(!parsed.move_to_wake());
    }

    #[test]
    fn uninitialized_flash_buttons_fallback_to_factory_defaults() {
        let mut raw = [0xFFu8; AJAZZ_REPORT_SIZE];
        raw[0] = 0xAA;
        raw[1] = 0x08;
        let parsed = parse_buttons_response(&raw);
        assert_eq!(parsed, default_mouse_buttons());
    }
}
