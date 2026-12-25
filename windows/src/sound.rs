//! The sound devices and playing apps Windows knows, and switching between devices.
#[cfg(feature = "demo")]
pub use demo::{Sound, apps, assign, output, switch};
#[cfg(not(feature = "demo"))]
pub use real::{Sound, apps, assign, output, switch};

#[cfg(not(feature = "demo"))]
mod real {
    use crate::{App, Device, Side, file_name, pack, session_file, shared_name, unpack};
    use std::ffi::c_void;
    use windows::Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::{E_ACCESSDENIED, E_NOTIMPL, ERROR_NOT_FOUND, ERROR_SUCCESS, HANDLE, S_OK, STILL_ACTIVE},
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

    /// None on a Windows that has no such choice for an app.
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
                }
                found.extend(endpoints(&self.enumerator, flow).into_iter().filter_map(|device| Some((side, id(&device).ok()?, device))));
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

    fn endpoints(enumerator: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<IMMDevice> {
        unsafe {
            let Ok(all) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return Vec::new() };
            // one can go away between the count and here
            (0..all.GetCount().unwrap_or(0)).filter_map(|n| all.Item(n).ok()).collect()
        }
    }

    /// Every app with a sound session, by name. That includes quiet ones, as in Windows' own
    /// mixer: a game between two sounds or paused music should not drop out of the list.
    /// Reading their names can take a while, so this is not for the thread with the window.
    pub fn apps() -> Vec<App> {
        let Some(policy) = policy() else { return Vec::new() };
        let mut apps: Vec<(App, Program, Vec<String>)> = Vec::new();
        for (process, program, name) in programs() {
            let key = program.key();
            let place = apps.iter().position(|(app, ..)| app.key == key).unwrap_or_else(|| {
                apps.push((App { key, name: String::new(), output: None }, program, Vec::new()));
                apps.len() - 1
            });
            let (app, _, names) = &mut apps[place];
            names.push(name);
            app.output = app.output.take().or_else(|| choice(&policy, process, eMultimedia));
        }
        let named = |(app, program, names): (App, Program, Vec<String>)| {
            let name = shared_name(&names).map_or_else(|| program.name(), str::to_owned);
            App { name, ..app }
        };
        let mut apps: Vec<App> = apps.into_iter().map(named).collect();
        apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.key.clone()));
        apps
    }

    /// The output Windows keeps for the program of a process.
    fn choice(policy: &IAudioPolicyConfig, process: u32, role: ERole) -> Option<String> {
        let mut id = HSTRING::new();
        unsafe { policy.get_persisted_default_endpoint(process, eRender, role, &mut id) }.ok().ok()?;
        unpack(&id.to_string())
    }

    /// The output an app has now, for after a failure. None if the app has ended.
    pub fn output(app: &App) -> Option<Option<String>> {
        let policy = policy()?;
        let same = programs().into_iter().filter(|(_, program, _)| program.key() == app.key);
        let mut found = same.map(|(process, _held, _)| choice(&policy, process, eMultimedia)).peekable();
        found.peek()?;
        Some(found.flatten().next())
    }

    /// Gives an app its own output, or with none lets it follow the computer again. It fails unless
    /// Windows takes that for calls too, or a chat app could go on in the wrong place unnoticed.
    pub fn assign(app: &App, output: Option<&str>) -> Result<()> {
        let policy = policy().ok_or(E_NOTIMPL)?;
        let id = output.map(|id| HSTRING::from(pack(id))).unwrap_or_default();
        let mut result = Err(ERROR_NOT_FOUND.to_hresult().into());
        // the program is held until it is set, so its process cannot become another one meanwhile
        for (process, _held, _) in programs().into_iter().filter(|(_, program, _)| program.key() == app.key) {
            let set = |role| unsafe { policy.set_persisted_default_endpoint(process, eRender, role, std::mem::transmute_copy(&id)).ok() };
            // the one the window shows goes first: if it fails, nothing has changed
            let done = [eMultimedia, eConsole, eCommunications].into_iter().try_for_each(set);
            // one process that ends just now does not matter: the choice is kept by file
            if result.is_err() {
                result = done;
            }
        }
        result
    }

    /// The process, program and own name of every sound session on an output.
    fn programs() -> Vec<(u32, Program, String)> {
        let enumerator: Result<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
        let Ok(enumerator) = enumerator else { return Vec::new() };
        let read = |session: IAudioSessionControl2| unsafe {
            let process = session.GetProcessId().ok()?;
            // nought is Windows' own sounds, which can also carry a process
            if process == 0 || process == std::process::id() || session.IsSystemSoundsSession() == S_OK {
                return None;
            }
            let name = session.GetDisplayName().map(|name| take(name)).unwrap_or_default();
            Some((process, Program::of(process, &session)?, name))
        };
        endpoints(&enumerator, eRender).iter().flat_map(sessions).filter_map(read).collect()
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

    /// What a process runs.
    struct Program {
        /// Its file, or its id if it came from the Store.
        place: String,
        store: bool,
        /// While this is open, Windows gives the number of the process to no other.
        _process: Option<Owned<HANDLE>>,
    }

    impl Program {
        /// None for a process that has ended.
        fn of(process: u32, session: &IAudioSessionControl2) -> Option<Program> {
            unsafe {
                let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) {
                    Ok(handle) => Owned::new(handle),
                    Err(error) if error.code() == E_ACCESSDENIED => {
                        let identifier = take(session.GetSessionIdentifier().ok()?);
                        return Some(Program { place: session_file(&identifier)?.into(), store: false, _process: None });
                    }
                    Err(_) => return None,
                };
                let mut state = 0;
                if GetExitCodeProcess(*handle, &mut state).is_ok() && state != STILL_ACTIVE.0 as u32 {
                    return None;
                }
                let mut text = [0u16; 1024];
                let mut length = text.len() as u32;
                let store = GetApplicationUserModelId(*handle, &mut length, Some(PWSTR(text.as_mut_ptr()))) == ERROR_SUCCESS;
                if store {
                    // this one counts the nought at the end
                    length = length.saturating_sub(1);
                } else {
                    length = text.len() as u32;
                    QueryFullProcessImageNameW(*handle, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut length).ok()?;
                }
                Some(Program { place: String::from_utf16_lossy(&text[..length as usize]), store, _process: Some(handle) })
            }
        }

        fn key(&self) -> String {
            self.place.to_lowercase()
        }

        fn name(&self) -> String {
            if !self.store {
                return description(&self.place).unwrap_or_else(|| file_name(&self.place).into());
            }
            // an app from the Store has its name there and not in its file
            unsafe {
                let item: Result<IShellItem> =
                    SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{}", self.place)), None);
                let name = item.and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|name| take(name));
                name.unwrap_or_else(|_| self.place.split('_').next().unwrap_or_default().into())
            }
        }
    }

    /// Reads and frees a text Windows made. It can be missing even when Windows reports success.
    unsafe fn take(text: PWSTR) -> String {
        if text.is_null() {
            return String::new();
        }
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
        use crate::player::{KINDS, POWERSHELL, Player};
        use std::time::{Duration, Instant};
        use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

        fn default(sound: &Sound, flow: EDataFlow, role: ERole) -> String {
            id(&unsafe { sound.enumerator.GetDefaultAudioEndpoint(flow, role) }.unwrap()).unwrap()
        }

        /// Puts something back at the end, also when the test fails on the way.
        struct After<F: FnMut()>(F);

        impl<F: FnMut()> Drop for After<F> {
            fn drop(&mut self) {
                (self.0)();
            }
        }

        /// What Windows keeps for the process in all three roles.
        fn choices(process: u32) -> [Option<String>; 3] {
            [eConsole, eMultimedia, eCommunications].map(|role| choice(&policy().unwrap(), process, role))
        }

        /// Every sound session of a process: the output, whether it is active, and how loud it is.
        fn sounds(process: u32) -> Vec<(String, bool, f32)> {
            let sound = Sound::new().unwrap();
            let mut found = Vec::new();
            for device in endpoints(&sound.enumerator, eRender) {
                for session in sessions(&device) {
                    unsafe {
                        if session.GetProcessId() == Ok(process) {
                            let peak = session.cast::<IAudioMeterInformation>().and_then(|meter| meter.GetPeakValue()).unwrap_or(0.0);
                            found.push((id(&device).unwrap(), session.GetState() == Ok(AudioSessionStateActive), peak));
                        }
                    }
                }
            }
            found
        }

        /// Waits until each player is heard on that output and on no other, and prints what became
        /// of it. Gives back the ones that were not.
        fn measure(step: &str, players: &[Player], output: &Device) -> Vec<String> {
            if players.is_empty() {
                return Vec::new();
            }
            let start = Instant::now();
            let mut after = vec![None; players.len()];
            while after.contains(&None) && start.elapsed() < Duration::from_secs(10) {
                for (player, after) in players.iter().zip(&mut after).filter(|(_, after)| after.is_none()) {
                    let mut heard = sounds(player.id());
                    heard.retain(|(_, active, peak)| *active && *peak > 0.0005);
                    if !heard.is_empty() && heard.iter().all(|(id, ..)| *id == output.id) {
                        *after = Some(start.elapsed().as_millis());
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let mut missing = Vec::new();
            println!("RESULT {step}, wanted on {}:", output.name);
            for (player, after) in players.iter().zip(after) {
                let result = match (after, player.ended()) {
                    (Some(after), _) => {
                        println!("  yes, after {after} ms: {}", player.kind);
                        continue;
                    }
                    (None, Some(why)) => format!("NOTHING TO MEASURE, its stream ended with {why}"),
                    (None, None) => "NO, not within 10 seconds".into(),
                };
                println!("  {result}: {}. Its sessions: {:?}", player.kind, sounds(player.id()));
                missing.push(format!("{step}: {}: {result}", player.kind));
            }
            missing
        }

        /// Whether two outputs can play at the same time, by id and with no choice for any app.
        fn play_together(one: &Device, two: &Device) -> bool {
            let step = format!("RIG, {} and {} at once", one.name, two.name);
            let first = [Player::on(&one.id)];
            let alone = measure(&step, &first, one).is_empty();
            let second = [Player::on(&two.id)];
            alone && measure(&step, &second, two).is_empty() && measure(&step, &first, one).is_empty()
        }

        /// Measures what becomes of sound from these players when their programs get another output
        /// and go back to Default. Gives back what has to work and did not.
        fn follow(kinds: &[&'static str], usual: &Device, other: &Device) -> Vec<String> {
            let start_all = || {
                // an output can stay taken for a moment after the last program on it has ended
                std::thread::sleep(Duration::from_secs(2));
                kinds.iter().map(|kind| Player::start(kind)).collect::<Vec<_>>()
            };
            let can_start_again = kinds.iter().filter(|kind| **kind != POWERSHELL).count();
            let mut failed = Vec::new();

            // to compare with: which of them move when the whole computer does
            let players = start_all();
            let wrong = measure("just started", &players, usual);
            assert!(wrong.is_empty(), "TEST RIG, not the feature: {wrong:#?}");
            switch(&other.id).unwrap();
            measure("whole computer switched, already playing", &players, other);
            switch(&usual.id).unwrap();
            measure("whole computer switched back, already playing", &players, usual);
            drop(players);

            let mut players = start_all();
            let wrong = measure("started before the choice", &players, usual);
            assert!(wrong.is_empty(), "TEST RIG, not the feature: {wrong:#?}");
            let chosen = player_apps();
            // made after the players, so it runs while they still do
            let _restore = After(|| {
                for app in &chosen {
                    println!("{} back to {:?}: {:?}", app.name, app.output, assign(app, app.output.as_deref()));
                }
            });
            for app in &chosen {
                assign(app, Some(&other.id)).unwrap();
                assert_eq!(output(app), Some(Some(other.id.clone())));
            }
            for player in &players {
                assert_eq!(choices(player.id()), [Some(other.id.clone()), Some(other.id.clone()), Some(other.id.clone())]);
            }
            measure("speaker chosen, already playing", &players, other);
            let first = &mut players[..can_start_again];
            first.iter_mut().for_each(Player::again);
            failed.extend(measure("speaker chosen, new sound in the same process", first, other));
            drop(players);
            players = start_all();
            failed.extend(measure("speaker chosen, program started again", &players, other));

            // as if the number of a process now belonged to another program
            let stranger = App { key: r"c:\another\program.exe".into(), ..chosen[0].clone() };
            assert!(assign(&stranger, None).is_err());
            assert_eq!(output(&chosen[0]), Some(Some(other.id.clone())));

            for app in &chosen {
                assign(app, None).unwrap();
                assert_eq!(output(app), Some(None));
            }
            for player in &players {
                assert_eq!(choices(player.id()), [None, None, None]);
            }
            measure("back to Default, already playing", &players, usual);
            let first = &mut players[..can_start_again];
            first.iter_mut().for_each(Player::again);
            failed.extend(measure("back to Default, new sound in the same process", first, usual));
            drop(players);
            players = start_all();
            failed.extend(measure("back to Default, program started again", &players, usual));
            drop(players);
            for app in &chosen {
                assert!(assign(app, None).is_err(), "an app that has ended was set");
                assert_eq!(output(app), None);
            }
            failed
        }

        /// The rows of the programs that play here.
        fn player_apps() -> Vec<App> {
            let this = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
            apps().into_iter().filter(|app| app.key == this || app.key.ends_with("\\powershell.exe")).collect()
        }

        #[test]
        fn a_missing_text_is_empty() {
            assert_eq!(unsafe { take(PWSTR::null()) }, "");
        }

        /// How many handles this process has open.
        fn handles() -> u32 {
            let mut count = 0;
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) }.unwrap();
            count
        }

        /// Reads the apps as the window does, on a thread that ends with it.
        fn read_on_a_thread() {
            let read = || unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
                assert!(!apps().is_empty());
                CoUninitialize();
            };
            std::thread::spawn(read).join().unwrap();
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

            let _devices = After(|| {
                for device in devices.iter().filter(|d| d.current) {
                    println!("back to {}: {:?}", device.name, switch(&device.id));
                }
            });
            for (side, flow) in [(Side::Output, eRender), (Side::Input, eCapture)] {
                let all: Vec<&Device> = devices.iter().filter(|d| d.side == side).collect();
                println!("{}: {} to switch between", side.title(), all.len());
                assert!(!all.is_empty());
                // the default comes last, so it is the default again for what follows
                for device in all.iter().filter(|d| !d.current).chain(all.iter().filter(|d| d.current)) {
                    switch(&device.id).unwrap();
                    for role in [eConsole, eMultimedia, eCommunications] {
                        assert_eq!(default(&sound, flow, role), device.id);
                    }
                    assert!(sound.devices().iter().any(|d| d.id == device.id && d.current));
                }
            }

            assert!(policy().is_some(), "this Windows has no choice of output for an app");
            let outputs: Vec<&Device> = devices.iter().filter(|d| d.side == Side::Output).collect();
            let usual = *outputs.iter().find(|d| d.current).unwrap();
            // first whether the outputs themselves work, or their faults would look like the feature's
            for output in &outputs {
                let wrong = measure("RIG, alone", &[Player::on(&output.id)], output);
                assert!(wrong.is_empty(), "TEST RIG, not the feature: {wrong:#?}");
            }
            let mut together = Vec::new();
            for (n, one) in outputs.iter().enumerate() {
                together.extend(outputs[n + 1..].iter().filter(|two| play_together(one, two)).map(|two| [*one, *two]));
            }

            let players = KINDS.map(Player::start);
            let wrong = measure("every way to play", &players, usual);
            assert!(wrong.is_empty(), "TEST RIG, not the feature: {wrong:#?}");
            let start = Instant::now();
            let rows = player_apps();
            println!("reading the apps takes {} ms: {rows:?}", start.elapsed().as_millis());
            assert_eq!(rows.len(), 2, "every program has to make one row, however many processes it has");
            assert!(rows.iter().any(|app| app.name.starts_with("Windows PowerShell")));

            // Windows opens some for itself the first times
            (0..5).for_each(|_| read_on_a_thread());
            let before = handles();
            (0..50).for_each(|_| read_on_a_thread());
            let after = handles();
            println!("handles before and after reading the apps 50 times: {before}, {after}");
            assert!(after < before + 20, "reading the apps leaks handles");
            drop(players);

            let partner = together.iter().find(|pair| pair.contains(&usual)).map(|[one, two]| if *one == usual { *two } else { *one });
            // everything is measured before a failure ends the test
            let failed: Vec<String> = if let Some(other) = partner {
                println!("RESULT RIG: {} and {} are independent, so all play at once", usual.name, other.name);
                follow(&KINDS, usual, other)
            } else {
                println!("RESULT RIG: no output can play next to {}, so one program plays at a time", usual.name);
                println!("  and what is said about sound that is already playing proves nothing");
                let other = *outputs.iter().find(|d| !d.current).expect("TEST RIG: this needs two outputs");
                KINDS.iter().flat_map(|kind| follow(&[kind], usual, other)).collect()
            };
            assert!(failed.is_empty(), "these have to work: {failed:#?}");
        }
    }
}

/// Made-up devices and apps. Switching only moves "in use" or the app's speaker. With
/// AUDIO_SWITCH_DEMO=awkward there are many apps with long names, and none can be set, except
/// Chrome, which is only partly set; with AUDIO_SWITCH_DEMO=slow it takes three seconds to find the apps.
#[cfg(feature = "demo")]
mod demo {
    use crate::{App, Device, Side};
    use std::cell::Cell;
    use std::sync::{LazyLock, Mutex, PoisonError};
    use windows::Win32::Foundation::E_FAIL;
    use windows::core::Result;

    thread_local!(static CURRENT: Cell<[usize; 2]> = const { Cell::new([0, 3]) });
    static APPS: LazyLock<Mutex<Vec<App>>> = LazyLock::new(|| Mutex::new(made_up_apps()));

    fn is(kind: &str) -> bool {
        std::env::var_os("AUDIO_SWITCH_DEMO").is_some_and(|value| value == kind)
    }

    fn made_up_apps() -> Vec<App> {
        let app = |name: &str, output: Option<&str>| App { key: name.into(), name: name.into(), output: output.map(Into::into) };
        let mut apps = vec![app("Chrome", None), app("Racing Game", Some("0")), app("Spotify", Some("1"))];
        if is("awkward") {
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
                if is("awkward") { "Living Room Television with Surround Sound (High Definition Audio Device)" } else { "Television" };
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
    }

    pub fn apps() -> Vec<App> {
        if is("slow") {
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        APPS.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn assign(app: &App, output: Option<&str>) -> Result<()> {
        if is("awkward") && app.key != "Chrome" {
            return Err(E_FAIL.into());
        }
        let mut apps = APPS.lock().unwrap_or_else(PoisonError::into_inner);
        apps.iter_mut().filter(|a| a.key == app.key).for_each(|a| a.output = output.map(Into::into));
        if is("awkward") { Err(E_FAIL.into()) } else { Ok(()) }
    }

    pub fn output(app: &App) -> Option<Option<String>> {
        let apps = APPS.lock().unwrap_or_else(PoisonError::into_inner);
        apps.iter().find(|a| a.key == app.key).map(|a| a.output.clone())
    }

    pub fn switch(id: &str) -> Result<()> {
        let n = id.parse().unwrap_or(0);
        let [output, input] = CURRENT.get();
        CURRENT.set(if n < 3 { [n, input] } else { [output, n] });
        Ok(())
    }
}
