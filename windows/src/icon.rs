//! A program's own icon, as pixels. Only its picture is read; nothing of the program runs.
use crate::{Icon, is_mixed, mix};
use std::ffi::c_void;
use windows::Win32::{
    Foundation::{S_OK, SIZE},
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use windows::core::{HSTRING, Interface, Owned, Result};

/// The sizes most icons come in. Windows shrinks badly, so it is asked for one of these.
const SIZES: [usize; 3] = [32, 48, 256];

fn ask(side: usize) -> usize {
    SIZES.into_iter().find(|&size| size >= side).unwrap_or(256)
}

/// None if the file has no icon; Windows does not put its blank one in its place here.
pub fn of_file(path: &str, side: usize) -> Option<Icon> {
    unsafe {
        let mut found = HICON::default();
        // S_FALSE stands for a file without one
        if SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut found), None, ask(side) as u32) != S_OK {
            return None;
        }
        let found = Owned::new(found);
        let mut parts = ICONINFO::default();
        GetIconInfo(*found, &mut parts).ok()?;
        let (picture, mask) = (Owned::new(parts.hbmColor), Owned::new(parts.hbmMask));
        let (size, mut pixels) = read(*picture)?;
        if pixels.iter().all(|pixel| pixel >> 24 == 0) {
            // an old one, whose mask is black where the picture shows
            let (_, mask) = read(*mask)?;
            pixels.iter_mut().zip(mask).for_each(|(pixel, mask)| *pixel |= if mask & 0xff_ffff == 0 { 0xff00_0000 } else { 0 });
        }
        mix(&mut pixels);
        Icon::new(&pixels, size, side)
    }
}

/// An app from the Store, which has its name and icon in Windows' list of apps and not in its file.
pub fn in_store<T: Interface>(id: &str) -> Result<T> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None) }
}

/// shortcut: a blank icon Windows puts in place of a missing one is not told apart, until it says so.
pub fn of_store(id: &str, side: usize) -> Option<Icon> {
    unsafe {
        let item: IShellItemImageFactory = in_store(id).ok()?;
        let size = ask(side) as i32;
        let picture = Owned::new(item.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?);
        let (size, mut pixels) = read(*picture)?;
        // it seems to come mixed, but Windows does not promise that
        if !is_mixed(&pixels) {
            mix(&mut pixels);
        }
        Icon::new(&pixels, size, side)
    }
}

/// The side of a square picture and its pixels, from the top left.
unsafe fn read(picture: HBITMAP) -> Option<(usize, Vec<u32>)> {
    unsafe {
        let mut about = BITMAP::default();
        GetObjectW(picture.into(), size_of::<BITMAP>() as i32, Some(&mut about as *mut BITMAP as *mut c_void));
        let side = about.bmWidth;
        if side <= 0 || side > 256 || side != about.bmHeight {
            return None;
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (side, -side);
        (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
        let mut pixels = vec![0u32; (side * side) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, picture, 0, side as u32, Some(pixels.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (lines == side).then_some((side as usize, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount};

    /// The Settings app, which is on every Windows and comes the way Store apps do.
    const SETTINGS: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

    fn explorer() -> String {
        format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap())
    }

    #[test]
    fn finds_the_icon_of_a_program() {
        for side in [24, 30, 36, 48, 60] {
            let icon = of_file(&explorer(), side).expect("Explorer has an icon");
            assert_eq!((icon.side, icon.pixels.len()), (side, side * side));
            assert!(icon.pixels.iter().any(|pixel| pixel >> 24 == 255) && icon.pixels.iter().any(|pixel| pixel >> 24 == 0));
            assert!(icon.pixels.iter().any(|pixel| *pixel != icon.pixels[side * side / 2]));
        }
    }

    #[test]
    fn a_missing_file_or_icon_gives_none() {
        assert_eq!(of_file(r"C:\no such folder\nothing.exe", 24), None);
        // this test has no icon in it, for which Windows itself shows a blank window
        assert_eq!(of_file(&std::env::current_exe().unwrap().to_string_lossy(), 24), None);
        assert_eq!(of_store("no.such.app_0000000000000!App", 24), None);
    }

    #[test]
    fn leaves_nothing_behind() {
        let held = || unsafe {
            let process = GetCurrentProcess();
            let mut handles = 0;
            GetProcessHandleCount(process, &mut handles).unwrap();
            [GetGuiResources(process, GR_GDIOBJECTS), GetGuiResources(process, GR_USEROBJECTS), handles]
        };
        // each round on a thread that ends with it, as in the app
        let round = || {
            let read = || unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
                let found = [of_file(&explorer(), 24), of_file("nothing.exe", 24), of_store(SETTINGS, 24)].map(|icon| icon.is_some());
                CoUninitialize();
                found
            };
            std::thread::spawn(read).join().unwrap()
        };
        // Windows opens some for itself the first times
        for _ in 0..10 {
            assert_eq!(round(), [true, false, true], "Explorer and Settings have an icon, a missing file has none");
        }
        let before = held();
        for _ in 0..100 {
            round();
        }
        let after = held();
        println!("drawing objects, window objects and handles before and after 100 rounds: {before:?}, {after:?}");
        assert!(before.iter().zip(after).all(|(before, after)| after < before + 20), "reading icons leaks");
    }
}
