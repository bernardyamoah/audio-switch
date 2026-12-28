//! The tray icon, the hotkey, and what the window has in common in both designs: the native controls, the
//! keys and clicks, and the brush. How it looks and where it stands is in cards.rs and classic.rs.
use crate::cards::{self, Cards, SHELL_CLASS, shell_proc};
use crate::classic::{self, Classic};
use crate::page::Page;
use crate::settings::{Control, Shortcut, TAKEN, UNSAVED};
use crate::sound::{self, Sound};
use crate::update::{self, Version};
use crate::{Device, Greeting, Icon, List, Place, Row, Segment, Step, greeting, is_inside, segments, solar};
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::os::windows::ffi::OsStrExt;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct2D::Common::*, Direct2D::*, DirectWrite::*, Dwm::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Gdi::*},
    System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::CreateMutexW},
    UI::{Accessibility::*, Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use windows::core::{BSTR, GUID, HSTRING, Owned, PCWSTR, Result, w};

const TRAY_CLASS: PCWSTR = w!("AudioSwitchTray");
const PICKER_CLASS: PCWSTR = w!("AudioSwitchPicker");
const TRAY: u32 = WM_APP + 1;
const OPEN: u32 = WM_APP + 2;
const APPS: u32 = WM_APP + 3;
const ICONS: u32 = WM_APP + 4;
const UPDATE: u32 = WM_APP + 5;
/// Return on the tray icon; the windows crate only has the click.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const EDIT: usize = 1;
const LIST: usize = 2;
/// A control's name, for older screen readers and then for UI Automation, which Narrator uses.
const NAME: [GUID; 2] = [PROPID_ACC_NAME, Name_Property_GUID];

pub struct App {
    window: HWND,
    /// Explorer sends this when it starts again and has lost every tray icon.
    taskbar: u32,
    /// The keys the person chose, if any.
    pub shortcut: Cell<Option<Shortcut>>,
    /// Those that Windows gave us, and under which number. None while another program has them.
    held: Cell<Option<(Shortcut, i32)>>,
    icon: Cell<HICON>,
    light: Cell<bool>,
    /// Whether the apps are being read.
    reading: Cell<bool>,
    /// Whether their icons are.
    reading_icons: Cell<bool>,
    /// How many there were last time.
    apps: Cell<usize>,
    /// From the choice in the menu or on the Settings page until its answer is shown.
    pub checking: Cell<bool>,
    /// Started with --classic, which shows that design without storing it. The tests use it.
    classic: Cell<bool>,
    /// A menu or a message that an answer has to wait for is open.
    busy: Cell<bool>,
}

/// What was read, on its way to the window it is for. That is known by its `closed`.
type Found<T> = Mutex<Option<(Arc<AtomicBool>, T)>>;
static FOUND: Found<Vec<crate::App>> = Mutex::new(None);
/// Each with the key of its app.
static FOUND_ICONS: Found<Vec<(String, Icon)>> = Mutex::new(None);
static FOUND_UPDATE: Found<Option<Version>> = Mutex::new(None);

fn take<T>(found: &Found<T>) -> Option<(Arc<AtomicBool>, T)> {
    found.lock().ok()?.take()
}

thread_local! {
    static APP: Cell<Option<&'static App>> = const { Cell::new(None) };
    static PICKER: RefCell<Option<Rc<Picker>>> = const { RefCell::new(None) };
}

// a copy, so the window can be closed while one of its own messages is handled
pub fn picker() -> Option<Rc<Picker>> {
    PICKER.with_borrow(Clone::clone)
}

pub fn app() -> Option<&'static App> {
    APP.get()
}

fn say(text: &str) {
    ask(text, MB_ICONWARNING);
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Audio Switch"), style | MB_SETFOREGROUND) }
}

/// Whether to start with Windows. None if the question could not be shown; closing it is a no.
fn offer_start(keys: Option<String>) -> Option<bool> {
    let content = HSTRING::from(match keys {
        Some(keys) => format!("Then {keys} works after every restart."),
        None => "Then its icon is there after every restart.".into(),
    });
    let buttons = [(IDYES, w!("Yes")), (IDNO, w!("Not now"))].map(|(id, text)| TASKDIALOG_BUTTON { nButtonID: id.0, pszButtonText: text });
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: w!("Audio Switch"),
        pszMainInstruction: w!("Start Audio Switch with Windows?"),
        pszContent: PCWSTR(content.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        // a Return held too long as the file was opened must not change what starts with Windows
        nDefaultButton: IDNO.0,
        ..Default::default()
    };
    let mut answer = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut answer), None, None) }.ok()?;
    Some(answer == IDYES.0)
}

pub fn run() {
    let quiet = std::env::args_os().any(|a| a == "--hidden");
    unsafe {
        let mutex = CreateMutexW(None, false, w!("Local\\AudioSwitch"));
        let running = mutex.is_err() || GetLastError() == ERROR_ALREADY_EXISTS;
        let _mutex = mutex.map(|m| Owned::new(m));
        if running {
            if !quiet && let Ok(window) = FindWindowW(TRAY_CLASS, None) {
                // only the program just started may hand over the right to come to the front
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(window), OPEN, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        match start() {
            Ok(app) => {
                if !quiet {
                    if !cfg!(feature = "demo") {
                        app.greet();
                    }
                    if IsWindow(Some(app.window)).as_bool() {
                        open(app, false);
                    } else {
                        // quit from the menu meanwhile; again, in case the question took the message for that
                        PostQuitMessage(0);
                    }
                }
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            Err(error) => say(&format!("Audio Switch could not start. {}", error.message())),
        }
        CoUninitialize();
    }
}

fn start() -> Result<&'static App> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let cursor = LoadCursorW(None, IDC_ARROW)?;
        let classes: [(_, unsafe extern "system" fn(_, _, _, _) -> _); 3] =
            [(TRAY_CLASS, tray_proc), (SHELL_CLASS, shell_proc), (PICKER_CLASS, picker_proc)];
        for (name, proc) in classes {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                hCursor: cursor,
                lpszClassName: name,
                ..Default::default()
            });
        }
        // an ordinary window that is never shown: message-only ones do not hear about the taskbar
        let window =
            CreateWindowExW(WS_EX_TOOLWINDOW, TRAY_CLASS, w!("Audio Switch"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None)?;
        let light = is_light(w!("SystemUsesLightTheme"));
        // lives as long as the program
        let shortcut = Shortcut::read(read_number(OWN, SHORTCUT));
        let app: &'static App = Box::leak(Box::new(App {
            window,
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            shortcut: Cell::new(shortcut),
            held: Cell::new(shortcut.filter(|keys| register(window, 1, *keys)).map(|keys| (keys, 1))),
            icon: Cell::new(tray_icon(light)),
            light: Cell::new(light),
            reading: Cell::new(false),
            reading_icons: Cell::new(false),
            apps: Cell::new(0),
            checking: Cell::new(false),
            classic: Cell::new(std::env::args_os().any(|a| a == "--classic")),
            busy: Cell::new(false),
        }));
        APP.set(Some(app));
        app.add_icon();
        if let Some(keys) = shortcut.filter(|_| app.held.get().is_none()) {
            let mut data = app.tray_data(NIF_INFO);
            copy(&mut data.szInfoTitle, "Audio Switch");
            let text = format!("Another program already uses {}. Click the Audio Switch icon here to open it instead.", keys.title());
            copy(&mut data.szInfo, &text);
            data.dwInfoFlags = NIIF_WARNING;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        Ok(app)
    }
}

fn register(window: HWND, id: i32, keys: Shortcut) -> bool {
    unsafe { RegisterHotKey(Some(window), id, HOT_KEY_MODIFIERS(keys.mods) | MOD_NOREPEAT, keys.vk) }.is_ok()
}

fn copy(to: &mut [u16], text: &str) {
    let room = to.len() - 1;
    to.iter_mut().zip(text.encode_utf16().take(room)).for_each(|(to, from)| *to = from);
}

impl App {
    fn tray_data(&self, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: flags,
            uCallbackMessage: TRAY,
            hIcon: self.icon.get(),
            ..Default::default()
        };
        copy(&mut data.szTip, &self.held_keys().map_or("Audio Switch".into(), |keys| format!("Audio Switch ({keys})")));
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        data
    }

    /// The keys that work now, to show in a text.
    pub fn held_keys(&self) -> Option<String> {
        self.held.get().map(|(keys, _)| keys.title())
    }

    /// Takes new keys, or none. The old ones are given back only once Windows has given out the new ones.
    pub fn change_keys(&self, new: Option<Shortcut>) -> std::result::Result<(), String> {
        let old = self.held.get();
        // Windows does not give the same ones out twice, not even to the same program
        if new != old.map(|(keys, _)| keys) {
            let id = if matches!(old, Some((_, 1))) { 2 } else { 1 };
            if let Some(keys) = new
                && !register(self.window, id, keys)
            {
                // beside other keys, which may still work, it has to say which
                return Err(if self.shortcut.get() == new { TAKEN.into() } else { format!("{} is taken", keys.title()) });
            }
            self.held.set(new.map(|keys| (keys, id)));
            if let Some((_, id)) = old {
                let _ = unsafe { UnregisterHotKey(Some(self.window), id) };
            }
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.tray_data(NIF_TIP | NIF_SHOWTIP)) };
        }
        self.shortcut.set(new);
        save_shortcut(new).map_err(|_| UNSAVED.into())
    }

    fn add_icon(&self) {
        let data = self.tray_data(NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    /// Reads the apps for a window. If a read for an earlier window still runs, its end starts this
    /// one, so that stuck ones cannot pile up.
    fn read_apps(&self, picker: &Picker) {
        if !self.reading.replace(true) && !self.read(&FOUND, APPS, &picker.closed, sound::apps) {
            self.reading.set(false);
        }
    }

    /// Reads the icons in the same way, but apart: one file on a slow disk holds up only them.
    fn read_icons(&self, picker: &Picker) {
        let apps = picker.list.borrow().apps.clone();
        if apps.is_empty() || self.reading_icons.replace(true) {
            return;
        }
        let side = pixels(picker.look.icon_size(), picker.dpi) as usize;
        let read = move |closed: &AtomicBool| {
            let open = apps.iter().take_while(|_| !closed.load(Ordering::Relaxed));
            open.filter_map(|app| Some((app.key.clone(), sound::icon(app, side)?))).collect()
        };
        if !self.read(&FOUND_ICONS, ICONS, &picker.closed, read) {
            self.reading_icons.set(false);
        }
    }

    /// Runs on a thread that ends with it, because a slow disk or network can hold it up, and tells the tray
    /// window. False if there can be no thread.
    fn read<T: Send + 'static>(
        &self,
        found: &'static Found<T>,
        message: u32,
        closed: &Arc<AtomicBool>,
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
    ) -> bool {
        let (window, closed) = (self.window.0 as isize, closed.clone());
        let run = move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let result = work(&closed);
            CoUninitialize();
            if let Ok(mut found) = found.lock() {
                *found = Some((closed, result));
            }
            let _ = PostMessageW(Some(HWND(window as _)), message, WPARAM(0), LPARAM(0));
        };
        std::thread::Builder::new().spawn(run).is_ok()
    }

    pub fn is_classic(&self) -> bool {
        self.classic.get() || is_classic()
    }

    /// For the next time the window opens.
    pub fn choose_design(&self, classic: bool) -> Result<()> {
        set_classic(classic)?;
        self.classic.set(false);
        Ok(())
    }

    fn check_for_updates(&self) {
        if !self.checking.replace(true) && !self.read(&FOUND_UPDATE, UPDATE, &Arc::default(), |_| update::newest()) {
            self.tell_update(None);
        }
    }

    /// The same for the Settings page, which shows the answer itself. False if there can be no check.
    pub fn check_for_page(&self, closed: &Arc<AtomicBool>) -> bool {
        // one that the menu or an earlier page began counts too, and its answer may already wait
        if self.checking.replace(true) {
            self.show_answer();
            return true;
        }
        let can = self.read(&FOUND_UPDATE, UPDATE, closed, |_| update::newest());
        self.checking.set(can);
        can
    }

    /// While a menu or message of ours is open, the answer to a check waits for it to close.
    fn hold_answer<T>(&self, show: impl FnOnce() -> T) -> T {
        // a menu can open while a message is
        let outer = self.busy.replace(true);
        let result = show();
        self.busy.set(outer);
        self.show_answer();
        result
    }

    /// After a restart nothing would say why the hotkey is dead, so this asks once. The hotkey opens the
    /// window in front of the question, and the answer to a check for updates waits for it.
    fn greet(&self) {
        match greeting(is_temporary(), starts_with_windows(), turned_off_in_windows(), was_asked()) {
            Greeting::Nothing => {}
            Greeting::Move => self.tell_to_move(),
            Greeting::Ask => {
                let answer = self.hold_answer(|| offer_start(self.held_keys()));
                // to quit is no answer
                if !unsafe { IsWindow(Some(self.window)) }.as_bool() {
                    return;
                }
                match answer {
                    Some(true) => tell_start(choose_start(true)),
                    Some(false) => remember_asked(),
                    None => {}
                }
            }
        }
    }

    fn tell_to_move(&self) {
        let text = "Audio Switch is in a temporary folder, which Windows empties. \
                    Take Audio Switch.exe out of the zip and put it in a folder where it can stay.";
        self.hold_answer(|| ask(text, MB_ICONINFORMATION));
    }

    /// Does nothing if there is none, or if it still has to wait.
    pub fn show_answer(&self) {
        let _ = unsafe { PostMessageW(Some(self.window), UPDATE, WPARAM(0), LPARAM(0)) };
    }

    /// The hotkey still works while this waits for an answer: the window opens in front of it.
    fn tell_update(&self, newest: Option<Version>) {
        self.checking.set(false);
        let own = Version::own();
        self.hold_answer(|| match newest {
            None => say("Could not check for updates. Check your internet connection, then try again."),
            Some(newest) if newest > own => {
                let text = format!("Audio Switch {newest} is available\n\nYou have {own}. Open the download page?");
                // a Return held too long in the window must not open the page
                if ask(&text, MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION) == IDYES {
                    open_download();
                }
            }
            Some(_) => {
                ask(&format!("Audio Switch is up to date. You have {own}."), MB_ICONINFORMATION);
            }
        });
    }

    fn menu(&self, x: i32, y: i32) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let starts = starts_with_windows();
            let open_text = HSTRING::from(self.held.get().map_or("Open".into(), |(keys, _)| format!("Open\t{}", keys.menu())));
            let _ = AppendMenuW(menu, MF_STRING, 1, &open_text);
            let _ = AppendMenuW(menu, MF_STRING, 7, w!("Settings\u{2026}\tCtrl+,"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, if starts { MF_CHECKED } else { MF_STRING }, 2, w!("Start with Windows"));
            let (state, check_text) = if self.checking.get() {
                (MF_GRAYED, w!("Checking for Updates\u{2026}"))
            } else {
                (MF_STRING, w!("Check for Updates\u{2026}"))
            };
            let _ = AppendMenuW(menu, state, 4, check_text);
            if let Ok(designs) = CreatePopupMenu() {
                let classic = self.is_classic();
                for (item, is_on, name) in [(5, !classic, w!("New")), (6, classic, w!("Classic"))] {
                    let _ = AppendMenuW(designs, if is_on { MF_CHECKED } else { MF_STRING }, item, name);
                }
                // it goes away with the menu
                let _ = AppendMenuW(menu, MF_POPUP, designs.0 as usize, w!("Design"));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("Quit"));
            // without the first the menu stays open after a click elsewhere
            let _ = SetForegroundWindow(self.window);
            let picked = self.hold_answer(|| TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, self.window, None).0);
            let _ = DestroyMenu(menu);
            match picked {
                1 => open(self, false),
                7 => open(self, true),
                2 if !starts && is_temporary() => self.tell_to_move(),
                2 => tell_start(choose_start(!starts)),
                3 => drop(DestroyWindow(self.window)),
                4 => self.check_for_updates(),
                5 | 6 if self.choose_design(picked == 6).is_err() => say("Windows did not let Audio Switch save the design."),
                _ => {}
            }
        }
    }
}

pub fn open_download() {
    let page = HSTRING::from(update::PAGE);
    let opened = unsafe { ShellExecuteW(None, w!("open"), &page, None, None, SW_SHOWNORMAL) };
    // the numbers up to 32 are errors
    if opened.0 as usize <= 32 {
        say(&format!("Could not open the download page. It is at {}", update::PAGE));
    }
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Undocumented: Task Manager and Settings keep their own switch here. An odd first byte means off.
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const RUN_NAME: PCWSTR = w!("Audio Switch");

fn start_command() -> Option<Vec<u16>> {
    let path = std::env::current_exe().ok()?;
    let quote = [b'"' as u16];
    Some(quote.into_iter().chain(path.as_os_str().encode_wide()).chain(quote).chain(" --hidden\0".encode_utf16()).collect())
}

/// Only for this very file, so after moving it the tick is off and can be set again.
pub fn starts_with_windows() -> bool {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let read =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    read.is_ok() && start_command().is_some_and(|command| text.starts_with(&command)) && !turned_off_in_windows()
}

/// Opened inside a zip, the file is only a copy in a folder that Windows empties.
pub fn is_temporary() -> bool {
    // the real ones, because the path of that folder is often in the old short form
    let real = |path: std::path::PathBuf| path.canonicalize().unwrap_or(path);
    std::env::current_exe().is_ok_and(|file| is_inside(&real(file).to_string_lossy(), &real(std::env::temp_dir()).to_string_lossy()))
}

fn turned_off_in_windows() -> bool {
    let mut state = [0u8; 64];
    let mut size = state.len() as u32;
    let read = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, APPROVED, RUN_NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as _), Some(&mut size))
    };
    read.is_ok() && state[0] & 1 == 1
}

fn set_start_with_windows(on: bool) -> Result<()> {
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME).ok();
        }
        let command = start_command().ok_or(E_FAIL)?;
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, REG_SZ.0, Some(command.as_ptr() as _), size_of_val(&command[..]) as u32).ok()?;
        match RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, RUN_NAME) {
            ERROR_FILE_NOT_FOUND => Ok(()),
            result => result.ok(),
        }
    }
}

/// What the person chose, which is also the answer to the question about it.
pub fn choose_start(on: bool) -> Result<()> {
    let result = set_start_with_windows(on);
    remember_asked();
    result
}

fn tell_start(result: Result<()>) {
    if result.is_err() {
        say("Windows did not let Audio Switch change whether it starts with Windows.");
    }
}

/// Our own key. It holds that the question about starting with Windows was answered, the older design while
/// that is chosen, and the keys that open the window if they are not the standard ones.
const OWN: PCWSTR = w!("Software\\Audio Switch");
const ASKED: PCWSTR = w!("Asked");
const DESIGN: PCWSTR = w!("Design");
const SHORTCUT: PCWSTR = w!("Shortcut");
const CLASSIC: PCWSTR = w!("Classic");

fn was_asked() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, OWN, ASKED, RRF_RT_REG_DWORD, None, None, None) }.is_ok()
}

/// If this fails, it only asks again.
fn remember_asked() {
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, OWN, ASKED, REG_DWORD.0, Some(&1u32 as *const u32 as _), 4) };
}

/// Anything else means the new design.
fn is_classic() -> bool {
    let mut text = [0u16; 16];
    let mut size = size_of_val(&text) as u32;
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, OWN, DESIGN, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    read.is_ok() && text.starts_with(unsafe { CLASSIC.as_wide() }) && text[unsafe { CLASSIC.as_wide() }.len()] == 0
}

fn set_classic(on: bool) -> Result<()> {
    unsafe {
        if !on {
            return forget(DESIGN);
        }
        let size = (CLASSIC.as_wide().len() as u32 + 1) * 2;
        RegSetKeyValueW(HKEY_CURRENT_USER, OWN, DESIGN, REG_SZ.0, Some(CLASSIC.0 as _), size).ok()
    }
}

fn save_shortcut(keys: Option<Shortcut>) -> Result<()> {
    if keys == Some(Shortcut::STANDARD) {
        return forget(SHORTCUT);
    }
    let number = keys.map_or(0, Shortcut::number);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, OWN, SHORTCUT, REG_DWORD.0, Some(&number as *const u32 as _), 4) }.ok()
}

fn forget(name: PCWSTR) -> Result<()> {
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, OWN, name) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => result.ok(),
    }
}

/// Windows' own animations are off, or every frame would have to go over a network.
pub fn motion_is_off() -> bool {
    let mut on = windows::core::BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut windows::core::BOOL as _), Default::default());
        !on.as_bool() || GetSystemMetrics(SM_REMOTESESSION) != 0
    }
}

fn is_light(name: PCWSTR) -> bool {
    read_number(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), name) != Some(0)
}

fn read_number(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let read =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as _), Some(&mut size)) };
    read.is_ok().then_some(value)
}

unsafe extern "system" fn tray_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(app) = APP.get() else {
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    match message {
        TRAY => match l.0 as u32 & 0xffff {
            NIN_SELECT | NIN_KEYSELECT => open(app, false),
            WM_CONTEXTMENU => app.menu(w.0 as i16 as i32, (w.0 >> 16) as i16 as i32),
            _ => {}
        },
        // the keys it already has are no news to the page that records new ones
        WM_HOTKEY if picker().is_some_and(|picker| picker.stop_recording()) => {}
        OPEN | WM_HOTKEY => open(app, false),
        APPS => {
            if let Some((closed, apps)) = take(&FOUND) {
                app.reading.set(false);
                match picker() {
                    Some(picker) if Arc::ptr_eq(&picker.closed, &closed) => {
                        app.apps.set(apps.len());
                        picker.show_apps(apps);
                        app.read_icons(&picker);
                    }
                    // these were for a window that has closed, and can be out of date
                    Some(picker) => app.read_apps(&picker),
                    None => {}
                }
            }
        }
        ICONS => {
            if let Some((closed, icons)) = take(&FOUND_ICONS) {
                app.reading_icons.set(false);
                match picker() {
                    Some(picker) if Arc::ptr_eq(&picker.closed, &closed) => picker.show_icons(icons),
                    Some(picker) => app.read_icons(&picker),
                    None => {}
                }
            }
        }
        UPDATE if picker().is_some_and(|picker| picker.is_checking()) => {
            if let (Some((_, newest)), Some(picker)) = (take(&FOUND_UPDATE), picker()) {
                app.checking.set(false);
                picker.show_update(newest);
            }
        }
        // would take the focus from what is open, and a key meant for that; it sends this again as it closes
        UPDATE if app.busy.get() || picker().is_some() => {}
        UPDATE => {
            if let Some((closed, newest)) = take(&FOUND_UPDATE) {
                // asked for on a page that has closed since then
                if closed.load(Ordering::Relaxed) { app.checking.set(false) } else { app.tell_update(newest) }
            }
        }
        WM_SETTINGCHANGE => {
            let light = is_light(w!("SystemUsesLightTheme"));
            if app.light.replace(light) != light {
                let old = app.icon.replace(tray_icon(light));
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &app.tray_data(NIF_ICON));
                    let _ = DestroyIcon(old);
                }
            }
        }
        WM_DESTROY => unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &app.tray_data(NOTIFY_ICON_DATA_FLAGS(0)));
            let _ = DestroyIcon(app.icon.get());
            if let Some((_, id)) = app.held.get() {
                let _ = UnregisterHotKey(Some(window), id);
            }
            PostQuitMessage(0);
        },
        _ if message == app.taskbar => app.add_icon(),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

fn open(app: &App, at_settings: bool) {
    if let Some(picker) = picker() {
        if at_settings {
            picker.open_settings();
        }
        let _ = unsafe { SetForegroundWindow(picker.window) };
    } else if let Err(error) = Picker::open(app, at_settings) {
        say(&format!("Audio Switch could not open its window. {}", error.message()));
    }
}

/// What a click in the window is for.
#[derive(Clone, Copy, PartialEq)]
pub enum Press {
    Back,
    Confirm,
    Settings,
    /// Some row of the list.
    Row,
    /// Something on the Settings page.
    Control(Control),
}

/// What a design decides. Everything else is the same in both.
pub trait Look {
    /// More styles for the window and for the list in it.
    fn style(&self) -> (WINDOW_EX_STYLE, WINDOW_STYLE);
    /// Of the search field.
    fn font_size(&self) -> f32;
    /// Of an app's own icon.
    fn icon_size(&self) -> f32;
    /// Whether it is the older design, with a list.
    fn is_list(&self) -> bool {
        false
    }
    /// A window behind the one with the controls.
    fn shell(&self) -> Option<HWND> {
        None
    }
    /// Whether the rows can be seen yet, or are still fading in.
    fn is_seen(&self) -> bool {
        true
    }
    fn created(&self, _: &Picker) {}
    /// Gives the windows the size and place for the rows, and says whether that moves the rows on the screen.
    fn arrange(&self, picker: &Picker) -> bool;
    fn opened(&self, _: &Picker) {}
    fn closed(&self) {}
    fn frame(&self, _: &Picker) {}
    /// Marks the chosen row: at once or by sliding there, and scrolling to it or not.
    fn show_chosen(&self, picker: &Picker, slide: bool, scroll: bool);
    /// What an arrow key does. None leaves it to the search field.
    fn step(&self, key: VIRTUAL_KEY) -> Option<Step>;
    /// What the empty search field says.
    fn hint(&self, picker: &Picker) -> (String, HFONT);
    /// What a click beside the list is for.
    fn press(&self, picker: &Picker, l: LPARAM) -> Option<Press>;
    /// The answer to a message of the window or one of its controls, if the design has its own.
    fn message(&self, picker: &Picker, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
}

/// The window and all it needs, dropped when it closes.
pub struct Picker {
    pub window: HWND,
    pub edit: HWND,
    pub rows: HWND,
    /// Holds the names of the two controls.
    names: Option<IAccPropServices>,
    sound: RefCell<Sound>,
    pub list: RefCell<List>,
    /// The Settings page, while it is in place of the list.
    pub page: RefCell<Option<Page>>,
    pub look: Box<dyn Look>,
    pub paint: Paint,
    pub back: Owned<HBRUSH>,
    pub font: Owned<HFONT>,
    pub dpi: u32,
    /// The part of the screen without the taskbar.
    pub area: RECT,
    /// How many apps there is room for: as many as last time, until this time's are known.
    pub room: Cell<usize>,
    // the pointer may already rest where the window opens; only a moved one picks a row
    pointer: Cell<POINT>,
    /// What the mouse button went down on. A click has to end where it began.
    pub pressed: Cell<Option<Press>>,
    /// An input method shows its text over the empty search field.
    pub composing: Cell<bool>,
    /// Whether the Settings page has hidden the caret. Windows counts how often that was done.
    pub caret_hidden: Cell<bool>,
    /// The space bar that pressed Back is still down, and must not type into the search.
    pub space_down: Cell<bool>,
    /// When Return pressed Back. A quick second one must not choose the highlighted row.
    pub left: Cell<Option<Instant>>,
    /// What went wrong, shown under the rows until the next move.
    pub problem: RefCell<Option<String>>,
    /// When the view last changed, when the rows last moved by themselves, and when the apps came in.
    pub turned: Cell<Option<Instant>>,
    pub grown: Cell<Option<Instant>>,
    pub came: Cell<Option<Instant>>,
    /// Tells the threads that read for this window to stop.
    pub closed: Arc<AtomicBool>,
}

/// Within the time of a double click.
fn is_recent(when: &Cell<Option<Instant>>) -> bool {
    let limit = unsafe { GetDoubleClickTime() } as u128;
    when.get().is_some_and(|when| when.elapsed().as_millis() < limit)
}

impl Picker {
    fn open(app: &App, at_settings: bool) -> Result<()> {
        unsafe {
            let mut sound = Sound::new()?;
            let list = List::new(sound.devices(), Vec::new());
            let mut pointer = POINT::default();
            let _ = GetCursorPos(&mut pointer);
            let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same)?;
            let area = info.rcWork;
            let dark = !is_light(w!("AppsUseLightTheme"));
            // everything that can fail comes before the design, which may bring a window of its own
            let instance = instance()?;
            let colours = if app.is_classic() { classic::colours(dark) } else { cards::colours(dark) };
            let paint = Paint::new(dpi as f32, colours, D2D1_ALPHA_MODE_IGNORE)?;
            let look: Box<dyn Look> =
                if app.is_classic() { Box::new(Classic::new(&paint)?) } else { Box::new(Cards::new(app.window, &paint, &area, dpi)?) };
            let back = Owned::new(CreateSolidBrush(gdi(paint.back())));

            let (extra, list_style) = look.style();
            let children = || -> Result<(HWND, HWND, HWND)> {
                // on the right screen from the start; its size comes with the rows
                let window = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | extra,
                    PICKER_CLASS,
                    w!("Audio Switch"),
                    WS_POPUP | WS_CLIPCHILDREN,
                    area.left,
                    area.top,
                    1,
                    1,
                    Some(app.window),
                    None,
                    Some(instance),
                    None,
                )?;
                let child = |id: usize, class: PCWSTR, style: WINDOW_STYLE| {
                    CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        class,
                        None,
                        WS_CHILD | WS_VISIBLE | style,
                        0,
                        0,
                        0,
                        0,
                        Some(window),
                        Some(HMENU(id as _)),
                        Some(instance),
                        None,
                    )
                    .inspect_err(|_| {
                        let _ = DestroyWindow(window);
                    })
                };
                let edit = child(EDIT, w!("EDIT"), WINDOW_STYLE(ES_AUTOHSCROLL as u32))?;
                let style = LBS_OWNERDRAWVARIABLE | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT;
                let rows = child(LIST, w!("LISTBOX"), list_style | WINDOW_STYLE(style as u32))?;
                Ok((window, edit, rows))
            };
            let (window, edit, rows) = children().inspect_err(|_| {
                if let Some(shell) = look.shell() {
                    let _ = DestroyWindow(shell);
                }
            })?;
            let set = |attribute, value: u32| {
                let _ = DwmSetWindowAttribute(window, attribute, &value as *const u32 as _, 4);
            };
            set(DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            let font = font(look.font_size(), 400, dpi);

            let picker = Rc::new(Picker {
                window,
                edit,
                rows,
                // without it the controls have no names, but still work
                names: CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER).ok(),
                sound: RefCell::new(sound),
                list: RefCell::new(list),
                page: RefCell::new(None),
                look,
                paint,
                back,
                font,
                dpi,
                area,
                room: Cell::new(app.apps.get()),
                pointer: Cell::new(pointer),
                pressed: Cell::new(None),
                composing: Cell::new(false),
                caret_hidden: Cell::new(false),
                space_down: Cell::new(false),
                left: Cell::new(None),
                problem: RefCell::new(None),
                turned: Cell::new(None),
                grown: Cell::new(None),
                came: Cell::new(None),
                closed: Arc::default(),
            });
            PICKER.set(Some(picker.clone()));

            let _ = SetWindowSubclass(edit, Some(child_proc), EDIT, 0);
            let _ = SetWindowSubclass(rows, Some(child_proc), LIST, 0);
            picker.look.created(&picker);
            if at_settings {
                picker.start_settings();
            }
            picker.name_controls();
            picker.fill();
            send(edit, WM_SETFONT, picker.font.0 as usize, 0);
            send(edit, EM_SETLIMITTEXT, 200, 0);
            // so typed text and the hint start at the same place
            send(edit, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
            SetTimer(Some(window), 1, 250, None);

            // drawn while still hidden, so it never flashes empty
            set(DWMWA_CLOAK, 1);
            let _ = ShowWindow(window, SW_SHOWNA);
            picker.redraw_all();
            picker.look.opened(&picker);
            set(DWMWA_CLOAK, 0);
            let _ = SetForegroundWindow(window);
            picker.announce();
            // once for each window: an app started later takes the focus, which closes this one
            app.read_apps(&picker);
            Ok(())
        }
    }

    pub fn close(&self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }

    pub fn name_controls(&self) {
        let Some(names) = &self.names else { return };
        let (search, rows) = match self.list.borrow().app() {
            _ if self.in_settings() => ("Settings".into(), "Settings".into()),
            Some(app) => (format!("Search speakers for {}", app.name), format!("Speakers for {}", app.name)),
            None => ("Search sound devices".into(), "Sound devices".into()),
        };
        for (control, name) in [(self.edit, HSTRING::from(search)), (self.rows, HSTRING::from(rows))] {
            for property in NAME {
                let _ = unsafe { names.SetHwndPropStr(control, OBJID_CLIENT.0 as u32, CHILDID_SELF, property, &name) };
            }
        }
    }

    /// Adds the apps below the devices.
    fn show_apps(&self, apps: Vec<crate::App>) {
        let chosen = self.list.borrow().chosen;
        let top = send(self.rows, LB_GETTOPINDEX, 0, 0);
        self.room.set(apps.len());
        self.list.borrow_mut().change(|list| list.apps = apps);
        let now = Some(Instant::now());
        self.came.set(now);
        self.show_page_apps();
        let moved = self.fill();
        send(self.rows, LB_SETTOPINDEX, top as usize, 0);
        if moved {
            self.grown.set(now);
        }
        if self.list.borrow().chosen != chosen && !self.in_settings() {
            self.announce();
        }
    }

    /// Only paints again: no row changes its text or its place.
    fn show_icons(&self, icons: Vec<(String, Icon)>) {
        let mut list = self.list.borrow_mut();
        for (key, icon) in icons {
            list.apps.iter_mut().filter(|app| app.key == key).for_each(|app| app.icon = Some(icon.clone()));
        }
        drop(list);
        let _ = unsafe { InvalidateRect(Some(self.rows), None, false) };
    }

    /// Whether a click may have been meant for what was there a moment ago, such as the second
    /// half of a double click, or for the program below while the rows cannot be seen yet. An app's
    /// row may itself be what is new there.
    pub fn too_soon(&self, on_app: bool) -> bool {
        !self.look.is_seen() || is_recent(&self.turned) || is_recent(&self.grown) || on_app && is_recent(&self.came)
    }

    /// Puts every row into the native list, and says whether the rows moved for that.
    pub fn fill(&self) -> bool {
        let moved = self.look.arrange(self);
        send(self.rows, WM_SETREDRAW, 0, 0);
        send(self.rows, LB_RESETCONTENT, 0, 0);
        let labels = self.page_labels().unwrap_or_else(|| {
            let list = self.list.borrow();
            (0..list.rows.len()).map(|row| list.label(row).into()).collect()
        });
        for label in &labels {
            send(self.rows, LB_ADDSTRING, 0, label.as_ptr() as isize);
        }
        if self.in_settings() {
            self.show_focus(false)
        } else {
            self.show_chosen(false, true)
        }
        send(self.rows, WM_SETREDRAW, 1, 0);
        let _ = unsafe { InvalidateRect(Some(self.rows), None, true) };
        if moved {
            // at once, because what was drawn before is now in the wrong place
            self.redraw_all();
        }
        moved
    }

    fn redraw_all(&self) {
        let _ = unsafe { RedrawWindow(Some(self.window), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW) };
    }

    fn label(&self, row: usize) -> HSTRING {
        self.list.borrow().label(row).into()
    }

    fn show_chosen(&self, slide: bool, scroll: bool) {
        self.look.show_chosen(self, slide, scroll);
        let _ = unsafe { InvalidateRect(Some(self.window), None, false) };
    }

    // the search field keeps the focus, so a screen reader has to be told
    pub fn announce(&self) {
        if self.in_settings() {
            return self.speak("Settings");
        }
        // with no device to choose, the first row says why
        let chosen = self.list.borrow().chosen.unwrap_or(0);
        self.speak(&self.label(chosen).to_string());
    }

    pub fn speak(&self, text: &str) {
        let text = BSTR::from(text);
        unsafe {
            if UiaClientsAreListening().as_bool()
                && let Ok(provider) = UiaHostProviderFromHwnd(self.edit)
            {
                let _ = UiaRaiseNotificationEvent(
                    &provider,
                    NotificationKind_Other,
                    NotificationProcessing_MostRecent,
                    &text,
                    &BSTR::from("highlight"),
                );
            }
        }
    }

    fn search(&self) {
        let mut text = [0u16; 256];
        let length = unsafe { GetWindowTextW(self.edit, &mut text) } as usize;
        let text = String::from_utf16_lossy(&text[..length]);
        // so already when a change of view has emptied it
        if text == self.list.borrow().search {
            return;
        }
        if self.list.borrow().search.is_empty() != text.is_empty() {
            self.redraw_search();
        }
        self.problem.take();
        self.list.borrow_mut().filter(text);
        self.fill();
        self.announce();
    }

    pub fn redraw_search(&self) {
        let _ = unsafe { InvalidateRect(Some(self.edit), None, true) };
    }

    /// The control's own hint (EM_SETCUEBANNER) stays dark grey in the dark theme, too faint to read.
    fn draw_hint(&self) {
        unsafe {
            if self.composing.get() || GetWindowTextLengthW(self.edit) > 0 {
                return;
            }
            let (hint, font) = self.look.hint(self);
            // the name of an app or of the page is no mere hint
            let with = if font == *self.font && !self.in_settings() { self.paint.soft() } else { self.paint.front() };
            let mut hint: Vec<u16> = hint.encode_utf16().collect();
            let mut place = RECT::default();
            send(self.edit, EM_GETRECT, 0, &mut place as *mut RECT as isize);
            // the caret inverts what is under it, so it must be away while that changes
            let hidden = HideCaret(Some(self.edit)).is_ok();
            let dc = GetDC(Some(self.edit));
            let old = SelectObject(dc, font.into());
            SetTextColor(dc, gdi(with));
            SetBkColor(dc, gdi(self.paint.back()));
            DrawTextW(dc, &mut hint, &mut place, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(dc, old);
            ReleaseDC(Some(self.edit), dc);
            if hidden {
                let _ = ShowCaret(Some(self.edit));
            }
        }
    }

    fn refresh(&self) {
        let Ok(mut sound) = self.sound.try_borrow_mut() else { return };
        let new = sound.devices();
        drop(sound);
        let old = self.list.borrow().devices.clone();
        if new == old {
            return;
        }
        if self.in_settings() {
            // it shows only the names of the speakers
            let before = self.page_labels();
            self.list.borrow_mut().change(|list| list.devices = new);
            if self.page_labels() != before {
                self.fill();
            }
            return;
        }
        if !new.iter().map(|d| &d.id).eq(old.iter().map(|d| &d.id)) {
            let chosen = || {
                let list = self.list.borrow();
                list.chosen.and_then(|row| list.key(row)).map(str::to_owned)
            };
            let before = chosen();
            self.list.borrow_mut().change(|list| list.devices = new);
            self.grown.set(Some(Instant::now()));
            self.fill();
            if chosen() != before {
                self.announce();
            }
            return;
        }
        let mut list = self.list.borrow_mut();
        let changed: Vec<usize> =
            (0..list.rows.len()).filter(|&row| matches!(list.rows[row], Row::Device(n) if new[n] != old[n])).collect();
        list.devices = new;
        drop(list);
        for row in changed {
            self.update(row);
        }
    }

    /// The native list cannot change a row's text, so the row is swapped for a new one.
    fn update(&self, row: usize) {
        let top = send(self.rows, LB_GETTOPINDEX, 0, 0);
        send(self.rows, WM_SETREDRAW, 0, 0);
        send(self.rows, LB_DELETESTRING, row, 0);
        send(self.rows, LB_INSERTSTRING, row, self.label(row).as_ptr() as isize);
        let chosen = self.list.borrow().chosen.unwrap_or(usize::MAX);
        send(self.rows, LB_SETCURSEL, chosen, 0);
        send(self.rows, LB_SETTOPINDEX, top as usize, 0);
        send(self.rows, WM_SETREDRAW, 1, 0);
        let place = self.place(row);
        let _ = unsafe { InvalidateRect(Some(self.rows), Some(&place), false) };
    }

    pub fn place(&self, row: usize) -> RECT {
        let mut place = RECT::default();
        send(self.rows, LB_GETITEMRECT, row, &mut place as *mut RECT as isize);
        place
    }

    /// The row under a point in the list. Windows itself would answer with the nearest one.
    fn row_at(&self, l: LPARAM) -> Option<usize> {
        let (x, y) = point(l);
        let row = send(self.rows, LB_ITEMFROMPOINT, 0, l.0) as usize & 0xffff;
        self.list.borrow().key(row)?;
        unsafe { PtInRect(&self.place(row), POINT { x, y }).as_bool() }.then_some(row)
    }

    /// Whether a click soon after a change counts, and what it is for if it is not on a row.
    fn press_at(&self, l: LPARAM) -> Option<Press> {
        self.look.press(self, l).filter(|press| !self.too_soon(matches!(press, Press::Confirm)))
    }

    fn hover(&self, l: LPARAM) {
        let mut pointer = POINT::default();
        let _ = unsafe { GetCursorPos(&mut pointer) };
        // Windows also reports a move when only the rows moved under it
        if self.pointer.replace(pointer) == pointer {
            return;
        }
        if self.in_settings() {
            return;
        }
        let Some(row) = self.row_at(l) else { return };
        let before = self.list.borrow_mut().chosen.replace(row);
        if before != Some(row) {
            self.problem.take();
            // what is under the pointer stays there
            self.show_chosen(true, false);
        }
    }

    fn step(&self, step: Step) {
        self.problem.take();
        self.list.borrow_mut().step(step);
        self.show_chosen(true, true);
        self.announce();
    }

    /// Whether the key was for the list. While an input method is composing, Windows sends
    /// VK_PROCESSKEY in place of these keys, so they stay with it.
    fn key(&self, key: u16, l: LPARAM) -> bool {
        // bit 30 marks a key that is held down
        let held = l.0 & 1 << 30 != 0;
        let key = VIRTUAL_KEY(key);
        match key {
            VK_LEFT | VK_RIGHT | VK_DOWN | VK_UP => match self.look.step(key) {
                Some(step) => self.step(step),
                None => return false,
            },
            VK_TAB => self.step(if pressed_with(VK_SHIFT) { Step::Previous } else { Step::Next }),
            VK_RETURN if !held && !is_recent(&self.left) => self.confirm(),
            VK_RETURN => {}
            VK_ESCAPE | VK_BACK if self.list.borrow().search.is_empty() && self.list.borrow().picking.is_some() => {
                // a key still held down was for the search it has just emptied
                if !held {
                    self.pick(None);
                }
            }
            VK_ESCAPE if self.list.borrow().search.is_empty() => {
                // the same, or it was for the way back from the settings
                if !held {
                    self.close();
                }
            }
            VK_ESCAPE => {
                let _ = unsafe { SetWindowTextW(self.edit, None) };
            }
            VK_OEM_COMMA if pressed_with(VK_CONTROL) && !pressed_with(VK_MENU) && !pressed_with(VK_SHIFT) => self.open_settings(),
            _ => return false,
        }
        true
    }

    fn confirm(&self) {
        let list = self.list.borrow();
        let (device, view) = match list.current() {
            Some(Row::App(n)) => (None, Some(*n)),
            Some(Row::Device(n)) => (Some(list.devices[*n].clone()), None),
            Some(Row::Default) => (None, None),
            _ => return,
        };
        let app = list.app().cloned();
        drop(list);
        if view.is_some() {
            self.pick(view);
        } else if let Some(app) = app {
            let Some(problem) = self.assign(&app, device) else { return self.close() };
            self.fill();
            self.speak(&problem);
            self.problem.replace(Some(problem));
            let _ = unsafe { InvalidateRect(Some(self.window), None, false) };
        } else if let Some(device) = device {
            self.close();
            if sound::switch(&device.id).is_err() {
                say(&format!("Could not switch to {}. Check that it is still connected, then try again.", device.name));
            }
        }
    }

    /// Gives an app its own speaker, or with none the default, and says what went wrong with that.
    pub fn assign(&self, app: &crate::App, device: Option<Device>) -> Option<String> {
        let (id, name) = device.map_or((None, "Default".into()), |d| (Some(d.id), d.name));
        let failed = sound::assign(app, id.as_deref()).is_err();
        let now = if failed { sound::output(app) } else { Some(id.clone()) };
        let problem = if now.as_ref() == Some(&id) {
            format!("Only part of the sound switched to {name}.")
        } else {
            format!("Could not switch to {name}.")
        };
        if let Some(now) = now {
            self.list.borrow_mut().change(|list| list.apps.iter_mut().filter(|a| a.key == app.key).for_each(|a| a.output = now.clone()));
        }
        failed.then_some(problem)
    }

    /// Goes to the speakers for an app, or with none back to the first view.
    fn pick(&self, app: Option<usize>) {
        self.problem.take();
        self.list.borrow_mut().pick(app);
        self.turned.set(Some(Instant::now()));
        self.name_controls();
        let _ = unsafe { SetWindowTextW(self.edit, None) };
        self.redraw_search();
        self.fill();
        let view = self.list.borrow().app().map(|app| format!("Speaker for {}. {STAYS} ", app.name)).unwrap_or_default();
        let chosen = self.list.borrow().chosen.unwrap_or(0);
        self.speak(&format!("{view}{}", self.label(chosen)));
    }
}

/// Whether a key such as Shift is down along with the one just pressed.
pub fn pressed_with(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Windows moves some sound at once and leaves the rest to the app, and does not say which.
pub const STAYS: &str = "If the sound stays put, restart the app.";

pub fn pixels(length: f32, dpi: u32) -> i32 {
    (length * dpi as f32 / 96.0).round() as i32
}

/// Where a message about the pointer says it is.
pub fn point(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

pub fn instance() -> Result<HINSTANCE> {
    Ok(unsafe { GetModuleHandleW(None)? }.into())
}

pub fn font(size: f32, weight: i32, dpi: u32) -> Owned<HFONT> {
    unsafe {
        Owned::new(CreateFontW(
            -pixels(size, dpi),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        ))
    }
}

pub fn send(window: HWND, message: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(window, message, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}

unsafe extern "system" fn picker_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(picker) = picker() else {
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    let close_soon = || {
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    };
    if let Some(result) = picker.page_message(window, message, w, l).or_else(|| picker.look.message(&picker, window, message, w, l)) {
        return result;
    }
    match message {
        // later, because Windows is still in the middle of changing the active window
        WM_ACTIVATE if w.0 as u32 & 0xffff == WA_INACTIVE => close_soon(),
        WM_ACTIVATE => {
            let _ = unsafe { SetFocus(Some(picker.edit)) };
        }
        // the size changed under it; the next one opens at the right size
        WM_DPICHANGED if w.0 as u32 & 0xffff != picker.dpi => close_soon(),
        WM_DPICHANGED => {}
        WM_TIMER => picker.refresh(),
        // the search field, and the second one while it cannot be typed in
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => unsafe {
            let dc = HDC(w.0 as _);
            SetTextColor(dc, gdi(picker.paint.front()));
            SetBkColor(dc, gdi(picker.paint.back()));
            return LRESULT(picker.back.0 as isize);
        },
        WM_COMMAND if l.0 == picker.edit.0 as isize && (w.0 >> 16) as u32 == EN_CHANGE => picker.search(),
        WM_LBUTTONDOWN => picker.pressed.set(picker.press_at(l)),
        WM_LBUTTONUP => {
            let press = picker.press_at(l);
            if picker.pressed.take() == press {
                match press {
                    Some(Press::Back) if picker.in_settings() => picker.leave_settings(),
                    Some(Press::Back) => picker.pick(None),
                    Some(Press::Confirm) => picker.confirm(),
                    Some(Press::Settings) => picker.open_settings(),
                    _ => {}
                }
            }
        }
        // the names have to go while the controls still exist
        WM_DESTROY => {
            picker.closed.store(true, Ordering::Relaxed);
            for control in [picker.edit, picker.rows] {
                if let Some(names) = &picker.names {
                    let _ = unsafe { names.ClearHwndProps(control, OBJID_CLIENT.0 as u32, CHILDID_SELF, &NAME) };
                }
            }
        }
        WM_NCDESTROY => {
            PICKER.take();
            picker.look.closed();
            if let Some(app) = APP.get() {
                app.show_answer();
            }
            return unsafe { DefWindowProcW(window, message, w, l) };
        }
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

/// Sits in front of the search field and the list.
unsafe extern "system" fn child_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
    if message == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(window, Some(child_proc), id) };
    }
    if let Some(picker) = picker() {
        if let Some(result) = picker.page_message(window, message, w, l).or_else(|| picker.look.message(&picker, window, message, w, l)) {
            return result;
        }
        match (id, message) {
            (EDIT, WM_KEYDOWN) if picker.key(w.0 as u16, l) => return LRESULT(0),
            // the characters of Tab, Return and Esc, which would only beep
            (EDIT, WM_CHAR) if matches!(w.0, 9 | 13 | 27) => return LRESULT(0),
            (EDIT, WM_CHAR) if w.0 == 32 && picker.space_down.get() => return LRESULT(0),
            (EDIT, WM_KEYUP) if w.0 == 32 => picker.space_down.set(false),
            (EDIT, WM_PAINT) => {
                let result = unsafe { DefSubclassProc(window, message, w, l) };
                picker.draw_hint();
                return result;
            }
            (EDIT, WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION) => {
                picker.composing.set(message == WM_IME_STARTCOMPOSITION);
                picker.redraw_search();
            }
            // the control may draw its line again without a WM_PAINT
            (EDIT, WM_SETFOCUS) => {
                picker.redraw_search();
                let result = unsafe { DefSubclassProc(window, message, w, l) };
                picker.hide_caret();
                return result;
            }
            (LIST, WM_MOUSEMOVE) => {
                picker.hover(l);
                return LRESULT(0);
            }
            // the native list would take the focus from the search field
            (LIST, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) => {
                let on_app = picker.row_at(l).is_some_and(|row| picker.list.borrow().is_app(row));
                picker.pressed.set((!picker.too_soon(on_app)).then_some(Press::Row));
                return LRESULT(0);
            }
            (LIST, WM_LBUTTONUP) => {
                if picker.pressed.take() == Some(Press::Row)
                    && let Some(row) = picker.row_at(l)
                    && !picker.too_soon(picker.list.borrow().is_app(row))
                {
                    picker.list.borrow_mut().chosen = Some(row);
                    picker.confirm();
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(window, message, w, l) }
}

/// A colour as 0xRRGGBB, and how solid it is.
pub type Colour = (u32, f32);

/// The three solid ones of a design, as 0xRRGGBB.
pub struct Colours {
    pub dark: bool,
    pub back: u32,
    pub front: u32,
    pub soft: u32,
}

/// What draws the window, in 96ths of an inch.
pub struct Paint {
    factory: ID2D1Factory,
    pub target: ID2D1DCRenderTarget,
    pub brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    pub write: IDWriteFactory,
    pub colours: Colours,
}

fn colour((hex, solid): Colour) -> D2D1_COLOR_F {
    let part = |shift: u32| (hex >> shift & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: solid }
}

/// GDI wants the bytes the other way round.
fn gdi((hex, _): Colour) -> COLORREF {
    COLORREF(hex.swap_bytes() >> 8)
}

// the point type itself is in a crate this one does not depend on, so it comes inside a shape
pub fn at(x: f32, y: f32) -> D2D1_ELLIPSE {
    let mut shape = D2D1_ELLIPSE::default();
    (shape.point.X, shape.point.Y) = (x, y);
    shape
}

fn rounded(x: f32, y: f32, width: f32, height: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + width, bottom: y + height }, radiusX: radius, radiusY: radius }
}

impl Paint {
    fn new(dpi: f32, colours: Colours, alpha: D2D1_ALPHA_MODE) -> Result<Paint> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                // no graphics driver in memory for one small window, and no graphics device to lose
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            })?;
            let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let stroke = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let round = factory.CreateStrokeStyle(&stroke, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Paint { factory, target, brush, round, write, colours })
        }
    }

    /// On one line, in the middle of its height, and with dots where there is no room for the rest.
    pub fn format(&self, size: f32, weight: DWRITE_FONT_WEIGHT) -> Result<IDWriteTextFormat> {
        let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        unsafe {
            let format = self.write.CreateTextFormat(w!("Segoe UI"), None, weight, style, stretch, size, w!("en-us"))?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            Ok(format)
        }
    }

    pub fn back(&self) -> Colour {
        (self.colours.back, 1.0)
    }
    pub fn front(&self) -> Colour {
        (self.colours.front, 1.0)
    }
    pub fn soft(&self) -> Colour {
        (self.colours.soft, 1.0)
    }
    pub fn veil(&self, light: f32, dark: f32) -> Colour {
        if self.colours.dark { (0xffffff, dark) } else { (0, light) }
    }
    pub fn colour(&self, with: Colour) {
        unsafe { self.brush.SetColor(&colour(with)) };
    }

    /// Left, top, width and height of a place given in pixels.
    pub fn lengths(&self, place: &RECT) -> [f32; 4] {
        let (mut dpi, mut same) = (96.0, 96.0);
        unsafe { self.target.GetDpi(&mut dpi, &mut same) };
        [place.left, place.top, place.right - place.left, place.bottom - place.top].map(|v| v as f32 * 96.0 / dpi)
    }

    /// Draws on the background colour, and shows it all at once. The content is drawn as if the place
    /// started at `start`, in pixels, so a part of it can be painted alone.
    pub fn draw(&self, dc: HDC, place: &RECT, start: (i32, i32), content: impl FnOnce()) {
        unsafe {
            // Windows also asks for a paint when nothing shows
            if place.right > place.left && place.bottom > place.top && self.target.BindDC(dc, place).is_ok() {
                self.target.BeginDraw();
                self.move_to(start);
                self.target.Clear(Some(&colour(self.back())));
                content();
                self.move_to((0, 0));
                let _ = self.target.EndDraw(None, None);
            }
        }
    }

    fn move_to(&self, (left, top): (i32, i32)) {
        let [x, y, ..] = self.lengths(&RECT { left, top, ..Default::default() });
        let mut shift = Default::default();
        unsafe {
            self.target.GetTransform(&mut shift);
            (shift.M31, shift.M32) = (-x, -y);
            self.target.SetTransform(&shift);
        }
    }

    /// Draws only what falls inside a place given in pixels.
    pub fn within(&self, place: &RECT, content: impl FnOnce()) {
        let [left, top, width, height] = self.lengths(place);
        let place = D2D_RECT_F { left, top, right: left + width, bottom: top + height };
        unsafe { self.target.PushAxisAlignedClip(&place, D2D1_ANTIALIAS_MODE_ALIASED) };
        content();
        unsafe { self.target.PopAxisAlignedClip() };
    }

    pub fn fill(&self, x: f32, y: f32, width: f32, height: f32, radius: f32, with: Colour) {
        self.colour(with);
        unsafe { self.target.FillRoundedRectangle(&rounded(x, y, width, height, radius), &self.brush) };
    }

    /// A line 2 wide around a place, that far outside of it.
    pub fn outline(&self, place: &Place, far: f32, radius: f32, with: Colour) {
        let Place { x, y, width, height } = *place;
        self.colour(with);
        let shape = rounded(x - far, y - far, width + 2.0 * far, height + 2.0 * far, radius + far);
        unsafe { self.target.DrawRoundedRectangle(&shape, &self.brush, 2.0, None) };
    }

    /// Draws only what falls inside a place with round corners.
    pub fn within_round(&self, x: f32, y: f32, width: f32, height: f32, radius: f32, content: impl FnOnce()) {
        unsafe {
            let shape = rounded(x, y, width, height, radius);
            let Ok(mask) = self.factory.CreateRoundedRectangleGeometry(&shape) else { return };
            let Ok(layer) = self.target.CreateLayer(None) else { return };
            let mut about = D2D1_LAYER_PARAMETERS {
                contentBounds: shape.rect,
                geometricMask: ManuallyDrop::new(Some(mask.into())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                opacity: 1.0,
                ..Default::default()
            };
            // the default would make the mask nothing; its type is in a crate this one does not depend on
            (about.maskTransform.M11, about.maskTransform.M22) = (1.0, 1.0);
            self.target.PushLayer(&about, &layer);
            content();
            self.target.PopLayer();
            ManuallyDrop::drop(&mut about.geometricMask);
        }
    }

    /// How wide a text is on one line.
    pub fn width(&self, text: &str, format: &IDWriteTextFormat) -> f32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = DWRITE_TEXT_METRICS::default();
        let measured =
            unsafe { self.write.CreateTextLayout(&text, format, 10_000.0, 100.0).and_then(|layout| layout.GetMetrics(&mut size)) };
        if measured.is_ok() { size.widthIncludingTrailingWhitespace } else { 0.0 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, text: &str, format: &IDWriteTextFormat, with: Colour, x: f32, y: f32, width: f32, height: f32) {
        let text: Vec<u16> = text.encode_utf16().collect();
        let place = D2D_RECT_F { left: x, top: y, right: x + width.max(0.0), bottom: y + height };
        unsafe {
            self.brush.SetColor(&colour(with));
            self.target.DrawText(&text, format, &place, &self.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Draws a program's icon around a point, pixel for pixel so it stays sharp. The bitmap is made
    /// anew each time: it is tiny, and so there is none to lose with the target or to keep.
    pub fn picture(&self, icon: &Icon, x: f32, y: f32) -> bool {
        unsafe {
            let (mut dpi, mut same) = (96.0, 96.0);
            self.target.GetDpi(&mut dpi, &mut same);
            let side = icon.side as u32;
            let about = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: dpi,
                dpiY: dpi,
            };
            let pixels = icon.pixels.as_ptr() as _;
            let Ok(bitmap) = self.target.CreateBitmap(D2D_SIZE_U { width: side, height: side }, Some(pixels), side * 4, &about) else {
                return false;
            };
            let start = |middle: f32| (middle * dpi / 96.0 - side as f32 / 2.0).round() * 96.0 / dpi;
            let (left, top, length) = (start(x), start(y), side as f32 * 96.0 / dpi);
            let place = D2D_RECT_F { left, top, right: left + length, bottom: top + length };
            self.target.DrawBitmap(&bitmap, Some(&place), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            true
        }
    }

    /// An icon's lines on a 24 by 24 grid, the second one paler.
    pub fn icon(&self, icon: &str, x: f32, y: f32, size: f32, with: Colour) {
        let scale = size / 24.0;
        // a small one would be too faint with the thin line
        let wide = if size < 20.0 { 1.9 } else { 1.5 };
        for (line, solid) in icon.split('|').zip([1.0, 0.5]) {
            if let Ok(shape) = self.shape(line, x, y, scale) {
                self.colour((with.0, with.1 * solid));
                unsafe { self.target.DrawGeometry(&shape, &self.brush, wide * scale, &self.round) };
            }
        }
    }

    /// Fills the lines of a shape, made so many times as large.
    pub fn solid(&self, line: &str, x: f32, y: f32, scale: f32, with: Colour) {
        if let Ok(shape) = self.shape(line, x, y, scale) {
            self.colour(with);
            unsafe { self.target.FillGeometry(&shape, &self.brush, None) };
        }
    }

    fn shape(&self, line: &str, x: f32, y: f32, scale: f32) -> Result<ID2D1PathGeometry> {
        let point = |a: f32, b: f32| at(x + a * scale, y + b * scale).point;
        unsafe {
            let shape = self.factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            let mut drawing = false;
            for segment in segments(line) {
                match segment {
                    Segment::Move(a, b) => {
                        if drawing {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(point(a, b), D2D1_FIGURE_BEGIN_FILLED);
                        drawing = true;
                    }
                    Segment::Line(a, b) => sink.AddLine(point(a, b)),
                    Segment::Curve([a, b, c, d, e, f]) => {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: point(a, b), point2: point(c, d), point3: point(e, f) })
                    }
                    Segment::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        drawing = false;
                    }
                }
            }
            if drawing {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(shape)
        }
    }
}

/// The speaker icon, dark on a light taskbar and light on a dark one.
fn tray_icon(light: bool) -> HICON {
    let draw = || -> Result<HICON> {
        unsafe {
            let size = GetSystemMetrics(SM_CXSMICON);
            let paint = Paint::new(96.0, cards::colours(!light), D2D1_ALPHA_MODE_PREMULTIPLIED)?;
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (size, -size);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
            let mut bits = std::ptr::null_mut();
            let picture = Owned::new(CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?);
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, (*picture).into());
            let drawn = paint.target.BindDC(dc, &RECT { left: 0, top: 0, right: size, bottom: size }).and_then(|()| {
                paint.target.BeginDraw();
                paint.target.Clear(None);
                paint.icon(solar::SPEAKER, 0.0, 0.0, size as f32, paint.front());
                paint.target.EndDraw(None, None)
            });
            let _ = GdiFlush();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            drawn?;
            // an icon wants its full colour beside the transparency, not mixed with it
            for pixel in std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize) {
                *pixel = *pixel & 0xff00_0000 | paint.front().0;
            }
            // rows of the mask are padded to 16 bits; the transparency above is what counts
            let blank = vec![0u8; ((size + 15) / 16 * 2 * size) as usize];
            let mask = Owned::new(CreateBitmap(size, size, 1, 1, Some(blank.as_ptr() as _)));
            CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: *mask, hbmColor: *picture, ..Default::default() })
        }
    };
    draw().or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION) }).unwrap_or_default()
}
