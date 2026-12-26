//! Programs that play a faint tone for the test of real sound, each in another common way.
//! All but one are this test exe, started again to run `plays`.
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, mpsc};
use std::time::{Duration, Instant};
use std::{env, io, io::BufRead, io::Write, thread};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::core::{Error, HRESULT, HSTRING, Interface, PCWSTR, Ref, Result, implement};

/// WASAPI on the default device. Windows leaves moving such a stream to the program.
pub const FIXED: &str = "WASAPI";
/// The same, but it opens its stream again when Windows says the default changed.
pub const FOLLOWS: &str = "WASAPI, opening again when told";
/// WASAPI on the virtual default device, whose streams Windows moves itself.
pub const ROUTED: &str = "WASAPI, routed by Windows";
/// PlaySound, as the .NET sound player uses it.
pub const POWERSHELL: &str = "PowerShell";
pub const KINDS: [&str; 4] = [FIXED, FOLLOWS, ROUTED, POWERSHELL];

const KIND: &str = "AUDIO_SWITCH_PLAYER";
const OPENED: &str = "@opened";
const ENDED: &str = "@ended ";

/// The name of an error, since Windows has no text for the ones of sound streams.
fn name(error: &Error) -> String {
    let name = match error.code() {
        AUDCLNT_E_NOT_INITIALIZED => "AUDCLNT_E_NOT_INITIALIZED",
        AUDCLNT_E_DEVICE_INVALIDATED => "AUDCLNT_E_DEVICE_INVALIDATED",
        AUDCLNT_E_UNSUPPORTED_FORMAT => "AUDCLNT_E_UNSUPPORTED_FORMAT",
        AUDCLNT_E_DEVICE_IN_USE => "AUDCLNT_E_DEVICE_IN_USE",
        AUDCLNT_E_ENDPOINT_CREATE_FAILED => "AUDCLNT_E_ENDPOINT_CREATE_FAILED",
        AUDCLNT_E_SERVICE_NOT_RUNNING => "AUDCLNT_E_SERVICE_NOT_RUNNING",
        AUDCLNT_E_RESOURCES_INVALIDATED => "AUDCLNT_E_RESOURCES_INVALIDATED",
        _ => return error.to_string(),
    };
    format!("{name} ({:#010X})", error.code().0)
}

/// What a player says about its stream.
#[derive(Default)]
struct Stream {
    opened: usize,
    /// Why it ended, if it did.
    ended: Option<String>,
}

/// Plays until it is dropped.
pub struct Player {
    pub kind: &'static str,
    child: Child,
    stream: Arc<Mutex<Stream>>,
}

impl Player {
    pub fn start(kind: &'static str) -> Player {
        Player::run(kind, kind)
    }

    /// Plays on one output by its id, whatever the default is.
    pub fn on(output: &str) -> Player {
        Player::run("WASAPI, by id", output)
    }

    fn run(kind: &'static str, how: &str) -> Player {
        let mut command = if kind == POWERSHELL {
            let script = format!("(New-Object Media.SoundPlayer '{}').PlayLooping(); Start-Sleep 300", tone_file());
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", &script]).stdin(Stdio::null());
            command
        } else {
            let mut command = Command::new(env::current_exe().unwrap());
            command.args(["player::plays", "--exact", "--ignored", "--nocapture"]).env(KIND, how).stdin(Stdio::piped());
            command
        };
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let stream = Arc::new(Mutex::new(Stream::default()));
        let (lines, heard) = (io::BufReader::new(child.stdout.take().unwrap()).lines(), stream.clone());
        thread::spawn(move || {
            for line in lines.map_while(io::Result::ok) {
                // the test runner can have written on the same line before
                if let Some((_, why)) = line.split_once(ENDED) {
                    heard.lock().unwrap().ended = Some(why.into());
                } else if line.contains(OPENED) {
                    let mut stream = heard.lock().unwrap();
                    stream.opened += 1;
                    stream.ended = None;
                }
            }
        });
        Player { kind, child, stream }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Why it has no stream any more, if so.
    pub fn ended(&self) -> Option<String> {
        self.stream.lock().unwrap().ended.clone()
    }

    /// Ends its stream and opens a new one in the same process. PowerShell cannot be told to.
    pub fn again(&mut self) {
        let opened = {
            let mut stream = self.stream.lock().unwrap();
            stream.ended = None;
            stream.opened
        };
        self.child.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
        // or the old stream could be taken for the new one
        let start = Instant::now();
        while self.stream.lock().unwrap().opened == opened && self.ended().is_none() {
            assert!(start.elapsed() < Duration::from_secs(20), "TEST RIG: {} did not start again", self.kind);
            thread::sleep(Duration::from_millis(10));
        }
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
    let watcher: IMMNotificationClient =
        Watcher { kind: kind.clone(), again: (kind == FOLLOWS).then(|| again.clone()), last: Mutex::default() }.into();
    unsafe { enumerator.RegisterEndpointNotificationCallback(&watcher).unwrap() };
    loop {
        if let Err(error) = play(&kind, &enumerator, &again) {
            // not opened again by itself, or it would look as if the stream had moved
            let why = name(&error);
            eprintln!("[{kind}] its stream ended: {why}");
            println!("{ENDED}{why}");
            while !again.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(10));
            }
        }
        again.store(false, Ordering::Relaxed);
    }
}

/// A new stream, and how many channels it has.
fn open(kind: &str, enumerator: &IMMDeviceEnumerator) -> Result<(IAudioClient, usize)> {
    unsafe {
        let client: IAudioClient = if kind == ROUTED {
            routed()?
        } else {
            let device = if kind.starts_with('{') {
                enumerator.GetDevice(&HSTRING::from(kind))?
            } else {
                enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?
            };
            let id = device.GetId()?;
            eprintln!("[{kind}] opens a stream on {}", id.to_string().unwrap_or_default());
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
        Ok((client, channels))
    }
}

/// Plays on a new stream until told to start again.
fn play(kind: &str, enumerator: &IMMDeviceEnumerator, again: &AtomicBool) -> Result<()> {
    let start = Instant::now();
    let (client, channels) = loop {
        match open(kind, enumerator) {
            // a device can stay taken for a moment after the last stream on it has ended
            Err(error) if error.code() == AUDCLNT_E_DEVICE_IN_USE && start.elapsed() < Duration::from_secs(5) => {
                thread::sleep(Duration::from_millis(500));
            }
            opened => break opened?,
        }
    };
    unsafe {
        let size = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        client.Start()?;
        println!("{OPENED}");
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
    /// Windows tells the same more than once.
    last: Mutex<String>,
}

impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, id: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            let id = if id.is_null() { String::new() } else { unsafe { id.to_string() }.unwrap_or_default() };
            if std::mem::replace(&mut *self.last.lock().unwrap(), id.clone()) == id {
                return Ok(());
            }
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
