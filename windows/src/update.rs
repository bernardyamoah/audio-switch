//! Asks GitHub for the newest version, only when told to. It answers with the address of that
//! release, so nothing has to be downloaded or read but one line, which is not trusted.
#![cfg_attr(not(windows), allow(dead_code))]

pub const PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");

/// The numbers of a version, without noughts at the end so that 1.1 equals 1.1.0.
#[derive(Debug, PartialEq, PartialOrd)]
pub struct Version(Vec<u32>);

impl Version {
    pub fn own() -> Version {
        // the demo is an old one, so that there is always a newer release to tell about
        let own = if cfg!(feature = "demo") { "1.0" } else { env!("CARGO_PKG_VERSION") };
        Version::read(own).unwrap_or(Version(Vec::new()))
    }

    /// Only numbers with dots between them.
    fn read(text: &str) -> Option<Version> {
        if text.len() > 20 {
            return None;
        }
        // a plain parse would take "+1" as well
        let number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit()).then(|| part.parse().ok())?;
        let mut numbers: Vec<u32> = text.split('.').map(number).collect::<Option<_>>()?;
        while numbers.last() == Some(&0) {
            numbers.pop();
        }
        Some(Version(numbers))
    }

    /// From the address of a release of this very repo.
    fn of_release(address: &str) -> Option<Version> {
        Version::read(address.strip_prefix(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/tag/v"))?)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut numbers = self.0.clone();
        numbers.resize(numbers.len().max(2), 0);
        to.write_str(&numbers.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
    }
}

/// The newest release, or none if that cannot be found out. It can take a while.
#[cfg(windows)]
pub fn newest() -> Option<Version> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, w};

    struct Handle(*mut c_void);

    impl Handle {
        fn new(handle: *mut c_void) -> Option<Handle> {
            (!handle.is_null()).then_some(Handle(handle))
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    const HOST: &str = "github.com";
    let path = PAGE.strip_prefix("https://")?.strip_prefix(HOST)?;
    unsafe {
        let none = PCWSTR::null();
        let session = Handle::new(WinHttpOpen(w!("Audio Switch"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, none, none, 0))?;
        // for finding the address, connecting, sending and the answer, each
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000).ok()?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(HOST), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let path = HSTRING::from(path);
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("HEAD"), &path, none, none, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        // where it would send us on to is the answer
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never)).ok()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        // a longer address does not fit, which fails like any other wrong one
        let mut address = [0u16; 256];
        let mut bytes = size_of_val(&address) as u32;
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_LOCATION, none, Some(address.as_mut_ptr() as _), &mut bytes, std::ptr::null_mut())
            .ok()?;
        Version::of_release(&String::from_utf16(address.get(..bytes as usize / 2)?).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAG: &str = "https://github.com/bernardyamoah/audio-switch/releases/tag/";

    #[test]
    fn reads_only_a_release_of_this_repo() {
        let read = |address: &str| Version::of_release(address).map(|version| version.to_string());
        assert_eq!(read(&format!("{TAG}v1.1")).as_deref(), Some("1.1"));
        assert_eq!(read(&format!("{TAG}v1.2.3")).as_deref(), Some("1.2.3"));
        assert_eq!(read(&format!("{TAG}v2")).as_deref(), Some("2.0"));
        for wrong in ["", "1.2", "v", "v1.2-beta", "v1.2/", "v1.2?a=1", "v1..2", "v.1", "v1.", "v+1.2", "v1.2\n", "v 1.2", "v\u{661}.2"] {
            assert_eq!(read(&format!("{TAG}{wrong}")), None, "{wrong:?}");
        }
        // too big for a number, and too long
        assert_eq!(read(&format!("{TAG}v4294967296.0")), None);
        assert_eq!(read(&format!("{TAG}v{}", "1.".repeat(5000) + "1")), None);
        for wrong in [
            "",
            "https://example.com/bernardyamoah/audio-switch/releases/tag/v1.2",
            "https://github.com.example.com/bernardyamoah/audio-switch/releases/tag/v1.2",
            "http://github.com/bernardyamoah/audio-switch/releases/tag/v1.2",
            "https://github.com/someone/audio-switch/releases/tag/v1.2",
            "https://github.com/bernardyamoah/other/releases/tag/v1.2",
            "https://github.com/bernardyamoah/audio-switch/releases",
        ] {
            assert_eq!(read(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn compares_number_by_number() {
        let read = |text: &str| Version::read(text).unwrap();
        assert!(read("1.10") > read("1.9"));
        assert!(read("1.1.1") > read("1.1"));
        assert!(read("2") > read("1.99.99"));
        assert_eq!(read("1.1"), read("1.1.0"));
        assert_eq!(read("1.1.0").to_string(), "1.1");
        assert!(Version::own() >= read("1"));
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "asks GitHub"]
    fn asks_github() {
        let (newest, own) = (newest().expect("GitHub named no release"), Version::own());
        let answer = if newest > own { "there is a newer one" } else { "up to date" };
        println!("RESULT: the newest release is {newest}, this is {own}: {answer}");
    }

    /// An experiment: each check in the app leaves one event open. This tells which part does.
    #[test]
    #[cfg(windows)]
    #[ignore = "asks GitHub, for some minutes"]
    fn handles_left_open() {
        use std::ffi::c_void;
        use std::thread::sleep;
        use std::time::Duration;
        use windows::Win32::Foundation::*;
        use windows::Win32::Networking::WinHttp::*;
        use windows::Win32::System::Com::*;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::{HSTRING, PCWSTR, w};

        const ROUNDS: usize = 20;
        fn measure(what: &str, mut run: impl FnMut(usize) -> usize) {
            let count = || {
                // closing a connection goes on for a while
                sleep(Duration::from_secs(3));
                let mut count = 0;
                unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count).unwrap() };
                count as i64
            };
            run(5);
            let before = count();
            let worked = run(ROUNDS);
            println!("RESULT {:+4} handles, {worked} of {ROUNDS} worked: {what}", count() - before);
        }
        // as the app does it
        fn on_new_threads(rounds: usize, com: bool, work: impl Fn() -> bool + Copy + Send + 'static) -> usize {
            let run = move || unsafe {
                if com {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                }
                let worked = work();
                if com {
                    CoUninitialize();
                }
                worked
            };
            (0..rounds).filter(|_| std::thread::spawn(run).join().unwrap()).count()
        }
        fn open(access: WINHTTP_ACCESS_TYPE) -> *mut c_void {
            unsafe { WinHttpOpen(w!("Audio Switch"), access, PCWSTR::null(), PCWSTR::null(), 0) }
        }
        fn close(handle: *mut c_void) -> bool {
            unsafe { WinHttpCloseHandle(handle).is_ok() }
        }
        // the steps of newest(), which can stop before the network and can close the connection at once
        fn request(session: *mut c_void, send: bool, keep_alive: bool) -> bool {
            unsafe {
                let none = PCWSTR::null();
                let server = WinHttpConnect(session, w!("github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0);
                let path = HSTRING::from(PAGE.strip_prefix("https://github.com").unwrap());
                let request = WinHttpOpenRequest(server, w!("HEAD"), &path, none, none, std::ptr::null(), WINHTTP_FLAG_SECURE);
                let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
                let mut worked = WinHttpSetOption(Some(request), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never)).is_ok();
                if !keep_alive {
                    let off = WINHTTP_DISABLE_KEEP_ALIVE.to_ne_bytes();
                    worked &= WinHttpSetOption(Some(request), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off)).is_ok();
                }
                if send {
                    worked &= WinHttpSendRequest(request, None, None, 0, 0, 0).is_ok()
                        && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();
                }
                close(request) && close(server) && worked
            }
        }
        fn whole(access: WINHTTP_ACCESS_TYPE, send: bool, keep_alive: bool) -> bool {
            let session = open(access);
            let worked = request(session, send, keep_alive);
            close(session) && worked
        }
        fn message(style: MESSAGEBOX_STYLE) -> bool {
            const TITLE: PCWSTR = w!("Audio Switch handle test");
            unsafe extern "system" fn close_it(_: HWND, _: u32, _: usize, _: u32) {
                if let Ok(window) = unsafe { FindWindowW(w!("#32770"), TITLE) } {
                    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
            unsafe {
                let timer = SetTimer(None, 0, 100, Some(close_it));
                let answer = MessageBoxW(None, w!("This closes by itself."), TITLE, style | MB_SETFOREGROUND);
                KillTimer(None, timer).is_ok() && answer == IDOK
            }
        }
        const AUTO: WINHTTP_ACCESS_TYPE = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;

        measure("a. a thread that does nothing", |rounds| on_new_threads(rounds, false, || true));
        measure("a2. the same with COM", |rounds| on_new_threads(rounds, true, || true));
        measure("b. newest() on new threads with COM, as in the app", |rounds| on_new_threads(rounds, true, || newest().is_some()));
        measure("b2. the same without COM", |rounds| on_new_threads(rounds, false, || newest().is_some()));
        measure("b3. the same as b, but each thread waits a second before it ends", |rounds| {
            on_new_threads(rounds, true, || {
                let worked = newest().is_some();
                sleep(Duration::from_secs(1));
                worked
            })
        });
        measure("c. newest() again and again on one thread", |rounds| {
            std::thread::spawn(move || (0..rounds).filter(|_| newest().is_some()).count()).join().unwrap()
        });
        measure("d. only a session, automatic proxy", |rounds| on_new_threads(rounds, true, || close(open(AUTO))));
        measure("d2. only a session, no proxy", |rounds| on_new_threads(rounds, true, || close(open(WINHTTP_ACCESS_TYPE_NO_PROXY))));
        measure("d3. session, connection and request, nothing sent", |rounds| on_new_threads(rounds, true, || whole(AUTO, false, true)));
        measure("e. a message box as in the app", |rounds| (0..rounds).filter(|_| message(MB_ICONINFORMATION)).count());
        measure("e2. the same without its icon and sound", |rounds| (0..rounds).filter(|_| message(MESSAGEBOX_STYLE(0))).count());
        measure("f. possible fix: the whole request, no proxy", |rounds| {
            on_new_threads(rounds, true, || whole(WINHTTP_ACCESS_TYPE_NO_PROXY, true, true))
        });
        measure("f2. possible fix: the whole request, the proxy set for WinHTTP", |rounds| {
            on_new_threads(rounds, true, || whole(WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, true, true))
        });
        measure("f3. possible fix: the whole request, connection not kept alive", |rounds| {
            on_new_threads(rounds, true, || whole(AUTO, true, false))
        });
        // a pointer cannot go to another thread, a number can
        let session = open(AUTO) as usize;
        measure("f4. possible fix: one session for all, connection not kept alive", |rounds| {
            on_new_threads(rounds, true, move || request(session as _, true, false))
        });
        close(session as _);
    }
}
