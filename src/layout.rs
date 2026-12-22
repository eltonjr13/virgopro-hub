/// Physical key definition for the Pichau Virgo Pro Magnetic (65% ANSI, 68 keys, `NR` in official driver).
#[derive(Debug, Clone, Copy)]
pub struct PhysicalKey {
    /// Firmware matrix index used across keymap (`index*3`), per-key RGB (`index*3`), and magnetic travel (`index*10`).
    pub index: u8,
    /// Display label on the keycap.
    pub label: &'static str,
    /// Standard USB HID Usage ID (Page 0x07) for SOCD/RS/remapping helpers.
    pub hid_usage: u8,
    /// Whether `hid_usage` is a modifier mask (code_type=2) rather than a normal key (code_type=1).
    pub is_modifier: bool,
    /// Visual row (0..5)
    pub row: u8,
    /// Width in standard key units (1.0 = normal 1u key)
    pub width_u: f32,
}

impl PhysicalKey {
    pub fn code_type(&self) -> u8 {
        if self.is_modifier {
            2
        } else {
            1
        }
    }
}

pub const VIRGOPRO_KEYS: &[PhysicalKey] = &[
    // Row 0 (16.0u total)
    PhysicalKey {
        index: 0,
        label: "Esc",
        hid_usage: 0x29,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 1,
        label: "1",
        hid_usage: 0x1E,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 2,
        label: "2",
        hid_usage: 0x1F,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 3,
        label: "3",
        hid_usage: 0x20,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 4,
        label: "4",
        hid_usage: 0x21,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 5,
        label: "5",
        hid_usage: 0x22,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 6,
        label: "6",
        hid_usage: 0x23,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 7,
        label: "7",
        hid_usage: 0x24,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 8,
        label: "8",
        hid_usage: 0x25,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 9,
        label: "9",
        hid_usage: 0x26,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 10,
        label: "0",
        hid_usage: 0x27,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 11,
        label: "-",
        hid_usage: 0x2D,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 12,
        label: "=",
        hid_usage: 0x2E,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 13,
        label: "Bksp",
        hid_usage: 0x2A,
        is_modifier: false,
        row: 0,
        width_u: 2.0,
    },
    PhysicalKey {
        index: 14,
        label: "Home",
        hid_usage: 0x4A,
        is_modifier: false,
        row: 0,
        width_u: 1.0,
    },
    // Row 1 (16.0u total)
    PhysicalKey {
        index: 15,
        label: "Tab",
        hid_usage: 0x2B,
        is_modifier: false,
        row: 1,
        width_u: 1.5,
    },
    PhysicalKey {
        index: 16,
        label: "Q",
        hid_usage: 0x14,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 17,
        label: "W",
        hid_usage: 0x1A,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 18,
        label: "E",
        hid_usage: 0x08,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 19,
        label: "R",
        hid_usage: 0x15,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 20,
        label: "T",
        hid_usage: 0x17,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 21,
        label: "Y",
        hid_usage: 0x1C,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 22,
        label: "U",
        hid_usage: 0x18,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 23,
        label: "I",
        hid_usage: 0x0C,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 24,
        label: "O",
        hid_usage: 0x12,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 25,
        label: "P",
        hid_usage: 0x13,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 26,
        label: "[",
        hid_usage: 0x2F,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 27,
        label: "]",
        hid_usage: 0x30,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 28,
        label: "\\",
        hid_usage: 0x31,
        is_modifier: false,
        row: 1,
        width_u: 1.5,
    },
    PhysicalKey {
        index: 29,
        label: "End",
        hid_usage: 0x4D,
        is_modifier: false,
        row: 1,
        width_u: 1.0,
    },
    // Row 2 (16.0u total)
    PhysicalKey {
        index: 30,
        label: "Caps",
        hid_usage: 0x39,
        is_modifier: false,
        row: 2,
        width_u: 1.75,
    },
    PhysicalKey {
        index: 31,
        label: "A",
        hid_usage: 0x04,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 32,
        label: "S",
        hid_usage: 0x16,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 33,
        label: "D",
        hid_usage: 0x07,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 34,
        label: "F",
        hid_usage: 0x09,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 35,
        label: "G",
        hid_usage: 0x0A,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 36,
        label: "H",
        hid_usage: 0x0B,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 37,
        label: "J",
        hid_usage: 0x0D,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 38,
        label: "K",
        hid_usage: 0x0E,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 39,
        label: "L",
        hid_usage: 0x0F,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 40,
        label: ";",
        hid_usage: 0x33,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 41,
        label: "'",
        hid_usage: 0x34,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 43,
        label: "Enter",
        hid_usage: 0x28,
        is_modifier: false,
        row: 2,
        width_u: 2.25,
    },
    PhysicalKey {
        index: 44,
        label: "PgUp",
        hid_usage: 0x4B,
        is_modifier: false,
        row: 2,
        width_u: 1.0,
    },
    // Row 3 (16.0u total)
    PhysicalKey {
        index: 45,
        label: "LShift",
        hid_usage: 0x02,
        is_modifier: true,
        row: 3,
        width_u: 2.25,
    },
    PhysicalKey {
        index: 47,
        label: "Z",
        hid_usage: 0x1D,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 48,
        label: "X",
        hid_usage: 0x1B,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 49,
        label: "C",
        hid_usage: 0x06,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 50,
        label: "V",
        hid_usage: 0x19,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 51,
        label: "B",
        hid_usage: 0x05,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 52,
        label: "N",
        hid_usage: 0x11,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 53,
        label: "M",
        hid_usage: 0x10,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 54,
        label: ",",
        hid_usage: 0x36,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 55,
        label: ".",
        hid_usage: 0x37,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 56,
        label: "/",
        hid_usage: 0x38,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 57,
        label: "RShift",
        hid_usage: 0x20,
        is_modifier: true,
        row: 3,
        width_u: 1.75,
    },
    PhysicalKey {
        index: 58,
        label: "↑",
        hid_usage: 0x52,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 59,
        label: "PgDn",
        hid_usage: 0x4E,
        is_modifier: false,
        row: 3,
        width_u: 1.0,
    },
    // Row 4 (16.0u total)
    PhysicalKey {
        index: 60,
        label: "LCtrl",
        hid_usage: 0x01,
        is_modifier: true,
        row: 4,
        width_u: 1.25,
    },
    PhysicalKey {
        index: 61,
        label: "Win",
        hid_usage: 0x08,
        is_modifier: true,
        row: 4,
        width_u: 1.25,
    },
    PhysicalKey {
        index: 62,
        label: "LAlt",
        hid_usage: 0x04,
        is_modifier: true,
        row: 4,
        width_u: 1.25,
    },
    PhysicalKey {
        index: 66,
        label: "Space",
        hid_usage: 0x2C,
        is_modifier: false,
        row: 4,
        width_u: 6.25,
    },
    PhysicalKey {
        index: 69,
        label: "RAlt",
        hid_usage: 0x40,
        is_modifier: true,
        row: 4,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 70,
        label: "Fn",
        hid_usage: 0x00,
        is_modifier: false,
        row: 4,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 71,
        label: "RCtrl",
        hid_usage: 0x10,
        is_modifier: true,
        row: 4,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 72,
        label: "←",
        hid_usage: 0x50,
        is_modifier: false,
        row: 4,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 73,
        label: "↓",
        hid_usage: 0x51,
        is_modifier: false,
        row: 4,
        width_u: 1.0,
    },
    PhysicalKey {
        index: 74,
        label: "→",
        hid_usage: 0x4F,
        is_modifier: false,
        row: 4,
        width_u: 1.0,
    },
];

pub fn find_key(index: u8) -> Option<&'static PhysicalKey> {
    VIRGOPRO_KEYS.iter().find(|k| k.index == index)
}

pub fn key_label(index: u8) -> String {
    find_key(index)
        .map(|k| k.label.to_string())
        .unwrap_or_else(|| format!("#{}", index))
}

pub fn action_label(code_type: u8, hid_code: u8) -> String {
    let want_mod = code_type == 2;
    if let Some(k) = VIRGOPRO_KEYS
        .iter()
        .find(|k| k.is_modifier == want_mod && k.hid_usage == hid_code)
    {
        return k.label.to_string();
    }
    if code_type == 3 {
        return format!("Mouse 0x{:02X}", hid_code);
    }
    format!("HID 0x{:02X}", hid_code)
}
