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
        // shortcut: Windows frees an event of each session only about a minute after it is closed, share one
        // session with keep-alive off if checks ever become automatic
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
}
