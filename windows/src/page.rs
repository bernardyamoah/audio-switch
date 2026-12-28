//! The Settings page in both designs: how it is drawn, and what its keys and clicks do. While it is open it
//! has the native list, with one row for each control or text, so screen readers and the tests read it like
//! any other. The search field keeps the focus and shows the title. settings.rs says what is where.
use crate::app::{self, App, Colour, Paint, Picker, Press, pixels, point, pressed_with, send};
use crate::cards::ORANGE;
use crate::settings::{self, Block, Control, Font, Line, MINIATURE, Recorded, Settings, Shortcut, Update};
use crate::update::Version;
use crate::{List, Place, SHELL, scrolled, solar, sound};
use std::cell::Cell;
use std::time::Instant;
use windows::Win32::{
    Foundation::*,
    Graphics::{DirectWrite::*, Gdi::*},
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows::core::{HSTRING, Result};

pub struct Page {
    state: Settings,
    name: IDWriteTextFormat,
    small: IDWriteTextFormat,
    heading: IDWriteTextFormat,
    /// These three are in the middle of their place.
    button: IDWriteTextFormat,
    label: IDWriteTextFormat,
    message: IDWriteTextFormat,
    /// How far it is scrolled.
    offset: Cell<f32>,
}

impl Page {
    fn new(picker: &Picker, app: &App) -> Result<Page> {
        let (normal, strong) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        let is_list = picker.look.is_list();
        let format = |size, weight| picker.paint.format(size, weight);
        let centred = |size, weight| -> Result<IDWriteTextFormat> {
            let format = format(size, weight)?;
            unsafe { format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)? };
            Ok(format)
        };
        let keys = app.shortcut.get();
        let is_checking = app.checking.get();
        Ok(Page {
            state: Settings {
                is_list,
                keys,
                is_held: app.held_keys().is_some(),
                is_recording: false,
                keys_problem: None,
                starts: app::starts_with_windows(),
                start_problem: None,
                classic: app.is_classic(),
                design_problem: None,
                own: Version::own().to_string(),
                update: if is_checking { Update::Checking } else { Update::Unknown },
                apps: None,
                failed: None,
                focus: None,
                changed: None,
            },
            name: format(14.0, if is_list { normal } else { strong })?,
            small: format(if is_list { 13.0 } else { 12.0 }, normal)?,
            heading: format(if is_list { 12.0 } else { 13.0 }, strong)?,
            button: centred(if is_list { 12.0 } else { 13.0 }, strong)?,
            label: centred(12.0, strong)?,
            message: centred(13.0, normal)?,
            offset: Cell::new(0.0),
        })
    }

    fn blocks(&self, paint: &Paint, list: &List, width: f32) -> Vec<Block> {
        self.state.blocks(list, width, &|text, font| {
            let format = match font {
                Font::Name => &self.name,
                Font::Small => &self.small,
                Font::Button => &self.button,
            };
            paint.width(text, format)
        })
    }
}

// what it does
impl Picker {
    pub fn in_settings(&self) -> bool {
        self.page.borrow().is_some()
    }

    /// Reads or changes what the page shows. Nothing in it may send a message to a window of ours, which
    /// could need the same.
    fn with<R>(&self, work: impl FnOnce(&mut Settings, &List) -> R) -> Option<R> {
        Some(work(&mut self.page.borrow_mut().as_mut()?.state, &self.list.borrow()))
    }

    /// Puts the page in place of the list, which the caller then has to fill. False if it is there already.
    pub fn start_settings(&self) -> bool {
        let Some(app) = app::app().filter(|_| !self.in_settings()) else { return false };
        let Ok(page) = Page::new(self, app) else { return false };
        let is_checking = page.state.update == Update::Checking;
        self.problem.take();
        // the way back leads to all of the view that was there, with the same row highlighted
        self.list.borrow_mut().change(|list| list.search.clear());
        self.page.replace(Some(page));
        self.show_page_apps();
        self.composing.set(false);
        let _ = unsafe { SetWindowTextW(self.edit, None) };
        send(self.edit, EM_SETREADONLY, 1, 0);
        self.hide_caret();
        self.turned.set(Some(Instant::now()));
        if is_checking && let Some(app) = app::app() {
            app.show_answer();
        }
        true
    }

    pub fn open_settings(&self) {
        if self.start_settings() {
            self.show_view();
        }
    }

    pub fn leave_settings(&self) {
        self.page.take();
        send(self.edit, EM_SETREADONLY, 0, 0);
        if self.caret_hidden.take() {
            let _ = unsafe { ShowCaret(Some(self.edit)) };
        }
        self.turned.set(Some(Instant::now()));
        self.show_view();
    }

    fn show_view(&self) {
        self.name_controls();
        self.redraw_search();
        self.fill();
        // also when both are as high
        let _ = unsafe { InvalidateRect(Some(self.window), None, false) };
        self.announce();
    }

    /// Nothing can be typed on the page. The field makes a new caret each time it gets the focus.
    pub fn hide_caret(&self) {
        if self.in_settings() {
            self.caret_hidden.set(unsafe { HideCaret(Some(self.edit)) }.is_ok());
        }
    }

    /// The apps with their own speaker, once they have been read.
    pub fn show_page_apps(&self) {
        if self.came.get().is_none() || !self.in_settings() || !sound::can_route() {
            return;
        }
        self.with(|state, list| state.apps = Some((0..list.apps.len()).filter(|&n| list.apps[n].output.is_some()).collect()));
    }

    pub fn page_labels(&self) -> Option<Vec<HSTRING>> {
        self.with(|state, list| state.rows(list).into_iter().map(|row| state.label(row, list).into()).collect())
    }

    /// In 96ths of an inch, if the page is open.
    pub fn page_height(&self, width: f32) -> Option<f32> {
        Some(settings::height(&self.page.borrow().as_ref()?.blocks(&self.paint, &self.list.borrow(), width)))
    }

    pub fn is_back_focused(&self) -> bool {
        self.with(|state, _| state.focus == Some(Control::Back)) == Some(true)
    }

    pub fn is_checking(&self) -> bool {
        self.with(|state, _| state.update == Update::Checking) == Some(true)
    }

    /// The answer to a check.
    pub fn show_update(&self, newest: Option<Version>) {
        self.with(|state, _| {
            state.update = match newest {
                None => Update::Failed,
                Some(newest) if newest > Version::own() => {
                    // Check is now Download
                    state.changed = Some(Instant::now());
                    Update::Ready(newest.to_string())
                }
                Some(_) => Update::Newest,
            };
        });
        self.show_page(false);
        if let Some(text) = self.with(|state, list| state.detail(Line::Updates, list).0) {
            self.speak(&text);
        }
    }

    /// Whether it was recording.
    pub fn stop_recording(&self) -> bool {
        let was = self.with(|state, _| state.stop_recording()) == Some(true);
        if was {
            self.show_page(false);
            self.tell_control(Control::Keys);
        }
        was
    }

    fn tell_control(&self, control: Control) {
        if let Some(text) = self.with(|state, list| state.tell(control, list)) {
            self.speak(&text);
        }
    }

    fn show_page(&self, scroll: bool) {
        if self.fill() {
            // what is now under the pointer was not there a moment ago
            self.grown.set(Some(Instant::now()));
        }
        if scroll {
            self.show_focus(true);
        }
    }

    fn step_page(&self, back: bool) {
        let focus = self.with(|state, list| {
            state.step(list, back);
            state.focus
        });
        self.show_focus(true);
        if let Some(focus) = focus.flatten() {
            self.tell_control(focus);
        }
    }

    /// The new ones, or none.
    fn change_keys(&self, new: Option<Shortcut>) {
        let Some(app) = app::app() else { return };
        let result = app.change_keys(new);
        self.with(|state, _| {
            state.is_recording = false;
            (state.keys, state.is_held, state.keys_problem) = (app.shortcut.get(), app.held_keys().is_some(), result.err());
        });
    }

    fn press_control(&self, control: Control) {
        let Some(app) = app::app() else { return };
        let limit = unsafe { GetDoubleClickTime() } as u128;
        if self.with(|state, _| state.is_too_soon(limit)) != Some(false) {
            return;
        }
        let before = self.buttons();
        if control != Control::Keys {
            self.with(|state, _| state.stop_recording());
        }
        let (is_focused, place) = self.with(|state, list| (state.focus == Some(control), state.focus_place(list))).unwrap_or_default();
        match control {
            Control::ResetKeys => self.change_keys(Some(Shortcut::STANDARD)),
            Control::Keys => {
                self.with(|state, _| {
                    state.keys_problem = None;
                    state.is_recording = !state.is_recording;
                    state.changed = Some(Instant::now());
                });
            }
            Control::Start => {
                let turns_on = !app::starts_with_windows();
                let problem = if turns_on && app::is_temporary() {
                    Some("Move the app out of the zip first")
                } else {
                    app::choose_start(turns_on).err().map(|_| "Windows did not allow it")
                };
                self.with(|state, _| (state.starts, state.start_problem) = (app::starts_with_windows(), problem));
            }
            Control::Design(classic) => {
                let is_new = self.with(|state, _| state.classic != classic) == Some(true);
                let problem = (is_new && app.choose_design(classic).is_err()).then_some(settings::UNSAVED);
                self.with(|state, _| (state.classic, state.design_problem) = (app.is_classic(), problem));
            }
            Control::Update if self.is_checking() => return,
            Control::Update if self.with(|state, _| matches!(state.update, Update::Ready(_))) == Some(true) => {
                // it would close anyway as the browser takes the focus, and a message must not come behind it
                self.close();
                return app::open_download();
            }
            Control::Update => {
                let can = app.check_for_page(&self.closed);
                self.with(|state, _| state.update = if can { Update::Checking } else { Update::Failed });
            }
            Control::App(n) => {
                let Some(app) = self.list.borrow().apps.get(n).cloned() else { return };
                let failed = self.assign(&app, None).is_some();
                self.with(|state, _| state.failed = failed.then_some(n));
            }
            Control::Back => return self.leave_settings(),
        }
        self.with(|state, list| state.settle(list, place));
        self.show_page(is_focused);
        if self.buttons() != before {
            // a second quick press was for the button that was there, and not for the one there now
            self.with(|state, _| state.changed = Some(Instant::now()));
        }
        self.tell_control(control);
    }

    /// Whether the key was for the page. All are, but those that Windows itself has a use for.
    fn page_key(&self, message: u32, w: WPARAM, l: LPARAM) -> bool {
        // bit 30 marks a key that is held down
        let held = l.0 & 1 << 30 != 0;
        let key = VIRTUAL_KEY(w.0 as u16);
        // the volume, media and browser keys do what they do anywhere
        if (VK_BROWSER_BACK.0..=VK_LAUNCH_APP2.0).contains(&key.0) {
            return false;
        }
        if self.with(|state, _| state.is_recording) == Some(true) {
            // Alt and F4 close the window here too
            if message == WM_SYSKEYDOWN && key == VK_F4 {
                return false;
            }
            let mods = [(VK_CONTROL, settings::CTRL), (VK_MENU, settings::ALT), (VK_SHIFT, settings::SHIFT)];
            let mods = mods.into_iter().filter(|(key, _)| pressed_with(*key)).map(|(_, flag)| flag).sum();
            // those with the Windows key are its own
            let is_windows = pressed_with(VK_LWIN) || pressed_with(VK_RWIN);
            match settings::record(key.0 as u32, mods, held || is_windows) {
                Recorded::Ignore => return true,
                Recorded::Cancel => {
                    self.stop_recording();
                    return true;
                }
                Recorded::Off => self.change_keys(None),
                Recorded::New(keys) => self.change_keys(Some(keys)),
                Recorded::NeedsModifier => {
                    self.with(|state, _| state.keys_problem = Some("Add Ctrl or Alt.".into()));
                }
            }
            self.show_page(true);
            self.tell_control(Control::Keys);
            return true;
        }
        if message == WM_SYSKEYDOWN {
            return false;
        }
        match key {
            VK_TAB => self.step_page(pressed_with(VK_SHIFT)),
            VK_DOWN => self.step_page(false),
            VK_UP => self.step_page(true),
            VK_ESCAPE if !held => self.leave_settings(),
            VK_SPACE | VK_RETURN if !held => {
                if let Some(focus) = self.with(|state, _| state.focus).flatten() {
                    self.press_control(focus);
                    self.space_down.set(key == VK_SPACE && !self.in_settings());
                    if key == VK_RETURN && !self.in_settings() {
                        self.left.set(Some(Instant::now()));
                    }
                }
            }
            _ => {}
        }
        true
    }
}

// where it is, and how it is drawn
impl Picker {
    /// How wide and high the part of the window with the page is.
    fn page_view(&self) -> (f32, f32) {
        let mut view = RECT::default();
        let _ = unsafe { GetClientRect(self.rows, &mut view) };
        (view.right as f32 * 96.0 / self.dpi as f32, view.bottom as f32 * 96.0 / self.dpi as f32)
    }

    fn page_blocks(&self) -> Vec<Block> {
        let width = self.page_view().0;
        self.page.borrow().as_ref().map(|page| page.blocks(&self.paint, &self.list.borrow(), width)).unwrap_or_default()
    }

    /// Every control in the list, its place, and how far they are scrolled.
    fn buttons(&self) -> (Vec<(Control, Place)>, f32) {
        let offset = self.page.borrow().as_ref().map_or(0.0, |page| page.offset.get());
        (settings::buttons(&self.page_blocks()), offset)
    }

    /// Scrolls, as far as it goes, and with a control as little as shows all of its line.
    fn scroll_page(&self, blocks: &[Block], by: f32, to: Option<Control>) {
        let places: Vec<Place> = blocks.iter().map(|block| block.place).collect();
        let line = to.and_then(|control| settings::line_of(blocks, control));
        let view = self.page_view().1;
        if let Some(page) = &*self.page.borrow() {
            page.offset.set(scrolled(&places, view, page.offset.get() + by, line));
        }
        let _ = unsafe { InvalidateRect(Some(self.rows), None, false) };
    }

    /// Marks the row of the control in focus for the native list too, and scrolls to it or not.
    pub fn show_focus(&self, scroll: bool) {
        let focus = self.with(|state, _| state.focus).flatten();
        let row = self.with(|state, list| state.rows(list).iter().position(|(_, control)| focus.is_some() && *control == focus)).flatten();
        // its rows are so low that all fit, but what was there before may have needed the bar
        let _ = unsafe { ShowScrollBar(self.rows, SB_VERT, false) };
        let blocks = self.page_blocks();
        self.scroll_page(&blocks, 0.0, focus.filter(|_| scroll));
        // the native list would draw this at once in its own way
        send(self.rows, WM_SETREDRAW, 0, 0);
        // the highest number takes the mark away
        send(self.rows, LB_SETCURSEL, row.unwrap_or(usize::MAX), 0);
        send(self.rows, WM_SETREDRAW, 1, 0);
        for window in [self.rows, self.window] {
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
    }

    /// From the top left of the page, scrolled away or not.
    fn page_point(&self, l: LPARAM) -> (f32, f32) {
        let ((x, y), scale) = (point(l), self.dpi as f32 / 96.0);
        let offset = self.page.borrow().as_ref().map_or(0.0, |page| page.offset.get());
        // the middle of the pixel
        ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale + offset)
    }

    /// What a click on the page is for, unless it comes too soon after a change.
    fn page_press_at(&self, l: LPARAM) -> Option<Press> {
        let limit = unsafe { GetDoubleClickTime() } as u128;
        // already as the button goes down, or a slow second click would count once it is let go
        if self.too_soon(false) || self.with(|state, _| state.is_too_soon(limit)) != Some(false) {
            return None;
        }
        let (x, y) = self.page_point(l);
        settings::control_at(&self.page_blocks(), x, y).map(Press::Control)
    }

    /// The answer to a message of the window or one of its controls while the page is open.
    pub fn page_message(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if !self.in_settings() {
            return None;
        }
        match message {
            WM_KEYDOWN | WM_SYSKEYDOWN if window == self.edit => {
                if !self.page_key(message, w, l) {
                    return None;
                }
            }
            // what those keys would type, which only beeps, and Alt alone, which would open a menu of the window
            WM_CHAR | WM_DEADCHAR | WM_SYSCHAR | WM_SYSDEADCHAR | WM_SYSKEYUP if window == self.edit => {}
            // one notch is a card
            WM_MOUSEWHEEL => {
                let notches = (w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
                self.scroll_page(&self.page_blocks(), -64.0 * notches, None);
            }
            WM_PAINT if window == self.rows => self.paint_page(),
            WM_ERASEBKGND if window == self.rows => return Some(LRESULT(1)),
            WM_MEASUREITEM => {
                // so low that all fit, or the native list would scroll by itself
                unsafe { (*(l.0 as *mut MEASUREITEMSTRUCT)).itemHeight = 1 };
                return Some(LRESULT(1));
            }
            // it is drawn all at once
            WM_DRAWITEM => return Some(LRESULT(1)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if window == self.rows => self.pressed.set(self.page_press_at(l)),
            WM_LBUTTONUP if window == self.rows => {
                let press = self.page_press_at(l);
                if self.pressed.take() == press
                    && let Some(Press::Control(control)) = press
                {
                    self.press_control(control);
                }
            }
            LB_GETITEMRECT if window == self.rows => {
                let Some(place) = settings::row_places(&self.page_blocks()).get(w.0).copied() else {
                    return Some(LRESULT(LB_ERR as isize));
                };
                let px = |v: f32| pixels(v, self.dpi);
                let up = px(self.page.borrow().as_ref().map_or(0.0, |page| page.offset.get()));
                let (left, right) = (px(place.x), px(place.x + place.width));
                let place = RECT { left, top: px(place.y) - up, right, bottom: px(place.y + place.height) - up };
                unsafe { *(l.0 as *mut RECT) = place };
                return Some(LRESULT(1));
            }
            // a one in the upper half says that the point is on none of them
            LB_ITEMFROMPOINT if window == self.rows => {
                let (x, y) = self.page_point(l);
                let is_in = |place: &Place| (place.x..place.x + place.width).contains(&x) && (place.y..place.y + place.height).contains(&y);
                let row = settings::row_places(&self.page_blocks()).iter().position(is_in);
                return Some(LRESULT(row.unwrap_or(1 << 16) as isize));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint_page(&self) {
        let mut update = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(self.rows, &mut update) };
        let blocks = self.page_blocks();
        if let Some(page) = &*self.page.borrow() {
            let (part, list) = (update.rcPaint, self.list.borrow());
            self.paint.draw(dc, &part, (part.left, part.top + pixels(page.offset.get(), self.dpi)), || {
                for block in &blocks {
                    page.draw_line(&self.paint, &list, block);
                    for (control, place) in &block.controls {
                        page.draw_control(&self.paint, *control, place);
                    }
                }
            });
        }
        let _ = unsafe { EndPaint(self.rows, &update) };
    }
}

impl Page {
    fn draw_line(&self, paint: &Paint, list: &List, block: &Block) {
        let Place { x, y, width, height } = block.place;
        let is_list = self.state.is_list;
        let name = self.state.name(block.line, list);
        let (detail, is_problem) = self.state.detail(block.line, list);
        match block.line {
            Line::General | Line::Apps if is_list => {
                return paint.text(name, &self.heading, paint.soft(), x + 10.0, y, width - 20.0, height);
            }
            Line::General | Line::Apps => {
                let icon = if block.line == Line::General { solar::GEAR } else { solar::WINDOW };
                paint.icon(icon, x + 6.0, y + 5.5, 15.0, paint.soft());
                return paint.text(name, &self.heading, paint.soft(), x + 27.0, y + 4.0, width - 27.0, 18.0);
            }
            Line::NoApps if is_list => return paint.text(name, &self.small, paint.soft(), x + 10.0, y, width - 20.0, height),
            Line::NoApps => {
                paint.fill(x, y, width, height, 20.0, paint.veil(0.06, 0.08));
                // two lines of about the same length
                return paint.text(&name.replace(" an app", "\nan app"), &self.message, bright(paint), x + 14.0, y, width - 28.0, height);
            }
            _ => {}
        }
        if !is_list {
            paint.fill(x, y, width, height, 20.0, paint.veil(0.06, 0.08));
        }
        let mut left = x + if is_list { 10.0 } else { 14.0 };
        if let Line::App(n) = block.line {
            // each as in the list of its design
            let (middle, size) = if is_list { (x + 23.0, 15.0) } else { (x + 26.0, 22.0) };
            let icon = list.apps[n].icon.as_ref();
            if !icon.is_some_and(|icon| paint.picture(icon, middle, y + height / 2.0)) {
                if is_list {
                    paint.fill(x + 10.0, y + 7.0, 26.0, 26.0, 7.0, paint.veil(0.06, 0.08));
                }
                paint.icon(solar::WINDOW, middle - size / 2.0, y + (height - size) / 2.0, size, paint.front());
            }
            left = x + if is_list { 46.0 } else { 52.0 };
        }
        let end = x + width - if is_list { 10.0 } else { 14.0 };
        let is_design = block.line == Line::Design;
        // a second line of buttons leaves the first one to the text
        let beside = block.controls.first().filter(|(_, place)| place.y < y + 30.0);
        let right = beside.map_or(end, |(_, place)| place.x - 10.0);
        let with = if !is_problem {
            paint.soft()
        } else if is_list {
            paint.front()
        } else {
            bright(paint)
        };
        if is_list || is_design {
            let (top, high) = match block.line {
                Line::Shortcut => (y, 40.0),
                _ if is_list => (y, height),
                _ => (y + 12.0, 18.0),
            };
            let room = (width * 0.45).min(right - left - 80.0);
            let taken = paint.measured(&detail, &self.small, with, right - room, top, room, high, true);
            return paint.text(name, &self.name, paint.front(), left, top, right - taken - 12.0 - left, high);
        }
        let top = if detail.is_empty() { y + 18.5 } else { y + 10.0 };
        paint.text(name, &self.name, paint.front(), left, top, right - left, 19.0);
        paint.text(&detail, &self.small, with, left, y + 29.0, right - left, 17.0);
    }

    fn draw_control(&self, paint: &Paint, control: Control, place: &Place) {
        let Place { x, y, width, height } = *place;
        let is_list = self.state.is_list;
        let radius = match control {
            Control::Start => {
                let with = if self.state.starts { (ORANGE, 1.0) } else { paint.veil(0.25, 0.14) };
                paint.fill(x, y, width, height, height / 2.0, with);
                paint.fill(x + if self.state.starts { 21.0 } else { 3.0 }, y + 3.0, 20.0, 20.0, 10.0, (0xffffff, 1.0));
                height / 2.0
            }
            Control::Design(classic) => {
                let is_chosen = self.state.classic == classic;
                let high = width * MINIATURE.1 / MINIATURE.0;
                paint.within_round(x, y, width, high, 10.0, || miniature(paint, classic, x, y, width / MINIATURE.0));
                if is_chosen {
                    paint.outline(&Place { height: high, ..*place }, 1.0, 10.0, paint.front());
                }
                let with = if is_chosen {
                    paint.front()
                } else if is_list {
                    paint.soft()
                } else {
                    bright(paint)
                };
                paint.text(if classic { "Classic" } else { "New" }, &self.label, with, x, y + height - 16.0, width, 16.0);
                10.0
            }
            _ => {
                let radius = if is_list { 7.0 } else { 16.0 };
                let is_main = match control {
                    Control::Keys => self.state.is_recording,
                    Control::Update => !is_list && matches!(self.state.update, Update::Ready(_)),
                    _ => false,
                };
                let plain = if is_list { paint.veil(0.06, 0.08) } else { paint.veil(0.1, 0.14) };
                let (back, ink) = if is_main { (paint.front(), paint.back()) } else { (plain, paint.front()) };
                paint.fill(x, y, width, height, radius, back);
                paint.text(&self.state.button(control), &self.button, ink, x, y, width, height);
                radius
            }
        };
        if self.state.focus == Some(control) {
            paint.outline(place, 5.0, radius, paint.front());
        }
    }
}

/// For text that has to be read, but is not as strong as a name.
fn bright(paint: &Paint) -> Colour {
    (paint.front().0, 0.82)
}

/// A small picture of the window in one of its designs, on the desktop behind it.
fn miniature(paint: &Paint, classic: bool, left: f32, top: f32, scale: f32) {
    let dark = paint.colours.dark;
    let pick = |light: u32, other: u32| (if dark { other } else { light }, 1.0);
    let (card, text) = (paint.veil(0.11, 0.18), paint.veil(0.44, 0.5));
    let fill = |x: f32, y: f32, width: f32, height: f32, radius: f32, with: Colour| {
        paint.fill(left + x * scale, top + y * scale, width * scale, height * scale, radius * scale, with);
    };
    fill(0.0, 0.0, MINIATURE.0, MINIATURE.1, 0.0, pick(0xa9c3cd, 0x4b6b7c));
    // a hill
    fill(-42.0, 32.0, 176.0, 176.0, 88.0, pick(0x8fb0bc, 0x3c5867));
    if classic {
        fill(41.0, 11.0, 78.0, 54.0, 3.0, pick(0xf6f6f6, 0x171717));
        fill(46.0, 16.0, 26.0, 3.0, 1.5, text);
        fill(41.0, 23.0, 78.0, 0.7, 0.0, card);
        fill(44.0, 27.0, 72.0, 8.0, 2.0, card);
        for y in [29.5, 39.5, 49.5] {
            fill(47.0, y, 3.0, 3.0, 1.0, text);
            fill(53.0, y, 30.0, 3.0, 1.5, text);
            fill(104.0, y, 9.0, 3.0, 1.5, card);
        }
        fill(41.0, 58.0, 78.0, 7.0, 3.0, card);
    } else {
        paint.solid(SHELL, left, top, scale, pick(0xffffff, 0));
        for (column, x) in [41.0, 68.0, 95.0].into_iter().enumerate() {
            fill(x, 34.0, 24.0, 18.0, 4.0, if column == 1 { pick(0, 0xffffff) } else { card });
            fill(x, 57.0, 24.0, 11.0, 3.5, card);
        }
    }
    // the taskbar
    fill(0.0, 76.0, 160.0, 8.0, 0.0, pick(0xeef2f4, 0x202020));
}
