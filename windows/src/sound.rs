//! The sound devices Windows knows, and switching between them.
#[cfg(feature = "demo")]
pub use demo::{Sound, switch};
#[cfg(not(feature = "demo"))]
pub use real::{Sound, switch};

#[cfg(not(feature = "demo"))]
mod real {
    use crate::{Device, Side};
    use windows::Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ},
    };
    use windows::core::{BSTR, GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, Result};

    /// Undocumented: Windows has no public way to change the default device, so other switchers
    /// (EarTrumpet, SoundSwitch) rely on this too. Only the last method here is called; the ten
    /// before it hold its place in the table, so their arguments do not matter.
    #[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    unsafe trait IPolicyConfig: IUnknown {
        fn get_mix_format(&self) -> HRESULT;
        fn get_device_format(&self) -> HRESULT;
        fn reset_device_format(&self) -> HRESULT;
        fn set_device_format(&self) -> HRESULT;
        fn get_processing_period(&self) -> HRESULT;
        fn set_processing_period(&self) -> HRESULT;
        fn get_share_mode(&self) -> HRESULT;
        fn set_share_mode(&self) -> HRESULT;
        fn get_property_value(&self) -> HRESULT;
        fn set_property_value(&self) -> HRESULT;
        fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    }
    const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    /// Makes it the default for everything, calls included.
    pub fn switch(id: &str) -> Result<()> {
        let id = HSTRING::from(id);
        unsafe {
            let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
            for role in [eConsole, eMultimedia, eCommunications] {
                policy.set_default_endpoint(PCWSTR(id.as_ptr()), role).ok()?;
            }
        }
        Ok(())
    }

    pub struct Sound {
        enumerator: IMMDeviceEnumerator,
        /// As Windows lists them, to notice when one comes or goes.
        ids: Vec<String>,
        devices: Vec<(Device, Option<IAudioEndpointVolume>)>,
    }

    impl Sound {
        pub fn new() -> Result<Sound> {
            let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
            Ok(Sound { enumerator, ids: Vec::new(), devices: Vec::new() })
        }

        /// Every device in use or ready, by name. Names are only read again when the set changes.
        pub fn devices(&mut self) -> Vec<Device> {
            let (mut found, mut defaults) = (Vec::new(), Vec::new());
            for (side, flow) in [(Side::Output, eRender), (Side::Input, eCapture)] {
                unsafe {
                    defaults.extend(self.enumerator.GetDefaultAudioEndpoint(flow, eMultimedia).and_then(|d| id(&d)));
                    let Ok(all) = self.enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
                        continue;
                    };
                    for n in 0..all.GetCount().unwrap_or(0) {
                        // one can go away between the count and here
                        if let Ok(device) = all.Item(n)
                            && let Ok(id) = id(&device)
                        {
                            found.push((side, id, device));
                        }
                    }
                }
            }
            if !found.iter().map(|(_, id, _)| id).eq(&self.ids) {
                self.ids = found.iter().map(|(_, id, _)| id.clone()).collect();
                self.devices = found.into_iter().map(|(side, id, device)| describe(side, id, &device)).collect();
                self.devices.sort_by_cached_key(|(d, _)| (d.side, d.name.to_lowercase(), d.id.clone()));
            }
            for (device, volume) in &mut self.devices {
                device.current = defaults.contains(&device.id);
                if let Some(volume) = volume {
                    unsafe {
                        device.volume = volume.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.0).round() as u8);
                        device.muted = volume.GetMute().is_ok_and(|muted| muted.as_bool());
                    }
                }
            }
            self.devices.iter().map(|(device, _)| device.clone()).collect()
        }
    }

    fn id(device: &IMMDevice) -> Result<String> {
        unsafe {
            let text = device.GetId()?;
            let id = text.to_string();
            CoTaskMemFree(Some(text.0 as _));
            Ok(id?)
        }
    }

    fn describe(side: Side, id: String, device: &IMMDevice) -> (Device, Option<IAudioEndpointVolume>) {
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ);
            let read = |key| store.as_ref().ok().and_then(|s| s.GetValue(key).ok());
            let name = read(&PKEY_Device_FriendlyName).and_then(|v| BSTR::try_from(&v).ok()).map(|n| n.to_string());
            let form = read(&PKEY_AudioEndpoint_FormFactor).and_then(|v| u32::try_from(&v).ok()).map(|f| EndpointFormFactor(f as i32));
            let volume = if side == Side::Output { device.Activate(CLSCTX_ALL, None).ok() } else { None };
            let device = Device {
                id,
                side,
                name: name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Unknown device".into()),
                headphones: form == Some(Headphones) || form == Some(Headset),
                current: false,
                volume: None,
                muted: false,
            };
            (device, volume)
        }
    }
}

/// Made-up devices. Switching only moves "in use".
#[cfg(feature = "demo")]
mod demo {
    use crate::{Device, Side};
    use std::cell::Cell;
    use windows::core::Result;

    thread_local!(static CURRENT: Cell<[usize; 2]> = const { Cell::new([0, 3]) });

    pub struct Sound;

    impl Sound {
        pub fn new() -> Result<Sound> {
            Ok(Sound)
        }

        pub fn devices(&mut self) -> Vec<Device> {
            let made_up = [
                ("Speakers (Realtek Audio)", Side::Output, false, Some(64), false),
                ("Studio Headphones", Side::Output, true, Some(35), false),
                ("Television", Side::Output, false, Some(20), true),
                ("Microphone Array", Side::Input, false, None, false),
                ("Studio Headphones", Side::Input, true, None, false),
            ];
            let device = |(n, (name, side, headphones, volume, muted)): (usize, (&str, _, _, _, _))| Device {
                id: n.to_string(),
                side,
                name: name.into(),
                headphones,
                current: CURRENT.get().contains(&n),
                volume,
                muted,
            };
            made_up.into_iter().enumerate().map(device).collect()
        }
    }

    pub fn switch(id: &str) -> Result<()> {
        let n = id.parse().unwrap_or(0);
        let [output, input] = CURRENT.get();
        CURRENT.set(if n < 3 { [n, input] } else { [output, n] });
        Ok(())
    }
}
