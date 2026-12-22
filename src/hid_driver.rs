use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use thiserror::Error;

use crate::protocol::{
    build_packet, Command, DeviceInfo, GeneralSettings, CHUNK_DATA_LEN, HEADER_LEN, PID_VIRGOPRO,
    REPORT_ID_CONTROL, REPORT_ID_TELEMETRY, REPORT_LEN, VID_VIRGOPRO,
};

#[derive(Debug, Error)]
pub enum HidDriverError {
    #[error("Erro na API HID: {0}")]
    HidApi(#[from] hidapi::HidError),
    #[error("Teclado Pichau Virgo Pro (VID 0x28E9 / PID 0x31CB) não encontrado")]
    DeviceNotFound,
    #[error("Timeout aguardando resposta HID para comando 0x{0:02X}")]
    Timeout(u8),
    #[error("Resposta HID inválida ou truncada")]
    InvalidResponse,
}

#[derive(Debug, Clone)]
pub struct HidInterfaceSummary {
    pub path: String,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub product_string: String,
}

pub struct VirgoProDevice {
    device: HidDevice,
    telemetry_device: Option<HidDevice>,
    pub interface_info: HidInterfaceSummary,
    pub device_info: DeviceInfo,
}

impl VirgoProDevice {
    /// Lists all HID interfaces exposed by the Pichau Virgo Pro.
    pub fn list_interfaces() -> Result<Vec<HidInterfaceSummary>, HidDriverError> {
        let api = HidApi::new()?;
        let mut out = Vec::new();
        for info in api.device_list() {
            if info.vendor_id() == VID_VIRGOPRO && info.product_id() == PID_VIRGOPRO {
                out.push(HidInterfaceSummary {
                    path: info.path().to_string_lossy().into_owned(),
                    interface_number: info.interface_number(),
                    usage_page: info.usage_page(),
                    usage: info.usage(),
                    product_string: info.product_string().unwrap_or("VIRGOPRO").to_string(),
                });
            }
        }
        Ok(out)
    }

    /// Connects to the vendor-defined HID control interface that answers `getDeviceMessage` (`0x12`).
    pub fn connect() -> Result<Self, HidDriverError> {
        let api = HidApi::new()?;
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VID_VIRGOPRO && d.product_id() == PID_VIRGOPRO)
            .collect();

        if candidates.is_empty() {
            return Err(HidDriverError::DeviceNotFound);
        }

        // Prioritize vendor-defined usage pages (>= 0xFF00), especially MI_01
        candidates.sort_by_key(|d| {
            let vendor_rank = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            let iface_rank = if d.interface_number() == 1 { 0 } else { 1 };
            (vendor_rank, iface_rank, d.usage_page(), d.usage())
        });

        let mut last_err = HidDriverError::DeviceNotFound;
        for cand in candidates {
            if cand.usage_page() < 0xFF00 {
                continue;
            }
            let summary = HidInterfaceSummary {
                path: cand.path().to_string_lossy().into_owned(),
                interface_number: cand.interface_number(),
                usage_page: cand.usage_page(),
                usage: cand.usage(),
                product_string: cand.product_string().unwrap_or("VIRGOPRO").to_string(),
            };

            let dev = match cand.open_device(&api) {
                Ok(d) => d,
                Err(e) => {
                    last_err = HidDriverError::HidApi(e);
                    continue;
                }
            };

            let mut wrapper = Self {
                device: dev,
                telemetry_device: None,
                interface_info: summary,
                device_info: DeviceInfo::default(),
            };

            // Probe with safe read-only getDeviceMessage (0x12)
            match wrapper.read_device_info() {
                Ok(info) if info.product_id != 0 || info.key_size > 0 => {
                    wrapper.device_info = info;
                    // Also open sibling vendor collection (e.g. UsagePage 0xFF88 / Col06) for Report ID 0x07 telemetry
                    for sib in api.device_list() {
                        if sib.vendor_id() == VID_VIRGOPRO
                            && sib.product_id() == PID_VIRGOPRO
                            && sib.usage_page() >= 0xFF00
                            && sib.usage_page() != wrapper.interface_info.usage_page
                        {
                            if let Ok(tdev) = sib.open_device(&api) {
                                wrapper.telemetry_device = Some(tdev);
                                break;
                            }
                        }
                    }
                    return Ok(wrapper);
                }
                Ok(_) => {
                    last_err = HidDriverError::InvalidResponse;
                }
                Err(e) => {
                    last_err = e;
                }
            }
        }

        Err(last_err)
    }

    /// Sends one 64-byte framed command and waits for the matching response packet.
    fn send_and_wait(
        &self,
        cmd: u8,
        addr: u16,
        data: &[u8],
        expected_len: usize,
        timeout: Duration,
    ) -> Result<[u8; REPORT_LEN], HidDriverError> {
        let req = build_packet(cmd, addr, data, expected_len);
        self.device.write(&req)?;

        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; REPORT_LEN];

        while Instant::now() < deadline {
            let remaining_ms = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(250) as i32;
            let n = self.device.read_timeout(&mut buf, remaining_ms.max(10))?;
            if n == 0 {
                continue;
            }

            // On Windows hidapi, buf[0] is the Report ID when the device uses numbered reports.
            let (report_id, payload) =
                if buf[0] == REPORT_ID_CONTROL || buf[0] == REPORT_ID_TELEMETRY {
                    (buf[0], &buf[1..n])
                } else {
                    (0u8, &buf[..n])
                };

            if (report_id == REPORT_ID_CONTROL
                || report_id == REPORT_ID_TELEMETRY
                || report_id == 0)
                && payload.len() >= HEADER_LEN
                && payload[0] == req[1]
                && payload[1] == req[2]
            {
                let mut out = [0u8; REPORT_LEN];
                out[0] = report_id;
                let copy_len = payload.len().min(REPORT_LEN - 1);
                out[1..1 + copy_len].copy_from_slice(&payload[..copy_len]);
                return Ok(out);
            }
        }

        Err(HidDriverError::Timeout(cmd))
    }

    /// Reads an arbitrary-length memory area in 56-byte chunks.
    pub fn read_area(&self, cmd: Command, total_len: usize) -> Result<Vec<u8>, HidDriverError> {
        let mut out = vec![0u8; total_len];
        let chunks = total_len.div_ceil(CHUNK_DATA_LEN);
        for i in 0..chunks {
            let offset = i * CHUNK_DATA_LEN;
            let chunk_len = (total_len - offset).min(CHUNK_DATA_LEN);
            let resp = self.send_and_wait(
                cmd as u8,
                offset as u16,
                &[],
                chunk_len,
                Duration::from_millis(1200),
            )?;
            let payload = &resp[1..];
            if payload.len() < HEADER_LEN + chunk_len {
                return Err(HidDriverError::InvalidResponse);
            }
            out[offset..offset + chunk_len]
                .copy_from_slice(&payload[HEADER_LEN..HEADER_LEN + chunk_len]);
        }
        Ok(out)
    }

    /// Writes an arbitrary-length memory area in 56-byte chunks.
    pub fn write_area(&self, cmd: Command, data: &[u8]) -> Result<(), HidDriverError> {
        let total_len = data.len();
        let chunks = total_len.div_ceil(CHUNK_DATA_LEN).max(1);
        for i in 0..chunks {
            let offset = i * CHUNK_DATA_LEN;
            let chunk_len = total_len.saturating_sub(offset).min(CHUNK_DATA_LEN);
            let slice = &data[offset..offset + chunk_len];
            let _ = self.send_and_wait(
                cmd as u8,
                offset as u16,
                slice,
                chunk_len,
                Duration::from_millis(1200),
            )?;
        }
        Ok(())
    }

    pub fn read_device_info(&self) -> Result<DeviceInfo, HidDriverError> {
        let raw = self.read_area(Command::GetDeviceMessage, 64)?;
        Ok(DeviceInfo::from_bytes(&raw))
    }

    pub fn read_general_settings(&self) -> Result<GeneralSettings, HidDriverError> {
        let raw = self.read_area(Command::GetGeneralData, 64)?;
        Ok(GeneralSettings::from_bytes(&raw))
    }

    pub fn write_general_settings(&self, settings: &GeneralSettings) -> Result<(), HidDriverError> {
        let mut buf = vec![0u8; 64];
        let n = settings.raw.len().min(64);
        buf[..n].copy_from_slice(&settings.raw[..n]);
        self.write_area(Command::SetGeneralData, &buf)
    }

    pub fn read_key_travels(&self) -> Result<Vec<u8>, HidDriverError> {
        self.read_area(Command::ReadButtonTravel, self.device_info.key_travel_size)
    }

    pub fn write_key_travels(&self, travels: &[u8]) -> Result<(), HidDriverError> {
        self.write_area(Command::WriteButtonTravel, travels)
    }

    pub fn read_custom_rgb(&self) -> Result<Vec<u8>, HidDriverError> {
        self.read_area(Command::GetCustomRgb, self.device_info.key_rect_size)
    }

    pub fn write_custom_rgb(&self, rgb: &[u8]) -> Result<(), HidDriverError> {
        self.write_area(Command::SetCustomRgb, rgb)
    }

    pub fn read_default_keymap(&self) -> Result<Vec<u8>, HidDriverError> {
        self.read_area(Command::GetDefaultKeymap, self.device_info.key_rect_size)
    }

    pub fn read_keymap(&self) -> Result<Vec<u8>, HidDriverError> {
        self.read_area(Command::GetKeymap, self.device_info.key_rect_size)
    }

    pub fn write_keymap(&self, keymap: &[u8]) -> Result<(), HidDriverError> {
        self.write_area(Command::SetKeymap, keymap)
    }

    pub fn read_advanced_keys(&self) -> Result<Vec<u8>, HidDriverError> {
        self.read_area(
            Command::ReadAdvancedKeys,
            self.device_info.advanced_key_storage_size,
        )
    }

    pub fn write_advanced_keys(&self, data: &[u8]) -> Result<(), HidDriverError> {
        self.write_area(Command::WriteAdvancedKeys, data)
    }

    pub fn set_live_test(&self, enabled: bool) -> Result<(), HidDriverError> {
        let flag = if enabled { 0x01u8 } else { 0x00u8 };
        let _ = self.send_and_wait(
            Command::MagneticSimTest as u8,
            0,
            &[flag],
            1,
            Duration::from_millis(800),
        )?;
        Ok(())
    }

    pub fn set_calibration_mode(&self, enabled: bool) -> Result<(), HidDriverError> {
        let flag = if enabled { 0x01u8 } else { 0x00u8 };
        let _ = self.send_and_wait(
            Command::MagneticCalibration as u8,
            0,
            &[flag],
            1,
            Duration::from_millis(800),
        )?;
        Ok(())
    }

    /// Non-blocking poll for incoming telemetry packets on Report ID `0x07` across both vendor collections.
    pub fn poll_telemetry(&self, timeout_ms: i32) -> Result<Option<Vec<u8>>, HidDriverError> {
        let mut buf = [0u8; REPORT_LEN];
        if let Some(ref tdev) = self.telemetry_device {
            if let Ok(n) = tdev.read_timeout(&mut buf, timeout_ms) {
                if n > 1 && buf[0] == REPORT_ID_TELEMETRY {
                    return Ok(Some(buf[1..n].to_vec()));
                } else if n >= 2 && buf[0] != REPORT_ID_CONTROL {
                    return Ok(Some(buf[..n].to_vec()));
                }
            }
        }
        let n = self.device.read_timeout(&mut buf, timeout_ms)?;
        if n > 1 && buf[0] == REPORT_ID_TELEMETRY {
            return Ok(Some(buf[1..n].to_vec()));
        }
        Ok(None)
    }
}
