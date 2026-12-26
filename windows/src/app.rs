//! The tray icon, the hotkey and the window. Laid out like Sources/Picker.swift on the Mac.
use crate::sound::{self, Sound};
use crate::update::{self, Version};
use crate::{Icon, List, RETURN, Row, Segment, Side, segments, solar};
use std::cell::{Cell, RefCell};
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

// all in 96ths of an inch, as on the Mac
const WIDTH: f32 = 640.0;
const SEARCH: f32 = 56.0;
const ROW: f32 = 40.0;
const HEADING: f32 = 30.0;
const EDGE: f32 = 8.0;
const BAR: f32 = 40.0;
/// An app's own icon. At twice the size that is 48, which most icons have.
const ICON: f32 = 24.0;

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

struct App {
    window: HWND,
    /// Explorer sends this when it starts again and has lost every tray icon.
    taskbar: u32,
    hotkey: bool,
    icon: Cell<HICON>,
    light: Cell<bool>,
    /// Whether the apps are being read.
    reading: Cell<bool>,
    /// Whether their icons are.
    reading_icons: Cell<bool>,
    /// How many there were last time.
    apps: Cell<usize>,
    /// From the choice in the menu until its answer is shown.
    checking: Cell<bool>,
    /// A menu or a message that an answer has to wait for is open.
    busy: Cell<bool>,
}

/// What was read, on its way to the window it is for. That is known by its `closed`.
type Found<T> = Mutex<Option<(Arc<AtomicBool>, T)>>;
static FOUND: Found<Vec<crate::App>> = Mutex::new(None);
/// Each with the key of its app.
static FOUND_ICONS: Found<Vec<(String, Icon)>> = Mutex::new(None);
static FOUND_UPDATE: Found<Option<Version>> = Mutex::new(None);

thread_local! {
    static APP: Cell<Option<&'static App>> = const { Cell::new(None) };
    static PICKER: RefCell<Option<Rc<Picker>>> = const { RefCell::new(None) };
}

// a copy, so the window can be closed while one of its own messages is handled
fn picker() -> Option<Rc<Picker>> {
    PICKER.with_borrow(Clone::clone)
}

fn say(text: &str) {
    ask(text, MB_ICONWARNING);
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Audio Switch"), style | MB_SETFOREGROUND) }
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
                    open(app);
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
        for (name, proc) in [(TRAY_CLASS, tray_proc as unsafe extern "system" fn(_, _, _, _) -> _), (PICKER_CLASS, picker_proc)] {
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
        let app: &'static App = Box::leak(Box::new(App {
            window,
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            hotkey: RegisterHotKey(Some(window), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'O' as u32).is_ok(),
            icon: Cell::new(tray_icon(light)),
            light: Cell::new(light),
            reading: Cell::new(false),
            reading_icons: Cell::new(false),
            apps: Cell::new(0),
            checking: Cell::new(false),
            busy: Cell::new(false),
        }));
        APP.set(Some(app));
        app.add_icon();
        if !app.hotkey {
            let mut data = app.tray_data(NIF_INFO);
            copy(&mut data.szInfoTitle, "Audio Switch");
            copy(&mut data.szInfo, "Another program already uses Ctrl + Alt + O. Click the Audio Switch icon here to open it instead.");
            data.dwInfoFlags = NIIF_WARNING;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        Ok(app)
    }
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
        copy(&mut data.szTip, "Audio Switch");
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        data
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
        let side = pixels(ICON, picker.dpi) as usize;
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

    fn check_for_updates(&self) {
        if !self.checking.replace(true) && !self.read(&FOUND_UPDATE, UPDATE, &Arc::default(), |_| update::newest()) {
            self.tell_update(None);
        }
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

    /// Does nothing if there is none, or if it still has to wait.
    fn show_answer(&self) {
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
                    let page = HSTRING::from(update::PAGE);
                    let opened = unsafe { ShellExecuteW(None, w!("open"), &page, None, None, SW_SHOWNORMAL) };
                    // the numbers up to 32 are errors
                    if opened.0 as usize <= 32 {
                        say(&format!("Could not open the download page. It is at {}", update::PAGE));
                    }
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
            let open_text = if self.hotkey { w!("Open\tCtrl+Alt+O") } else { w!("Open") };
            let _ = AppendMenuW(menu, MF_STRING, 1, open_text);
            let _ = AppendMenuW(menu, if starts { MF_CHECKED } else { MF_STRING }, 2, w!("Start with Windows"));
            let (state, check_text) = if self.checking.get() {
                (MF_GRAYED, w!("Checking for Updates\u{2026}"))
            } else {
                (MF_STRING, w!("Check for Updates\u{2026}"))
            };
            let _ = AppendMenuW(menu, state, 4, check_text);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("Quit"));
            // without the first the menu stays open after a click elsewhere
            let _ = SetForegroundWindow(self.window);
            let picked = self.hold_answer(|| TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, self.window, None).0);
            let _ = DestroyMenu(menu);
            match picked {
                1 => open(self),
                2 if set_start_with_windows(!starts).is_err() => {
                    say("Windows did not let Audio Switch change whether it starts with Windows.")
                }
                3 => drop(DestroyWindow(self.window)),
                4 => self.check_for_updates(),
                _ => {}
            }
        }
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
fn starts_with_windows() -> bool {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let read =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    read.is_ok() && start_command().is_some_and(|command| text.starts_with(&command)) && !turned_off_in_windows()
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

fn is_light(name: PCWSTR) -> bool {
    let (mut value, mut size) = (1u32, 4u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let read =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as _), Some(&mut size)) };
    read.is_err() || value != 0
}

unsafe extern "system" fn tray_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(app) = APP.get() else {
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    match message {
        TRAY => match l.0 as u32 & 0xffff {
            NIN_SELECT | NIN_KEYSELECT => open(app),
            WM_CONTEXTMENU => app.menu(w.0 as i16 as i32, (w.0 >> 16) as i16 as i32),
            _ => {}
        },
        OPEN | WM_HOTKEY => open(app),
        APPS => {
            let found = FOUND.lock().ok().and_then(|mut found| found.take());
            if let Some((closed, apps)) = found {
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
            let found = FOUND_ICONS.lock().ok().and_then(|mut found| found.take());
            if let Some((closed, icons)) = found {
                app.reading_icons.set(false);
                match picker() {
                    Some(picker) if Arc::ptr_eq(&picker.closed, &closed) => picker.show_icons(icons),
                    Some(picker) => app.read_icons(&picker),
                    None => {}
                }
            }
        }
        // would take the focus from what is open, and a key meant for that; it sends this again as it closes
        UPDATE if app.busy.get() || picker().is_some() => {}
        UPDATE => {
            let found = FOUND_UPDATE.lock().ok().and_then(|mut found| found.take());
            if let Some((_, newest)) = found {
                app.tell_update(newest);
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
            if app.hotkey {
                let _ = UnregisterHotKey(Some(window), 1);
            }
            PostQuitMessage(0);
        },
        _ if message == app.taskbar => app.add_icon(),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

fn open(app: &App) {
    if let Some(picker) = picker() {
        let _ = unsafe { SetForegroundWindow(picker.window) };
    } else if let Err(error) = Picker::open(app) {
        say(&format!("Audio Switch could not open its window. {}", error.message()));
    }
}

/// The window and all it needs, dropped when it closes.
struct Picker {
    window: HWND,
    edit: HWND,
    rows: HWND,
    /// Holds the names of the two controls.
    names: Option<IAccPropServices>,
    sound: RefCell<Sound>,
    list: RefCell<List>,
    paint: Paint,
    back: Owned<HBRUSH>,
    font: Owned<HFONT>,
    dpi: u32,
    /// The most the window can be high.
    limit: i32,
    hotkey: bool,
    /// Windows 10 gives the window no edge of its own.
    edged: bool,
    // the pointer may already rest where the window opens; only a moved one picks a row
    pointer: Cell<POINT>,
    pressed: Cell<bool>,
    /// An input method shows its text over the empty search field.
    composing: Cell<bool>,
    action_left: Cell<f32>,
    /// What went wrong, shown in the bar until the next move.
    problem: RefCell<Option<String>>,
    /// When the view last changed, and when the apps came in.
    turned: Cell<Option<Instant>>,
    grown: Cell<Option<Instant>>,
    /// Tells the threads that read for this window to stop.
    closed: Arc<AtomicBool>,
}

impl Picker {
    fn open(app: &App) -> Result<()> {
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
            let px = |v: f32| pixels(v, dpi);
            let area = info.rcWork;
            let limit = px(560.0).min((area.bottom - area.top) * 8 / 10);
            // room for as many apps as last time, so the window seldom has to grow
            let height = window_height(&list, app.apps.get(), dpi).min(limit);
            let width = px(WIDTH).min(area.right - area.left);
            let (x, y) = ((area.left + area.right - width) / 2, area.top + (area.bottom - area.top) / 5);

            let dark = !is_light(w!("AppsUseLightTheme"));
            let paint = Paint::new(dpi as f32, dark, D2D1_ALPHA_MODE_IGNORE)?;
            let back = Owned::new(CreateSolidBrush(gdi(paint.back())));
            let font = Owned::new(CreateFontW(
                -px(17.0),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            ));

            let instance = GetModuleHandleW(None)?.into();
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PICKER_CLASS,
                w!("Audio Switch"),
                WS_POPUP | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                Some(app.window),
                None,
                Some(instance),
                None,
            )?;
            let child = |id: usize, class: PCWSTR, text: PCWSTR, style: i32, x: i32, y: i32, width: i32, height: i32| {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class,
                    text,
                    WS_CHILD | WINDOW_STYLE(style as u32),
                    x,
                    y,
                    width,
                    height,
                    Some(window),
                    Some(HMENU(id as _)),
                    Some(instance),
                    None,
                )
            };
            let visible = WS_VISIBLE.0 as i32;
            let (top, edge) = (px(SEARCH + 1.0 + EDGE), px(EDGE));
            let children = || -> Result<(HWND, HWND)> {
                let edit =
                    child(EDIT, w!("EDIT"), PCWSTR::null(), visible | ES_AUTOHSCROLL, px(18.0), px(16.0), width - 2 * px(18.0), px(24.0))?;
                let style = visible | WS_VSCROLL.0 as i32 | LBS_OWNERDRAWVARIABLE | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT;
                let rows = child(LIST, w!("LISTBOX"), PCWSTR::null(), style, edge, top, width - 2 * edge, height - top - edge - px(BAR))?;
                Ok((edit, rows))
            };
            let (edit, rows) = match children() {
                Ok(children) => children,
                Err(error) => {
                    let _ = DestroyWindow(window);
                    return Err(error);
                }
            };
            let set = |attribute, value: u32| DwmSetWindowAttribute(window, attribute, &value as *const u32 as _, 4);
            let _ = set(DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            let _ = set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
            let edged = set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32).is_err();

            let picker = Rc::new(Picker {
                window,
                edit,
                rows,
                // without it the controls have no names, but still work
                names: CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER).ok(),
                sound: RefCell::new(sound),
                list: RefCell::new(list),
                paint,
                back,
                font,
                dpi,
                limit,
                hotkey: app.hotkey,
                edged,
                pointer: Cell::new(pointer),
                pressed: Cell::new(false),
                composing: Cell::new(false),
                action_left: Cell::new(f32::MAX),
                problem: RefCell::new(None),
                turned: Cell::new(None),
                grown: Cell::new(None),
                closed: Arc::default(),
            });
            PICKER.set(Some(picker.clone()));

            picker.name_controls();
            send(edit, WM_SETFONT, picker.font.0 as usize, 0);
            send(edit, EM_SETLIMITTEXT, 200, 0);
            // so typed text and the hint start at the same place
            send(edit, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
            if dark {
                let _ = SetWindowTheme(rows, w!("DarkMode_Explorer"), None);
            }
            let _ = SetWindowSubclass(edit, Some(child_proc), EDIT, 0);
            let _ = SetWindowSubclass(rows, Some(child_proc), LIST, 0);
            picker.fill();
            SetTimer(Some(window), 1, 250, None);

            // drawn while still hidden, so it never flashes empty
            let _ = set(DWMWA_CLOAK, 1);
            let _ = ShowWindow(window, SW_SHOWNA);
            let _ = RedrawWindow(Some(window), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
            let _ = set(DWMWA_CLOAK, 0);
            let _ = SetForegroundWindow(window);
            picker.announce();
            // once for each window: an app started later takes the focus, which closes this one
            app.read_apps(&picker);
            Ok(())
        }
    }

    fn close(&self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }

    fn name_controls(&self) {
        let Some(names) = &self.names else { return };
        let (search, rows) = match self.list.borrow().app() {
            Some(app) => (format!("Search speakers for {}", app.name), format!("Speakers for {}", app.name)),
            None => ("Search sound devices".into(), "Sound devices".into()),
        };
        for (control, name) in [(self.edit, HSTRING::from(search)), (self.rows, HSTRING::from(rows))] {
            for property in NAME {
                let _ = unsafe { names.SetHwndPropStr(control, OBJID_CLIENT.0 as u32, CHILDID_SELF, property, &name) };
            }
        }
    }

    /// Adds the apps below the devices. The window grows downwards, so only its bar moves.
    fn show_apps(&self, apps: Vec<crate::App>) {
        let chosen = self.list.borrow().chosen;
        let top = send(self.rows, LB_GETTOPINDEX, 0, 0);
        self.list.borrow_mut().change(|list| list.apps = apps);
        let height = {
            let list = self.list.borrow();
            window_height(&list, list.apps.len(), self.dpi).min(self.limit)
        };
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(self.window, &mut client);
            let edge = pixels(EDGE, self.dpi);
            let rows = height - pixels(SEARCH + 1.0 + EDGE, self.dpi) - edge - pixels(BAR, self.dpi);
            for (window, width, height) in [(self.window, client.right, height), (self.rows, client.right - 2 * edge, rows)] {
                let _ = SetWindowPos(window, None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        self.grown.set(Some(Instant::now()));
        self.fill();
        send(self.rows, LB_SETTOPINDEX, top as usize, 0);
        if self.list.borrow().chosen != chosen {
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
    /// half of a double click. What the apps moved are only they themselves and the bar.
    fn too_soon(&self, moved: bool) -> bool {
        let limit = unsafe { GetDoubleClickTime() } as u128;
        let recent = |when: &Cell<Option<Instant>>| when.get().is_some_and(|when| when.elapsed().as_millis() < limit);
        recent(&self.turned) || moved && recent(&self.grown)
    }

    /// Puts every row into the native list.
    fn fill(&self) {
        send(self.rows, WM_SETREDRAW, 0, 0);
        send(self.rows, LB_RESETCONTENT, 0, 0);
        let count = self.list.borrow().rows.len();
        for row in 0..count {
            send(self.rows, LB_ADDSTRING, 0, self.label(row).as_ptr() as isize);
        }
        self.show_chosen();
        send(self.rows, WM_SETREDRAW, 1, 0);
        let _ = unsafe { InvalidateRect(Some(self.rows), None, true) };
    }

    fn label(&self, row: usize) -> HSTRING {
        self.list.borrow().label(row).into()
    }

    fn show_chosen(&self) {
        // the highest number takes the highlight away
        let chosen = self.list.borrow().chosen.unwrap_or(usize::MAX);
        send(self.rows, LB_SETCURSEL, chosen, 0);
        // the first one brings its heading along
        if chosen == 1 {
            send(self.rows, LB_SETTOPINDEX, 0, 0);
        }
        let _ = unsafe { InvalidateRect(Some(self.window), None, false) };
    }

    // the search field keeps the focus, so a screen reader has to be told
    fn announce(&self) {
        // with no device to choose, the first row says why
        let chosen = self.list.borrow().chosen.unwrap_or(0);
        self.speak(&self.label(chosen).to_string());
    }

    fn speak(&self, text: &str) {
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

    fn redraw_search(&self) {
        let _ = unsafe { InvalidateRect(Some(self.edit), None, true) };
    }

    /// The control's own hint (EM_SETCUEBANNER) stays dark grey in the dark theme, too faint to read.
    fn draw_hint(&self) {
        unsafe {
            if self.composing.get() || GetWindowTextLengthW(self.edit) > 0 {
                return;
            }
            let speakers = self.list.borrow().picking.is_some();
            let hint = if speakers { w!("Search speakers\u{2026}") } else { w!("Search sound devices\u{2026}") };
            let mut place = RECT::default();
            send(self.edit, EM_GETRECT, 0, &mut place as *mut RECT as isize);
            // the caret inverts what is under it, so it must be away while that changes
            let hidden = HideCaret(Some(self.edit)).is_ok();
            let dc = GetDC(Some(self.edit));
            let old = SelectObject(dc, (*self.font).into());
            SetTextColor(dc, gdi(self.paint.soft()));
            SetBkColor(dc, gdi(self.paint.back()));
            let _ = TextOutW(dc, place.left, place.top, hint.as_wide());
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
        if !new.iter().map(|d| &d.id).eq(old.iter().map(|d| &d.id)) {
            let chosen = || {
                let list = self.list.borrow();
                list.chosen.and_then(|row| list.key(row)).map(str::to_owned)
            };
            let before = chosen();
            self.list.borrow_mut().change(|list| list.devices = new);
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

    fn place(&self, row: usize) -> RECT {
        let mut place = RECT::default();
        send(self.rows, LB_GETITEMRECT, row, &mut place as *mut RECT as isize);
        place
    }

    /// The device under a point in the list. Windows itself would answer with the nearest row.
    fn row_at(&self, l: LPARAM) -> Option<usize> {
        let point = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
        let row = send(self.rows, LB_ITEMFROMPOINT, 0, l.0) as usize & 0xffff;
        self.list.borrow().key(row)?;
        unsafe { PtInRect(&self.place(row), point).as_bool() }.then_some(row)
    }

    fn is_app(&self, row: usize) -> bool {
        matches!(self.list.borrow().rows.get(row), Some(Row::App(_)))
    }

    fn hover(&self, l: LPARAM) {
        let mut pointer = POINT::default();
        let _ = unsafe { GetCursorPos(&mut pointer) };
        // Windows also reports a move when only the rows moved under it
        if self.pointer.replace(pointer) == pointer {
            return;
        }
        let Some(row) = self.row_at(l) else { return };
        let before = self.list.borrow_mut().chosen.replace(row);
        if before != Some(row) {
            self.problem.take();
            self.show_chosen();
        }
    }

    fn step(&self, down: bool) {
        self.problem.take();
        self.list.borrow_mut().step(down);
        self.show_chosen();
        self.announce();
    }

    /// Whether the key was for the list. While an input method is composing, Windows sends
    /// VK_PROCESSKEY in place of these keys, so they stay with it.
    fn key(&self, key: u16, l: LPARAM) -> bool {
        // bit 30 marks a key that is held down
        let held = l.0 & 1 << 30 != 0;
        match VIRTUAL_KEY(key) {
            VK_DOWN => self.step(true),
            VK_UP => self.step(false),
            VK_TAB => self.step(unsafe { GetKeyState(VK_SHIFT.0 as i32) } >= 0),
            VK_RETURN if !held => self.confirm(),
            VK_RETURN => {}
            VK_ESCAPE | VK_BACK if self.list.borrow().search.is_empty() && self.list.borrow().picking.is_some() => {
                // a key still held down was for the search it has just emptied
                if !held {
                    self.pick(None);
                }
            }
            VK_ESCAPE if self.list.borrow().search.is_empty() => self.close(),
            VK_ESCAPE => {
                let _ = unsafe { SetWindowTextW(self.edit, None) };
            }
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
            let result = sound::assign(&app, device.as_ref().map(|d| d.id.as_str()));
            if result.is_ok() {
                return self.close();
            }
            let (id, name) = device.map_or((None, "Default".into()), |d| (Some(d.id), d.name));
            let now = sound::output(&app);
            let problem = if now.as_ref() == Some(&id) {
                format!("Only part of the sound switched to {name}.")
            } else {
                format!("Could not switch to {name}.")
            };
            if let Some(now) = now {
                self.list
                    .borrow_mut()
                    .change(|list| list.apps.iter_mut().filter(|a| a.key == app.key).for_each(|a| a.output = now.clone()));
                self.fill();
            }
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

    fn draw_row(&self, item: &DRAWITEMSTRUCT) {
        let list = self.list.borrow();
        let Some(row) = list.rows.get(item.itemID as usize) else { return };
        let paint = &self.paint;
        let width = (item.rcItem.right - item.rcItem.left) as f32 * 96.0 / self.dpi as f32;
        paint.draw(item.hDC, &item.rcItem, || {
            let (icon, name) = match row {
                Row::Heading(text) => {
                    paint.text(text, &paint.bold, paint.soft(), 10.0, 0.0, width - 20.0, HEADING, false);
                    return;
                }
                Row::Message(text) => {
                    paint.text(text, &paint.detail, paint.soft(), 10.0, 0.0, width - 20.0, ROW, false);
                    return;
                }
                Row::Device(n) => (list.devices[*n].icon(), list.devices[*n].name.as_str()),
                Row::App(n) => (solar::WINDOW, list.apps[*n].name.as_str()),
                Row::Default => (solar::SPEAKER, "Default"),
            };
            if list.chosen == Some(item.itemID as usize) {
                paint.fill(0.0, 0.0, width, ROW, 8.0, paint.veil(0.07, 0.1));
            }
            let own = if let Row::App(n) = row { list.apps[*n].icon.as_ref() } else { None };
            if !own.is_some_and(|own| paint.picture(own, 23.0, 20.0)) {
                paint.fill(10.0, 7.0, 26.0, 26.0, 7.0, paint.veil(0.06, 0.08));
                paint.icon(icon, 15.5, 12.5, 15.0, paint.front());
            }
            let mut right = width - 10.0;
            if let Row::Device(n) = row
                && let Some(level) = list.devices[*n].level()
            {
                let text = paint.text(&level, &paint.detail, paint.soft(), right - 60.0, 0.0, 60.0, ROW, true);
                paint.icon(solar::VOLUME, right - text - 20.0, 12.5, 15.0, paint.soft());
                // one width, so the numbers line up from row to row
                right -= 60.0 + 12.0;
            }
            if list.in_use(item.itemID as usize) {
                right -= paint.text("In use", &paint.detail, paint.soft(), right - 60.0, 0.0, 60.0, ROW, true) + 12.0;
            }
            if let Row::App(n) = row {
                let room = width * 0.4;
                right -= paint.text(list.speaker(&list.apps[*n]), &paint.detail, paint.soft(), right - room, 0.0, room, ROW, true) + 12.0;
            }
            paint.text(name, &paint.name, paint.front(), 46.0, 0.0, right - 46.0, ROW, false);
        });
    }

    /// Everything around the two native controls.
    fn draw(&self) {
        unsafe {
            let mut update = PAINTSTRUCT::default();
            let dc = BeginPaint(self.window, &mut update);
            let mut client = RECT::default();
            let _ = GetClientRect(self.window, &mut client);
            let [width, height] = [client.right, client.bottom].map(|v| v as f32 * 96.0 / self.dpi as f32);
            let paint = &self.paint;
            paint.draw(dc, &client, || {
                let line = paint.veil(0.1, 0.1);
                let top = height - BAR;
                paint.fill(0.0, SEARCH, width, 1.0, 0.0, line);
                paint.fill(0.0, top, width, BAR, 0.0, paint.veil(0.06, 0.08));
                paint.fill(0.0, top, width, 1.0, 0.0, line);
                paint.icon(solar::SPEAKER, 18.0, top + 12.5, 15.0, paint.soft());
                let mut left = width;
                if let Some(action) = self.list.borrow().action() {
                    let key = width - 32.0;
                    paint.fill(key, top + 10.0, 22.0, 20.0, 5.0, paint.veil(0.06, 0.08));
                    paint.icon(RETURN, key + 5.0, top + 14.0, 12.0, paint.front());
                    let text = paint.text(&action, &paint.bold, paint.front(), key - 248.0, top, 240.0, BAR, true);
                    left = key - 8.0 - text;
                }
                self.action_left.set(left);
                let problem = self.problem.borrow();
                let (hint, with) = match &*problem {
                    Some(problem) => (problem.as_str(), paint.front()),
                    None if self.list.borrow().picking.is_some() => (STAYS, paint.soft()),
                    None if self.hotkey => ("Ctrl + Alt + O opens this", paint.soft()),
                    None => ("Sound", paint.soft()),
                };
                paint.text(hint, &paint.small, with, 41.0, top, left - 41.0 - 16.0, BAR, false);
                if self.edged {
                    paint.fill(0.0, 0.0, width, 1.0, 0.0, line);
                    paint.fill(0.0, height - 1.0, width, 1.0, 0.0, line);
                    paint.fill(0.0, 0.0, 1.0, height, 0.0, line);
                    paint.fill(width - 1.0, 0.0, 1.0, height, 0.0, line);
                }
            });
            let _ = EndPaint(self.window, &update);
        }
    }
}

/// Windows moves some sound at once and leaves the rest to the app, and does not say which.
const STAYS: &str = "If the sound stays put, restart the app.";

fn pixels(length: f32, dpi: u32) -> i32 {
    (length * dpi as f32 / 96.0).round() as i32
}

/// For every device and that many apps, so the window keeps its size while you type.
fn window_height(list: &List, apps: usize, dpi: u32) -> i32 {
    let sides = [Side::Output, Side::Input].iter().filter(|&&side| list.devices.iter().any(|d| d.side == side)).count();
    let headings = sides + (apps > 0) as usize;
    let rows = (list.devices.len() + apps).max(1);
    let around = pixels(SEARCH + 1.0 + EDGE, dpi) + pixels(EDGE, dpi) + pixels(BAR, dpi);
    around + headings as i32 * pixels(HEADING, dpi) + rows as i32 * pixels(ROW, dpi)
}

fn row_height(row: &Row) -> f32 {
    if matches!(row, Row::Heading(_)) { HEADING } else { ROW }
}

fn send(window: HWND, message: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(window, message, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}

unsafe extern "system" fn picker_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(picker) = picker() else {
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    let close_soon = || {
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    };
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
        WM_PAINT => picker.draw(),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MEASUREITEM => {
            let item = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
            let height = picker.list.borrow().rows.get(item.itemID as usize).map_or(ROW, row_height);
            item.itemHeight = pixels(height, picker.dpi) as u32;
            return LRESULT(1);
        }
        WM_DRAWITEM => {
            picker.draw_row(unsafe { &*(l.0 as *const DRAWITEMSTRUCT) });
            return LRESULT(1);
        }
        WM_CTLCOLOREDIT => unsafe {
            let dc = HDC(w.0 as _);
            SetTextColor(dc, gdi(picker.paint.front()));
            SetBkColor(dc, gdi(picker.paint.back()));
            return LRESULT(picker.back.0 as isize);
        },
        WM_COMMAND if l.0 == picker.edit.0 as isize && (w.0 >> 16) as u32 == EN_CHANGE => picker.search(),
        WM_LBUTTONDOWN => picker.pressed.set(!picker.too_soon(true)),
        WM_LBUTTONUP => {
            let mut client = RECT::default();
            let _ = unsafe { GetClientRect(window, &mut client) };
            let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
            let on_action = y >= client.bottom - pixels(BAR, picker.dpi) && x >= pixels(picker.action_left.get(), picker.dpi);
            if picker.pressed.take() && on_action && !picker.too_soon(true) {
                picker.confirm();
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
        match (id, message) {
            (EDIT, WM_KEYDOWN) if picker.key(w.0 as u16, l) => return LRESULT(0),
            // the characters of Tab, Return and Esc, which would only beep
            (EDIT, WM_CHAR) if matches!(w.0, 9 | 13 | 27) => return LRESULT(0),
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
            (EDIT, WM_SETFOCUS) => picker.redraw_search(),
            // the rows paint themselves, so only what is below them is cleared
            (LIST, WM_ERASEBKGND) => unsafe {
                let mut below = RECT::default();
                let _ = GetClientRect(window, &mut below);
                let count = send(window, LB_GETCOUNT, 0, 0);
                if count > 0 {
                    below.top = picker.place(count as usize - 1).bottom;
                }
                FillRect(HDC(w.0 as _), &below, *picker.back);
                return LRESULT(1);
            },
            (LIST, WM_MOUSEMOVE) => {
                picker.hover(l);
                return LRESULT(0);
            }
            // the native list would take the focus from the search field
            (LIST, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) => {
                let on_app = picker.row_at(l).is_some_and(|row| picker.is_app(row));
                picker.pressed.set(!picker.too_soon(on_app));
                return LRESULT(0);
            }
            (LIST, WM_LBUTTONUP) => {
                if picker.pressed.take()
                    && let Some(row) = picker.row_at(l)
                    && !picker.too_soon(picker.is_app(row))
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
type Colour = (u32, f32);

/// What draws the window, in 96ths of an inch.
struct Paint {
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    write: IDWriteFactory,
    name: IDWriteTextFormat,
    detail: IDWriteTextFormat,
    small: IDWriteTextFormat,
    bold: IDWriteTextFormat,
    dark: bool,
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
fn at(x: f32, y: f32) -> D2D1_ELLIPSE {
    let mut shape = D2D1_ELLIPSE::default();
    (shape.point.X, shape.point.Y) = (x, y);
    shape
}

impl Paint {
    fn new(dpi: f32, dark: bool, alpha: D2D1_ALPHA_MODE) -> Result<Paint> {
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
            let format = |size, weight| -> Result<IDWriteTextFormat> {
                let format = write.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-us"),
                )?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let dots = write.CreateEllipsisTrimmingSign(&format)?;
                format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
                Ok(format)
            };
            let name = format(14.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let detail = format(13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let small = format(12.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let bold = format(12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            Ok(Paint { factory, target, brush, round, write, name, detail, small, bold, dark })
        }
    }

    fn back(&self) -> Colour {
        (if self.dark { 0x171717 } else { 0xf6f6f6 }, 1.0)
    }
    fn front(&self) -> Colour {
        (if self.dark { 0xf2f2f2 } else { 0x121212 }, 1.0)
    }
    fn soft(&self) -> Colour {
        (if self.dark { 0xa6a6a6 } else { 0x5a5a5a }, 1.0)
    }
    fn veil(&self, light: f32, dark: f32) -> Colour {
        if self.dark { (0xffffff, dark) } else { (0, light) }
    }

    /// Draws on the background colour, and shows it all at once.
    fn draw(&self, dc: HDC, place: &RECT, content: impl FnOnce()) {
        unsafe {
            if self.target.BindDC(dc, place).is_ok() {
                self.target.BeginDraw();
                self.target.Clear(Some(&colour(self.back())));
                content();
                let _ = self.target.EndDraw(None, None);
            }
        }
    }

    fn fill(&self, x: f32, y: f32, width: f32, height: f32, radius: f32, with: Colour) {
        let rect = D2D_RECT_F { left: x, top: y, right: x + width, bottom: y + height };
        unsafe {
            self.brush.SetColor(&colour(with));
            self.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &self.brush);
        }
    }

    /// Returns how wide the text came out, which is never more than the width given.
    #[allow(clippy::too_many_arguments)]
    fn text(&self, text: &str, format: &IDWriteTextFormat, with: Colour, x: f32, y: f32, width: f32, height: f32, trailing: bool) -> f32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            let Ok(layout) = self.write.CreateTextLayout(&text, format, width.max(0.0), height) else {
                return 0.0;
            };
            if trailing {
                let _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
            }
            self.brush.SetColor(&colour(with));
            self.target.DrawTextLayout(at(x, y).point, &layout, &self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let _ = layout.GetMetrics(&mut size);
        }
        size.width.min(width.max(0.0))
    }

    /// Draws a program's icon around a point, pixel for pixel so it stays sharp. The bitmap is made
    /// anew each time: it is tiny, and so there is none to lose with the target or to keep.
    fn picture(&self, icon: &Icon, x: f32, y: f32) -> bool {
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
    fn icon(&self, icon: &str, x: f32, y: f32, size: f32, with: Colour) {
        let scale = size / 24.0;
        let point = |a: f32, b: f32| at(x + a * scale, y + b * scale).point;
        for (line, solid) in icon.split('|').zip([1.0, 0.5]) {
            let draw = || -> Result<()> {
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
                                sink.BeginFigure(point(a, b), D2D1_FIGURE_BEGIN_HOLLOW);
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
                    self.brush.SetColor(&colour((with.0, with.1 * solid)));
                    self.target.DrawGeometry(&shape, &self.brush, 1.9 * scale, &self.round);
                    Ok(())
                }
            };
            let _ = draw();
        }
    }
}

/// The speaker icon, dark on a light taskbar and light on a dark one.
fn tray_icon(light: bool) -> HICON {
    let draw = || -> Result<HICON> {
        unsafe {
            let size = GetSystemMetrics(SM_CXSMICON);
            let paint = Paint::new(96.0, !light, D2D1_ALPHA_MODE_PREMULTIPLIED)?;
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
