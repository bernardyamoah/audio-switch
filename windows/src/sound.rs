//! The sound devices and playing apps Windows knows, and switching between devices.
#[cfg(feature = "demo")]
pub use demo::{Sound, switch};
#[cfg(not(feature = "demo"))]
pub use real::{Sound, switch};

#[cfg(not(feature = "demo"))]
mod real {
    use crate::{App, Device, Side, file_name, pack, session_file, unpack};
    use std::ffi::c_void;
    use windows::Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::{E_ACCESSDENIED, E_NOTIMPL, ERROR_SUCCESS, S_OK, STILL_ACTIVE},
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        Storage::{FileSystem::*, Packaging::Appx::GetApplicationUserModelId},
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ},
            Threading::*,
            WinRT::RoGetActivationFactory,
        },
        UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY},
    };
    use windows::core::{BSTR, GUID, HRESULT, HSTRING, IInspectable, IUnknown, IUnknown_Vtbl, Interface, Owned, PCWSTR, PWSTR, Result, w};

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

    /// Undocumented too: the volume mixer in Windows Settings gives an app its own device this way,
    /// and EarTrumpet and SoundSwitch rely on it. Windows keeps the choice by program file, so it
    /// covers every process of the app, now and later. The three methods of IInspectable and nineteen
    /// more, before the two that are called, only hold their place in the table.
    #[windows_core::interface("ab3d4648-e242-459f-b02f-541c70306324")]
    unsafe trait IAudioPolicyConfig: IUnknown {
        fn get_iids(&self) -> HRESULT;
        fn get_runtime_class_name(&self) -> HRESULT;
        fn get_trust_level(&self) -> HRESULT;
        fn add_context_volume_change(&self) -> HRESULT;
        fn remove_context_volume_change(&self) -> HRESULT;
        fn add_ringer_vibrate_state_changed(&self) -> HRESULT;
        fn remove_ringer_vibrate_state_changed(&self) -> HRESULT;
        fn set_volume_group_gain(&self) -> HRESULT;
        fn get_volume_group_gain(&self) -> HRESULT;
        fn get_active_volume_group(&self) -> HRESULT;
        fn get_volume_groups(&self) -> HRESULT;
        fn get_current_volume_context(&self) -> HRESULT;
        fn set_volume_group_mute(&self) -> HRESULT;
        fn get_volume_group_mute(&self) -> HRESULT;
        fn set_ringer_vibrate_state(&self) -> HRESULT;
        fn get_ringer_vibrate_state(&self) -> HRESULT;
        fn set_preferred_chat_application(&self) -> HRESULT;
        fn reset_preferred_chat_application(&self) -> HRESULT;
        fn get_preferred_chat_application(&self) -> HRESULT;
        fn get_current_chat_applications(&self) -> HRESULT;
        fn add_chat_context_changed(&self) -> HRESULT;
        fn remove_chat_context_changed(&self) -> HRESULT;
        // the id is an HSTRING that stays the caller's; an empty one takes the choice away
        fn set_persisted_default_endpoint(&self, process: u32, flow: EDataFlow, role: ERole, id: *mut c_void) -> HRESULT;
        fn get_persisted_default_endpoint(&self, process: u32, flow: EDataFlow, role: ERole, id: *mut HSTRING) -> HRESULT;
    }

    /// The same methods, under the id Windows 10 had for them before version 21H2.
    const OLDER_POLICY: GUID = GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258);

    fn policy() -> Option<IAudioPolicyConfig> {
        unsafe {
            let factory: IInspectable = RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig")).ok()?;
            [IAudioPolicyConfig::IID, OLDER_POLICY].iter().find_map(|id| {
                let mut found = std::ptr::null_mut();
                factory.query(id, &mut found).ok().ok()?;
                (!found.is_null()).then(|| IAudioPolicyConfig::from_raw(found))
            })
        }
    }

    pub struct Sound {
        /// None on a Windows that has no such choice for an app.
        policy: Option<IAudioPolicyConfig>,
        enumerator: IMMDeviceEnumerator,
        /// As Windows lists them, to notice when one comes or goes.
        ids: Vec<String>,
        devices: Vec<(Device, Option<IAudioEndpointVolume>)>,
    }

    impl Sound {
        pub fn new() -> Result<Sound> {
            let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
            Ok(Sound { policy: policy(), enumerator, ids: Vec::new(), devices: Vec::new() })
        }

        /// Every device in use or ready, by name. Names are only read again when the set changes.
        pub fn devices(&mut self) -> Vec<Device> {
            let (mut found, mut defaults) = (Vec::new(), Vec::new());
            for (side, flow) in [(Side::Output, eRender), (Side::Input, eCapture)] {
                unsafe {
                    defaults.extend(self.enumerator.GetDefaultAudioEndpoint(flow, eMultimedia).and_then(|d| id(&d)));
                }
                found.extend(self.endpoints(flow).into_iter().filter_map(|device| Some((side, id(&device).ok()?, device))));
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

        fn endpoints(&self, flow: EDataFlow) -> Vec<IMMDevice> {
            unsafe {
                let Ok(all) = self.enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return Vec::new() };
                // one can go away between the count and here
                (0..all.GetCount().unwrap_or(0)).filter_map(|n| all.Item(n).ok()).collect()
            }
        }

        /// Every app with a sound session, by name. That includes quiet ones, as in Windows' own
        /// mixer: a game between two sounds or paused music should not drop out of the list.
        pub fn apps(&self) -> Vec<App> {
            let Some(policy) = &self.policy else { return Vec::new() };
            let mut apps: Vec<App> = Vec::new();
            for session in self.endpoints(eRender).iter().flat_map(sessions) {
                let process = unsafe { session.GetProcessId() }.unwrap_or(0);
                // nought is Windows' own sounds, which can also carry a process
                let skip = process == 0 || process == std::process::id() || unsafe { session.IsSystemSoundsSession() } == S_OK;
                if skip || apps.iter().any(|app| app.processes.contains(&process)) {
                    continue;
                }
                let Some((key, name)) = identify(process, &session) else { continue };
                match apps.iter_mut().find(|app| app.key == key) {
                    Some(app) => app.processes.push(process),
                    None => apps.push(App { key, name, processes: vec![process], output: None }),
                }
            }
            for app in &mut apps {
                app.output = app.processes.iter().find_map(|&process| {
                    let mut id = HSTRING::new();
                    unsafe { policy.get_persisted_default_endpoint(process, eRender, eMultimedia, &mut id) }.ok().ok()?;
                    unpack(&id.to_string())
                });
            }
            apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.key.clone()));
            apps
        }

        /// Gives an app its own output, or with none lets it follow the computer again.
        pub fn assign(&self, app: &App, output: Option<&str>) -> Result<()> {
            let policy = self.policy.as_ref().ok_or(E_NOTIMPL)?;
            let id = output.map(|id| HSTRING::from(pack(id))).unwrap_or_default();
            let mut result = Err(E_NOTIMPL.into());
            for &process in &app.processes {
                let set =
                    |role| unsafe { policy.set_persisted_default_endpoint(process, eRender, role, std::mem::transmute_copy(&id)).ok() };
                let done = set(eConsole).and_then(|()| set(eMultimedia));
                // for calls as well, though only the two above decide whether it worked
                let _ = set(eCommunications);
                // one process that has ended meanwhile does not matter: the choice is kept by file
                if result.is_err() {
                    result = done;
                }
            }
            result
        }
    }

    fn id(device: &IMMDevice) -> Result<String> {
        unsafe { Ok(take(device.GetId()?)) }
    }

    /// A device's sessions that have not ended.
    fn sessions(device: &IMMDevice) -> Vec<IAudioSessionControl2> {
        let read = || -> Result<Vec<IAudioSessionControl2>> {
            unsafe {
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let all = manager.GetSessionEnumerator()?;
                let open = |n| {
                    let session = all.GetSession(n).ok()?;
                    if session.GetState().ok()? == AudioSessionStateExpired { None } else { session.cast().ok() }
                };
                Ok((0..all.GetCount()?).filter_map(open).collect())
            }
        };
        read().unwrap_or_default()
    }

    /// What tells an app apart, and its name. None for a process that has ended.
    fn identify(process: u32, session: &IAudioSessionControl2) -> Option<(String, String)> {
        unsafe {
            let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) {
                Ok(handle) => Owned::new(handle),
                Err(error) if error.code() == E_ACCESSDENIED => {
                    let identifier = take(session.GetSessionIdentifier().ok()?);
                    let file = session_file(&identifier)?;
                    return Some((file.to_lowercase(), file_name(file).into()));
                }
                Err(_) => return None,
            };
            let mut state = 0;
            if GetExitCodeProcess(*handle, &mut state).is_ok() && state != STILL_ACTIVE.0 as u32 {
                return None;
            }
            let mut text = [0u16; 1024];
            let mut length = text.len() as u32;
            // an app from the Store has its name there and not in its file
            if GetApplicationUserModelId(*handle, &mut length, Some(PWSTR(text.as_mut_ptr()))) == ERROR_SUCCESS {
                let id = String::from_utf16_lossy(&text[..(length as usize).saturating_sub(1)]);
                let item: Result<IShellItem> = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None);
                if let Ok(name) = item.and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY)) {
                    return Some((id, take(name)));
                }
            }
            let mut length = text.len() as u32;
            QueryFullProcessImageNameW(*handle, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut length).ok()?;
            let path = String::from_utf16_lossy(&text[..length as usize]);
            let name = description(&path).unwrap_or_else(|| file_name(&path).into());
            Some((path.to_lowercase(), name))
        }
    }

    /// Reads and frees a text Windows made.
    unsafe fn take(text: PWSTR) -> String {
        unsafe {
            let read = text.to_string().unwrap_or_default();
            CoTaskMemFree(Some(text.0 as _));
            read
        }
    }

    /// The name a program file gives itself.
    fn description(path: &str) -> Option<String> {
        unsafe {
            let path = HSTRING::from(path);
            let size = GetFileVersionInfoSizeW(&path, None);
            if size == 0 {
                return None;
            }
            let mut block = vec![0u8; size as usize];
            GetFileVersionInfoW(&path, None, size, block.as_mut_ptr() as _).ok()?;
            let find = |place: PCWSTR| {
                let (mut found, mut length) = (std::ptr::null_mut(), 0);
                (VerQueryValueW(block.as_ptr() as _, place, &mut found, &mut length).as_bool() && length > 0)
                    .then_some((found, length as usize))
            };
            // the language and code page it is written in, two bytes each
            let (language, bytes) = find(w!("\\VarFileInfo\\Translation"))?;
            if bytes < 4 {
                return None;
            }
            let [language, page] = (language as *const [u16; 2]).read_unaligned();
            let place = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{page:04x}\\FileDescription"));
            let (text, length) = find(PCWSTR(place.as_ptr()))?;
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(text as *const u16, length));
            let text = text.trim_end_matches('\0').trim();
            (!text.is_empty()).then(|| text.to_owned())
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

    /// Changes the sound settings of the computer it runs on, so it only runs when asked for:
    /// cargo test -- --ignored --nocapture
    #[cfg(test)]
    mod tests {
        use super::*;
        use std::process::{Child, Command};
        use std::time::{Duration, Instant};
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

        fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
            let start = Instant::now();
            loop {
                if let Some(found) = ready() {
                    println!("{what}: yes, after {} ms", start.elapsed().as_millis());
                    return found;
                }
                assert!(start.elapsed() < Duration::from_secs(20), "{what}: not within 20 seconds");
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        /// Another process that plays silence until it is dropped.
        struct Player(Child);

        impl Player {
            fn start() -> Player {
                let path = std::env::temp_dir().join("audio-switch-silence.wav");
                let mut wave = Vec::from(*b"RIFF");
                wave.extend((36u32 + 96_000).to_le_bytes());
                wave.extend(b"WAVEfmt ");
                wave.extend(16u32.to_le_bytes());
                // plain samples, one channel, 48000 a second of two bytes each
                wave.extend([1u16, 1].map(u16::to_le_bytes).concat());
                wave.extend([48_000u32, 96_000].map(u32::to_le_bytes).concat());
                wave.extend([2u16, 16].map(u16::to_le_bytes).concat());
                wave.extend(b"data");
                wave.extend(96_000u32.to_le_bytes());
                wave.resize(44 + 96_000, 0);
                std::fs::write(&path, wave).unwrap();
                let script = format!("(New-Object Media.SoundPlayer '{}').PlayLooping(); Start-Sleep 120", path.display());
                Player(Command::new("powershell").args(["-NoProfile", "-Command", &script]).spawn().unwrap())
            }
        }

        impl Drop for Player {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        fn default(sound: &Sound, flow: EDataFlow, role: ERole) -> String {
            id(&unsafe { sound.enumerator.GetDefaultAudioEndpoint(flow, role) }.unwrap()).unwrap()
        }

        /// Whether the process plays on that output at this moment.
        fn plays_on(sound: &Sound, output: &str, process: u32) -> bool {
            let device = sound.endpoints(eRender).into_iter().find(|d| id(d).is_ok_and(|id| id == output));
            device
                .iter()
                .flat_map(sessions)
                .any(|session| unsafe { session.GetProcessId() == Ok(process) && session.GetState() == Ok(AudioSessionStateActive) })
        }

        #[test]
        #[ignore = "changes the sound settings, and needs sound devices"]
        fn switches_real_sound() {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() };
            let mut sound = Sound::new().unwrap();
            let devices = sound.devices();
            for device in &devices {
                println!("{} ({})", device.label(device.current), device.id);
            }

            for (side, flow) in [(Side::Output, eRender), (Side::Input, eCapture)] {
                let all: Vec<&Device> = devices.iter().filter(|d| d.side == side).collect();
                println!("{}: {} to switch between", side.title(), all.len());
                assert!(!all.is_empty());
                // the default comes last, so it is the default again afterwards
                for device in all.iter().filter(|d| !d.current).chain(all.iter().filter(|d| d.current)) {
                    switch(&device.id).unwrap();
                    for role in [eConsole, eMultimedia, eCommunications] {
                        assert_eq!(default(&sound, flow, role), device.id);
                    }
                    assert!(sound.devices().iter().any(|d| d.id == device.id && d.current));
                }
            }

            assert!(sound.policy.is_some(), "this Windows has no choice of output for an app");
            let usual = default(&sound, eRender, eMultimedia);
            let player = Player::start();
            let start = Instant::now();
            Sound::new().unwrap().devices();
            println!("the devices take {} ms, the apps {} ms", start.elapsed().as_millis(), {
                let start = Instant::now();
                sound.apps();
                start.elapsed().as_millis()
            });
            let find = |sound: &Sound, process| sound.apps().into_iter().find(|app| app.processes.contains(&process));
            let app = wait("the player is among the apps", || find(&sound, player.0.id()));
            println!("{app:?}");
            assert_eq!((app.name.as_str(), &app.output), ("Windows PowerShell", &None));
            wait("it plays on the default output", || plays_on(&sound, &usual, player.0.id()).then_some(()));

            let other = devices.iter().find(|d| d.side == Side::Output && d.id != usual);
            let chosen = other.map_or(&usual, |d| &d.id);
            sound.assign(&app, Some(chosen)).unwrap();
            assert_eq!(find(&sound, player.0.id()).unwrap().output.as_ref(), Some(chosen));
            if other.is_some() {
                wait("its sound moves to the chosen output", || plays_on(&sound, chosen, player.0.id()).then_some(()));
                let later = Player::start();
                wait("one started later plays there too", || plays_on(&sound, chosen, later.0.id()).then_some(()));
                let both = find(&sound, later.0.id()).unwrap();
                assert!(both.processes.contains(&player.0.id()), "two processes of one app make two rows");
            } else {
                println!("NOT TESTED: only one output, so no sound could move");
            }
            sound.assign(&app, None).unwrap();
            assert_eq!(find(&sound, player.0.id()).unwrap().output, None);
            wait("its sound is back on the default output", || plays_on(&sound, &usual, player.0.id()).then_some(()));

            let gone = App { processes: vec![u32::MAX], ..app };
            println!("setting a process that does not exist: {:?}", sound.assign(&gone, None));
            assert!(sound.assign(&gone, None).is_err());
        }
    }
}

/// Made-up devices and apps. Switching only moves "in use" or the app's speaker. With
/// AUDIO_SWITCH_DEMO=awkward there are many apps with long names, and none can be set.
#[cfg(feature = "demo")]
mod demo {
    use crate::{App, Device, Side};
    use std::cell::{Cell, RefCell};
    use windows::Win32::Foundation::E_FAIL;
    use windows::core::Result;

    thread_local! {
        static CURRENT: Cell<[usize; 2]> = const { Cell::new([0, 3]) };
        static APPS: RefCell<Vec<App>> = RefCell::new(made_up_apps());
    }

    fn awkward() -> bool {
        std::env::var_os("AUDIO_SWITCH_DEMO").is_some_and(|value| value == "awkward")
    }

    fn made_up_apps() -> Vec<App> {
        let app = |name: &str, output: Option<&str>| App {
            key: name.into(),
            name: name.into(),
            processes: vec![1],
            output: output.map(Into::into),
        };
        let mut apps = vec![app("Chrome", None), app("Racing Game", Some("0")), app("Spotify", Some("1"))];
        if awkward() {
            apps.extend((1..=12).map(|n| app(&format!("The Extraordinarily Long Name of Video Meeting Program Number {n}"), Some("2"))));
        }
        apps
    }

    pub struct Sound;

    impl Sound {
        pub fn new() -> Result<Sound> {
            Ok(Sound)
        }

        pub fn devices(&mut self) -> Vec<Device> {
            let television =
                if awkward() { "Living Room Television with Surround Sound (High Definition Audio Device)" } else { "Television" };
            let made_up = [
                ("Speakers (Realtek Audio)", Side::Output, false, Some(64), false),
                ("Studio Headphones", Side::Output, true, Some(35), false),
                (television, Side::Output, false, Some(20), true),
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

        pub fn apps(&self) -> Vec<App> {
            APPS.with_borrow(Clone::clone)
        }

        pub fn assign(&self, app: &App, output: Option<&str>) -> Result<()> {
            if awkward() {
                return Err(E_FAIL.into());
            }
            APPS.with_borrow_mut(|apps| {
                apps.iter_mut().filter(|a| a.key == app.key).for_each(|a| a.output = output.map(Into::into));
            });
            Ok(())
        }
    }

    pub fn switch(id: &str) -> Result<()> {
        let n = id.parse().unwrap_or(0);
        let [output, input] = CURRENT.get();
        CURRENT.set(if n < 3 { [n, input] } else { [output, n] });
        Ok(())
    }
}
