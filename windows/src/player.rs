//! Programs that play a faint tone for the test of real sound, each in another common way.
//! All but one are this test exe, started again to run `plays`.
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once, mpsc};
use std::time::Duration;
use std::{env, io, io::Write, thread};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::core::{HRESULT, HSTRING, Interface, PCWSTR, Ref, Result, implement};

/// WASAPI on the default device. Windows leaves moving such a stream to the program.
pub const FIXED: &str = "WASAPI";
/// The same, but it opens its stream again when Windows says the default changed.
pub const FOLLOWS: &str = "WASAPI, opening again when told";
/// WASAPI on the virtual default device, whose streams Windows moves itself.
pub const ROUTED: &str = "WASAPI, routed by Windows";
/// PlaySound, as the .NET sound player uses it.
pub const POWERSHELL: &str = "PowerShell";
/// PowerShell comes last, because it cannot be told to start its sound again.
pub const KINDS: [&str; 4] = [FIXED, FOLLOWS, ROUTED, POWERSHELL];

const KIND: &str = "AUDIO_SWITCH_PLAYER";

/// Plays until it is dropped.
pub struct Player {
    pub kind: &'static str,
    child: Child,
}

impl Player {
    pub fn start(kind: &'static str) -> Player {
        let mut command = if kind == POWERSHELL {
            let script = format!("(New-Object Media.SoundPlayer '{}').PlayLooping(); Start-Sleep 300", tone_file());
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", &script]).stdin(Stdio::null());
            command
        } else {
            let mut command = Command::new(env::current_exe().unwrap());
            command.args(["player::plays", "--exact", "--ignored", "--nocapture"]).env(KIND, kind).stdin(Stdio::piped());
            command
        };
        Player { kind, child: command.stdout(Stdio::null()).spawn().unwrap() }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Ends its stream and opens a new one, in the same process.
    pub fn again(&mut self) {
        self.child.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One second of a faint tone.
fn tone_file() -> String {
    static WRITTEN: Once = Once::new();
    let path = env::temp_dir().join("audio-switch-tone.wav");
    WRITTEN.call_once(|| {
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
        wave.extend((0..48_000).flat_map(|n| ((tone(n) * 32_767.0) as i16).to_le_bytes()));
        std::fs::write(&path, wave).unwrap();
    });
    path.display().to_string()
}

fn tone(sample: usize) -> f32 {
    if (sample / 120).is_multiple_of(2) { 0.01 } else { -0.01 }
}

#[test]
#[ignore = "is a program of its own, which the test of real sound starts"]
fn plays() {
    let Ok(kind) = env::var(KIND) else { return };
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).unwrap() };
    let again = Arc::new(AtomicBool::new(false));
    let told = again.clone();
    thread::spawn(move || {
        for _ in io::stdin().lines() {
            told.store(true, Ordering::Relaxed);
        }
        // the test has ended, however it did
        std::process::exit(0);
    });
    let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap() };
    let watcher: IMMNotificationClient = Watcher { kind: kind.clone(), again: (kind == FOLLOWS).then(|| again.clone()) }.into();
    unsafe { enumerator.RegisterEndpointNotificationCallback(&watcher).unwrap() };
    loop {
        if let Err(error) = play(&kind, &enumerator, &again) {
            // not opened again by itself, or it would look as if the stream had moved
            eprintln!("[{kind}] its stream ended: {error}");
            while !again.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(10));
            }
        }
        again.store(false, Ordering::Relaxed);
    }
}

/// Plays on a new stream until told to start again.
fn play(kind: &str, enumerator: &IMMDeviceEnumerator, again: &AtomicBool) -> Result<()> {
    unsafe {
        let client: IAudioClient = if kind == ROUTED {
            routed()?
        } else {
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let id = device.GetId()?;
            eprintln!("[{kind}] opens a stream on its default, {}", id.to_string().unwrap_or_default());
            CoTaskMemFree(Some(id.0 as _));
            device.Activate(CLSCTX_ALL, None)?
        };
        let format = client.GetMixFormat()?;
        let (channels, bits) = ((*format).nChannels as usize, (*format).wBitsPerSample);
        // a fifth of a second, in units of 100 nanoseconds
        let opened = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, format, None);
        CoTaskMemFree(Some(format as _));
        opened?;
        assert_eq!(bits, 32, "Windows mixes in 32 bit floats");
        let size = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        client.Start()?;
        let mut sample = 0;
        while !again.load(Ordering::Relaxed) {
            let free = size - client.GetCurrentPadding()?;
            if free > 0 {
                let data = std::slice::from_raw_parts_mut(render.GetBuffer(free)? as *mut f32, free as usize * channels);
                for frame in data.chunks_mut(channels) {
                    frame.fill(tone(sample));
                    sample += 1;
                }
                render.ReleaseBuffer(free, 0)?;
            }
            thread::sleep(Duration::from_millis(10));
        }
        client.Stop()
    }
}

/// The default device as something Windows keeps up to date, in place of the one it is just now.
fn routed() -> Result<IAudioClient> {
    let (sender, ready) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(sender).into();
    let name = HSTRING::from("{E6327CAD-DCEC-4949-AE8A-991E976A79D2}");
    unsafe {
        let operation = ActivateAudioInterfaceAsync(&name, &IAudioClient::IID, None, &handler)?;
        ready.recv_timeout(Duration::from_secs(10)).expect("Windows did not answer");
        let (mut result, mut found) = (HRESULT(0), None);
        operation.GetActivateResult(&mut result, &mut found)?;
        result.ok()?;
        found.unwrap().cast()
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// Tells what Windows tells this process, whether it acts on that or not.
#[implement(IMMNotificationClient)]
struct Watcher {
    kind: String,
    again: Option<Arc<AtomicBool>>,
}

impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, id: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            let id = if id.is_null() { String::new() } else { unsafe { id.to_string() }.unwrap_or_default() };
            eprintln!("[{}] is told that the default is now {id}", self.kind);
            if let Some(again) = &self.again {
                again.store(true, Ordering::Relaxed);
            }
        }
        Ok(())
    }

    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
