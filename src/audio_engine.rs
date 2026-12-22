use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AudioEndpointSnapshot {
    pub id: String,
    pub name: String,
    pub is_capture: bool,
    pub is_default: bool,
    pub is_l80: bool,
    pub volume_percent: f32,
    pub muted: bool,
    pub channel_count: u32,
    pub left_percent: f32,
    pub right_percent: f32,
    pub peak_level: f32,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub hardware_controls: Vec<String>,
    pub hardware_agc: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct AppAudioSession {
    pub endpoint_id: String,
    pub endpoint_name: String,
    pub pid: u32,
    pub name: String,
    pub volume_percent: f32,
    pub muted: bool,
    pub peak_level: f32,
}

#[derive(Debug, Clone, Default)]
pub struct AudioSystemSnapshot {
    pub render_endpoints: Vec<AudioEndpointSnapshot>,
    pub capture_endpoints: Vec<AudioEndpointSnapshot>,
    pub active_sessions: Vec<AppAudioSession>,
}

/// Optional per-profile audio automation snapshot (applied automatically on profile switch!).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AudioProfileSettings {
    pub apply_on_switch: bool,
    pub target_render_name: String,
    pub output_volume_percent: f32,
    pub output_muted: bool,
    /// -1.0 = full left, 0.0 = balanced, +1.0 = full right
    pub balance: f32,
    pub target_capture_name: String,
    pub mic_volume_percent: f32,
    pub mic_muted: bool,
}

impl Default for AudioProfileSettings {
    fn default() -> Self {
        Self {
            apply_on_switch: false,
            target_render_name: "L80".to_string(),
            output_volume_percent: 70.0,
            output_muted: false,
            balance: 0.0,
            target_capture_name: "L80".to_string(),
            mic_volume_percent: 85.0,
            mic_muted: false,
        }
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    use windows::core::{Interface, PCWSTR, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioAutoGainControl, IAudioBass, IAudioClient,
        IAudioLoudness, IAudioMidrange, IAudioSessionControl2, IAudioSessionManager2, IAudioTreble,
        IDeviceTopology, IMMDevice, IMMDeviceEnumerator, IPart, ISimpleAudioVolume,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    pub struct WindowsAudioEngine {
        enumerator: IMMDeviceEnumerator,
    }

    impl WindowsAudioEngine {
        pub fn new() -> Result<Self, String> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                        .map_err(|e| format!("Falha COM MMDeviceEnumerator: {}", e))?;
                Ok(Self { enumerator })
            }
        }

        pub fn snapshot(&self, include_topology: bool) -> AudioSystemSnapshot {
            let render_endpoints = self.list_endpoints(false, include_topology);
            let capture_endpoints = self.list_endpoints(true, include_topology);
            let active_sessions = self.list_sessions_for_l80_or_default(&render_endpoints);
            AudioSystemSnapshot {
                render_endpoints,
                capture_endpoints,
                active_sessions,
            }
        }

        fn list_endpoints(
            &self,
            is_capture: bool,
            include_topology: bool,
        ) -> Vec<AudioEndpointSnapshot> {
            let mut out = Vec::new();
            unsafe {
                let flow = if is_capture { eCapture } else { eRender };
                let default_id = self
                    .enumerator
                    .GetDefaultAudioEndpoint(flow, eConsole)
                    .ok()
                    .and_then(|d| device_id_string(&d));

                let Ok(col) = self
                    .enumerator
                    .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
                else {
                    return out;
                };
                let count = col.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(dev) = col.Item(i) else { continue };
                    let Some(id) = device_id_string(&dev) else {
                        continue;
                    };
                    let name = device_friendly_name(&dev).unwrap_or_else(|| id.clone());
                    let is_default = default_id.as_deref() == Some(id.as_str());
                    let is_l80 = name.to_ascii_lowercase().contains("l80");

                    let (volume_percent, muted, channel_count, left_percent, right_percent) =
                        read_endpoint_volume(&dev);
                    let peak_level = read_endpoint_peak(&dev);
                    let (sample_rate_hz, bits_per_sample) = read_endpoint_format(&dev);
                    let (hardware_controls, hardware_agc) = if include_topology {
                        probe_device_topology(&dev)
                    } else {
                        (Vec::new(), read_endpoint_agc(&dev))
                    };

                    out.push(AudioEndpointSnapshot {
                        id,
                        name,
                        is_capture,
                        is_default,
                        is_l80,
                        volume_percent,
                        muted,
                        channel_count,
                        left_percent,
                        right_percent,
                        peak_level,
                        sample_rate_hz,
                        bits_per_sample,
                        hardware_controls,
                        hardware_agc,
                    });
                }
            }
            // Prioritize L80 first, then default device
            out.sort_by_key(|e| (!e.is_l80, !e.is_default, e.name.clone()));
            out
        }

        fn list_sessions_for_l80_or_default(
            &self,
            renders: &[AudioEndpointSnapshot],
        ) -> Vec<AppAudioSession> {
            let mut out: Vec<AppAudioSession> = Vec::new();
            for ep in renders {
                unsafe {
                    let wide: Vec<u16> = ep.id.encode_utf16().chain(std::iter::once(0)).collect();
                    let Ok(dev) = self.enumerator.GetDevice(PCWSTR(wide.as_ptr())) else {
                        continue;
                    };
                    let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                        continue;
                    };
                    let Ok(senum) = mgr.GetSessionEnumerator() else {
                        continue;
                    };
                    let count = senum.GetCount().unwrap_or(0);
                    for i in 0..count {
                        let Ok(ctrl) = senum.GetSession(i) else {
                            continue;
                        };
                        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                            continue;
                        };
                        let pid = ctrl2.GetProcessId().unwrap_or(0);
                        if pid == 0 {
                            continue;
                        }
                        let name =
                            process_name_for_pid(pid).unwrap_or_else(|| format!("PID {}", pid));
                        let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                            continue;
                        };
                        let volume_percent = vol.GetMasterVolume().unwrap_or(1.0) * 100.0;
                        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let peak_level = ctrl
                            .cast::<IAudioMeterInformation>()
                            .ok()
                            .and_then(|m| m.GetPeakValue().ok())
                            .unwrap_or(0.0);

                        if let Some(existing) = out
                            .iter_mut()
                            .find(|s| s.pid == pid && s.endpoint_id == ep.id)
                        {
                            if peak_level > existing.peak_level {
                                existing.peak_level = peak_level;
                            }
                        } else {
                            out.push(AppAudioSession {
                                endpoint_id: ep.id.clone(),
                                endpoint_name: ep.name.clone(),
                                pid,
                                name,
                                volume_percent,
                                muted,
                                peak_level,
                            });
                        }
                    }
                }
            }
            out.sort_by_key(|session| session.name.to_lowercase());
            out
        }

        pub fn set_endpoint_volume(&self, endpoint_id: &str, percent: f32) -> Result<(), String> {
            unsafe {
                let dev = self.get_device_by_id(endpoint_id)?;
                let vol = dev
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|e| e.to_string())?;
                vol.SetMasterVolumeLevelScalar((percent / 100.0).clamp(0.0, 1.0), std::ptr::null())
                    .map_err(|e| e.to_string())
            }
        }

        pub fn set_endpoint_mute(&self, endpoint_id: &str, muted: bool) -> Result<(), String> {
            unsafe {
                let dev = self.get_device_by_id(endpoint_id)?;
                let vol = dev
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|e| e.to_string())?;
                vol.SetMute(muted, std::ptr::null())
                    .map_err(|e| e.to_string())
            }
        }

        pub fn set_endpoint_balance(&self, endpoint_id: &str, balance: f32) -> Result<(), String> {
            unsafe {
                let dev = self.get_device_by_id(endpoint_id)?;
                let vol = dev
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|e| e.to_string())?;
                let ch = vol.GetChannelCount().unwrap_or(0);
                if ch < 2 {
                    return Ok(());
                }
                let master = vol.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                let b = balance.clamp(-1.0, 1.0);
                let left = if b > 0.0 { master * (1.0 - b) } else { master };
                let right = if b < 0.0 { master * (1.0 + b) } else { master };
                vol.SetChannelVolumeLevelScalar(0, left.clamp(0.0, 1.0), std::ptr::null())
                    .map_err(|e| e.to_string())?;
                vol.SetChannelVolumeLevelScalar(1, right.clamp(0.0, 1.0), std::ptr::null())
                    .map_err(|e| e.to_string())?;
                Ok(())
            }
        }

        pub fn set_session_volume(
            &self,
            endpoint_id: &str,
            pid: u32,
            percent: f32,
            muted: bool,
        ) -> Result<(), String> {
            unsafe {
                let dev = self.get_device_by_id(endpoint_id)?;
                let mgr = dev
                    .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                    .map_err(|e| e.to_string())?;
                let senum = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
                let count = senum.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctrl) = senum.GetSession(i) else {
                        continue;
                    };
                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    if ctrl2.GetProcessId().unwrap_or(0) == pid {
                        if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                            let _ = vol.SetMasterVolume(
                                (percent / 100.0).clamp(0.0, 1.0),
                                std::ptr::null(),
                            );
                            let _ = vol.SetMute(muted, std::ptr::null());
                        }
                    }
                }
            }
            Ok(())
        }

        pub fn set_endpoint_agc(&self, endpoint_id: &str, enabled: bool) -> Result<(), String> {
            unsafe {
                let dev = self.get_device_by_id(endpoint_id)?;
                let Some(agc) = find_agc_interface(&dev) else {
                    return Err("Dispositivo não expõe Hardware AGC".to_string());
                };
                agc.SetEnabled(enabled, None)
                    .map_err(|e| format!("Falha ao alterar Hardware AGC: {}", e))
            }
        }

        pub fn apply_profile(&self, settings: &AudioProfileSettings) -> Result<(), String> {
            if !settings.apply_on_switch {
                return Ok(());
            }
            let snap = self.snapshot(false);
            let render_needle = settings.target_render_name.to_ascii_lowercase();
            if let Some(r) = snap
                .render_endpoints
                .iter()
                .find(|e| e.name.to_ascii_lowercase().contains(&render_needle))
            {
                let _ = self.set_endpoint_volume(&r.id, settings.output_volume_percent);
                let _ = self.set_endpoint_mute(&r.id, settings.output_muted);
                if settings.balance.abs() > 0.01 {
                    let _ = self.set_endpoint_balance(&r.id, settings.balance);
                }
            }
            let cap_needle = settings.target_capture_name.to_ascii_lowercase();
            if let Some(c) = snap
                .capture_endpoints
                .iter()
                .find(|e| e.name.to_ascii_lowercase().contains(&cap_needle))
            {
                let _ = self.set_endpoint_volume(&c.id, settings.mic_volume_percent);
                let _ = self.set_endpoint_mute(&c.id, settings.mic_muted);
            }
            Ok(())
        }

        unsafe fn get_device_by_id(&self, id: &str) -> Result<IMMDevice, String> {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            self.enumerator
                .GetDevice(PCWSTR(wide.as_ptr()))
                .map_err(|e| format!("Dispositivo de áudio não encontrado: {}", e))
        }
    }

    unsafe fn pwstr_to_string(p: PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }

    unsafe fn device_id_string(dev: &IMMDevice) -> Option<String> {
        let p = dev.GetId().ok()?;
        pwstr_to_string(p)
    }

    unsafe fn device_friendly_name(dev: &IMMDevice) -> Option<String> {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let val = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let p = PropVariantToStringAlloc(&val).ok()?;
        pwstr_to_string(p)
    }

    unsafe fn read_endpoint_volume(dev: &IMMDevice) -> (f32, bool, u32, f32, f32) {
        let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
            return (0.0, false, 2, 0.0, 0.0);
        };
        let master = vol.GetMasterVolumeLevelScalar().unwrap_or(0.0) * 100.0;
        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        let ch = vol.GetChannelCount().unwrap_or(2);
        let left = if ch >= 1 {
            vol.GetChannelVolumeLevelScalar(0).unwrap_or(master / 100.0) * 100.0
        } else {
            master
        };
        let right = if ch >= 2 {
            vol.GetChannelVolumeLevelScalar(1).unwrap_or(master / 100.0) * 100.0
        } else {
            master
        };
        (master, muted, ch, left, right)
    }

    unsafe fn read_endpoint_peak(dev: &IMMDevice) -> f32 {
        dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
            .ok()
            .and_then(|m| m.GetPeakValue().ok())
            .unwrap_or(0.0)
    }

    unsafe fn read_endpoint_format(dev: &IMMDevice) -> (u32, u16) {
        let Ok(client) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) else {
            return (0, 0);
        };
        let Ok(fmt_ptr) = client.GetMixFormat() else {
            return (0, 0);
        };
        if fmt_ptr.is_null() {
            return (0, 0);
        }
        let rate = (*fmt_ptr).nSamplesPerSec;
        let bits = (*fmt_ptr).wBitsPerSample;
        CoTaskMemFree(Some(fmt_ptr as *const _));
        (rate, bits)
    }

    unsafe fn activate_part_interface<T: Interface>(part: &IPart) -> Option<T> {
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        if part.Activate(CLSCTX_ALL.0, &T::IID, Some(&mut ptr)).is_ok() && !ptr.is_null() {
            Some(T::from_raw(ptr))
        } else {
            None
        }
    }

    unsafe fn collect_topologies(dev: &IMMDevice) -> Vec<IDeviceTopology> {
        let Ok(ep_topo) = dev.Activate::<IDeviceTopology>(CLSCTX_ALL, None) else {
            return Vec::new();
        };
        let mut topologies = vec![ep_topo.clone()];
        if let Ok(conn) = ep_topo.GetConnector(0) {
            if let Ok(peer) = conn.GetConnectedTo() {
                if let Ok(part) = peer.cast::<IPart>() {
                    if let Ok(adapter_topo) = part.GetTopologyObject() {
                        topologies.push(adapter_topo);
                    }
                }
            }
        }
        topologies
    }

    unsafe fn find_agc_interface(dev: &IMMDevice) -> Option<IAudioAutoGainControl> {
        for topo in collect_topologies(dev) {
            let Ok(subunits) = topo.GetSubunitCount() else {
                continue;
            };
            for i in 0..subunits {
                let Ok(sub) = topo.GetSubunit(i) else {
                    continue;
                };
                let Ok(part) = sub.cast::<IPart>() else {
                    continue;
                };
                if let Some(agc) = activate_part_interface::<IAudioAutoGainControl>(&part) {
                    return Some(agc);
                }
            }
        }
        None
    }

    unsafe fn read_endpoint_agc(dev: &IMMDevice) -> Option<bool> {
        let agc = find_agc_interface(dev)?;
        agc.GetEnabled().ok().map(|b| b.as_bool())
    }

    /// Probes the USB Audio Class `IDeviceTopology` graph (both endpoint and connected adapter)
    /// to see if the headset hardware exposes Bass, Midrange, Treble, Loudness, or AGC units.
    unsafe fn probe_device_topology(dev: &IMMDevice) -> (Vec<String>, Option<bool>) {
        let mut found = Vec::new();
        let mut agc_state = None;

        for topo in collect_topologies(dev) {
            let Ok(subunits) = topo.GetSubunitCount() else {
                continue;
            };
            for i in 0..subunits {
                let Ok(sub) = topo.GetSubunit(i) else {
                    continue;
                };
                let Ok(part) = sub.cast::<IPart>() else {
                    continue;
                };
                if let Some(agc) = activate_part_interface::<IAudioAutoGainControl>(&part) {
                    found.push("Hardware AGC".to_string());
                    if agc_state.is_none() {
                        agc_state = agc.GetEnabled().ok().map(|b| b.as_bool());
                    }
                }
                if activate_part_interface::<IAudioLoudness>(&part).is_some() {
                    found.push("Hardware Loudness".to_string());
                }
                if activate_part_interface::<IAudioBass>(&part).is_some() {
                    found.push("Hardware Bass".to_string());
                }
                if activate_part_interface::<IAudioMidrange>(&part).is_some() {
                    found.push("Hardware Midrange".to_string());
                }
                if activate_part_interface::<IAudioTreble>(&part).is_some() {
                    found.push("Hardware Treble".to_string());
                }
            }
        }
        found.sort();
        found.dedup();
        (found, agc_state)
    }

    unsafe fn process_name_for_pid(pid: u32) -> Option<String> {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(h, Default::default(), PWSTR(buf.as_mut_ptr()), &mut len)
                .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        let full = OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .into_owned();
        full.rsplit(['\\', '/']).next().map(|s| s.to_string())
    }
}

#[cfg(windows)]
pub use win_impl::WindowsAudioEngine;
