use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use thiserror::Error;

use crate::mouse_protocol::{
    build_read_battery, build_read_buttons, build_read_config, build_read_online,
    build_read_version, build_write_buttons, build_write_config, parse_buttons_response,
    parse_version_response, MouseBattery, MouseButtonBinding, MouseConfig, AJAZZ_REPORT_SIZE,
    AJAZZ_USAGE, AJAZZ_USAGE_PAGE, PID_AJ139_V2_MC, VID_AJAZZ_24G, VID_AJAZZ_WIRED,
};

#[derive(Debug, Error)]
pub enum MouseDriverError {
    #[error("Erro HID Mouse: {0}")]
    HidApi(#[from] hidapi::HidError),
    #[error("Mouse AJAZZ AJ139 V2 MC (0xA8A5/0xA8A4 : 0x2255) não encontrado")]
    DeviceNotFound,
    #[error("Timeout aguardando resposta do mouse para comando 0x{0:02X}")]
    Timeout(u8),
    #[error("Escrita rejeitada pelo firmware do mouse")]
    WriteRejected,
}

#[derive(Debug, Clone)]
pub struct MouseDeviceInfo {
    pub connection_mode: String,
    pub firmware_version: String,
    pub product_string: String,
    pub online: bool,
}

pub struct AjazzMouseDevice {
    device: HidDevice,
    pub info: MouseDeviceInfo,
}

impl AjazzMouseDevice {
    pub fn connect() -> Result<Self, MouseDriverError> {
        let api = HidApi::new()?;
        let cand = api
            .device_list()
            .find(|d| {
                (d.vendor_id() == VID_AJAZZ_24G || d.vendor_id() == VID_AJAZZ_WIRED)
                    && d.product_id() == PID_AJ139_V2_MC
                    && d.usage_page() == AJAZZ_USAGE_PAGE
                    && d.usage() == AJAZZ_USAGE
            })
            .or_else(|| {
                api.device_list().find(|d| {
                    (d.vendor_id() == VID_AJAZZ_24G || d.vendor_id() == VID_AJAZZ_WIRED)
                        && d.product_id() == PID_AJ139_V2_MC
                        && d.usage_page() == AJAZZ_USAGE_PAGE
                })
            })
            .ok_or(MouseDriverError::DeviceNotFound)?;

        let connection_mode = if cand.vendor_id() == VID_AJAZZ_WIRED {
            "USB Cabo".to_string()
        } else {
            "2.4 GHz Sem Fio".to_string()
        };
        let product_string = cand
            .product_string()
            .unwrap_or("AJAZZ AJ139 V2 MC")
            .to_string();

        let device = cand.open_device(&api)?;
        let mut wrapper = Self {
            device,
            info: MouseDeviceInfo {
                connection_mode,
                firmware_version: "0.0.0".to_string(),
                product_string,
                online: true,
            },
        };

        if let Ok(ver) = wrapper.read_version() {
            wrapper.info.firmware_version = ver;
        }
        if let Ok(on) = wrapper.read_online() {
            wrapper.info.online = on;
        }

        Ok(wrapper)
    }

    /// Transfers a 64-byte command (prepending Report ID 0x00 for Windows hidapi)
    /// and waits for the matching `[0xAA, cmd, ...]` response, skipping unsolicited `0xAA 0xFA` frames.
    fn transfer(
        &self,
        req: &[u8; AJAZZ_REPORT_SIZE],
        timeout: Duration,
    ) -> Result<[u8; AJAZZ_REPORT_SIZE], MouseDriverError> {
        // Drain any stale queued reports before sending
        let mut drain = [0u8; AJAZZ_REPORT_SIZE + 1];
        for _ in 0..8 {
            match self.device.read_timeout(&mut drain, 2) {
                Ok(n) if n > 0 => continue,
                _ => break,
            }
        }

        let mut out_buf = [0u8; AJAZZ_REPORT_SIZE + 1];
        out_buf[0] = 0x00; // Report ID 0
        out_buf[1..].copy_from_slice(req);
        self.device.write(&out_buf)?;

        let expected_cmd = req[1];
        let deadline = Instant::now() + timeout;
        let mut in_buf = [0u8; AJAZZ_REPORT_SIZE + 1];

        while Instant::now() < deadline {
            let rem = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(150) as i32;
            let n = self.device.read_timeout(&mut in_buf, rem.max(10))?;
            if n == 0 {
                continue;
            }
            // On Windows, hidapi may return 64 bytes starting at 0xAA, or 65 bytes starting at 0x00 0xAA
            let slice = if n >= 2 && in_buf[0] == 0xAA {
                &in_buf[..n]
            } else if n >= 3 && in_buf[0] == 0x00 && in_buf[1] == 0xAA {
                &in_buf[1..n]
            } else {
                continue;
            };

            if slice.len() >= 2 && slice[0] == 0xAA && slice[1] == expected_cmd {
                let mut resp = [0u8; AJAZZ_REPORT_SIZE];
                let copy_len = slice.len().min(AJAZZ_REPORT_SIZE);
                resp[..copy_len].copy_from_slice(&slice[..copy_len]);
                return Ok(resp);
            }
        }

        Err(MouseDriverError::Timeout(expected_cmd))
    }

    pub fn read_version(&self) -> Result<String, MouseDriverError> {
        let resp = self.transfer(&build_read_version(), Duration::from_millis(700))?;
        Ok(parse_version_response(&resp))
    }

    pub fn read_online(&self) -> Result<bool, MouseDriverError> {
        let resp = self.transfer(&build_read_online(), Duration::from_millis(700))?;
        Ok(resp[8] == 2)
    }

    pub fn read_battery(&self) -> Result<MouseBattery, MouseDriverError> {
        let resp = self.transfer(&build_read_battery(), Duration::from_millis(800))?;
        Ok(MouseBattery {
            percent: resp[8].min(100),
            charging: resp[9] != 0,
        })
    }

    pub fn read_config(&self) -> Result<MouseConfig, MouseDriverError> {
        let resp = self.transfer(&build_read_config(), Duration::from_millis(900))?;
        Ok(MouseConfig::from_response(&resp))
    }

    pub fn write_config(&self, cfg: &MouseConfig) -> Result<MouseConfig, MouseDriverError> {
        let ack = self.transfer(&build_write_config(cfg), Duration::from_millis(900))?;
        if ack[2] != 0xAE {
            return Err(MouseDriverError::WriteRejected);
        }
        // Verify by reading back
        self.read_config()
    }

    pub fn read_buttons(&self) -> Result<[MouseButtonBinding; 8], MouseDriverError> {
        let resp = self.transfer(&build_read_buttons(), Duration::from_millis(900))?;
        Ok(parse_buttons_response(&resp))
    }

    pub fn write_buttons(
        &self,
        buttons: &[MouseButtonBinding; 8],
    ) -> Result<[MouseButtonBinding; 8], MouseDriverError> {
        let _ = self.transfer(&build_write_buttons(buttons), Duration::from_millis(900))?;
        self.read_buttons()
    }
}
