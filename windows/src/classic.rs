//! The design of version 1.2, for those who like it better: a list in the middle of the screen, with a bar
//! below that says what Return does. Laid out as the Mac's was. Nothing in it moves.
//! To take it out, delete this file and what names it in app.rs.
use crate::app::{Colour, Colours, Look, Paint, Picker, Press, pixels, point, send};
use crate::{List, Place, RETURN, Row, Side, Step, solar};
use std::cell::Cell;
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct2D::*, DirectWrite::*, Dwm::*, Gdi::*},
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows::core::{Result, w};

// all in 96ths of an inch, as on the Mac
const WIDTH: f32 = 640.0;
const SEARCH: f32 = 56.0;
const ROW: f32 = 40.0;
const HEADING: f32 = 30.0;
const EDGE: f32 = 8.0;
const BAR: f32 = 40.0;

pub fn colours(dark: bool) -> Colours {
    if dark {
        Colours { dark, back: 0x171717, front: 0xf2f2f2, soft: 0xa6a6a6 }
    } else {
        Colours { dark, back: 0xf6f6f6, front: 0x121212, soft: 0x5a5a5a }
    }
}

pub struct Classic {
    name: IDWriteTextFormat,
    detail: IDWriteTextFormat,
    small: IDWriteTextFormat,
    bold: IDWriteTextFormat,
    /// Windows 10 gives the window no edge of its own.
    edged: Cell<bool>,
    /// Where what Return does begins in the bar, and right of it the way to the settings or back.
    action_left: Cell<f32>,
    settings_left: Cell<f32>,
}

impl Classic {
    pub fn new(paint: &Paint) -> Result<Classic> {
        Ok(Classic {
            name: paint.format(14.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            detail: paint.format(13.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            small: paint.format(12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            bold: paint.format(12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            edged: Cell::new(false),
            action_left: Cell::new(f32::MAX),
            settings_left: Cell::new(f32::MAX),
        })
    }

    fn draw_row(&self, picker: &Picker, item: &DRAWITEMSTRUCT) {
        let list = picker.list.borrow();
        let Some(row) = list.rows.get(item.itemID as usize) else { return };
        let paint = &picker.paint;
        let width = (item.rcItem.right - item.rcItem.left) as f32 * 96.0 / picker.dpi as f32;
        paint.draw(item.hDC, &item.rcItem, (0, 0), || {
            let (icon, name) = match row {
                Row::Heading(text) => {
                    paint.measured(text, &self.bold, paint.soft(), 10.0, 0.0, width - 20.0, HEADING, false);
                    return;
                }
                Row::Message(text) => {
                    paint.measured(text, &self.detail, paint.soft(), 10.0, 0.0, width - 20.0, ROW, false);
                    return;
                }
                Row::Device(n) => (list.devices[*n].icon(), list.devices[*n].name.as_str()),
                Row::App(n) => (solar::WINDOW, list.apps[*n].name.as_str()),
                Row::Default => (solar::VOLUME, "Default"),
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
                && let Some(volume) = list.devices[*n].level()
            {
                let level = if list.devices[*n].muted { "Muted".into() } else { format!("{volume}%") };
                let text = paint.measured(&level, &self.detail, paint.soft(), right - 60.0, 0.0, 60.0, ROW, true);
                paint.icon(solar::VOLUME, right - text - 20.0, 12.5, 15.0, paint.soft());
                // one width, so the numbers line up from row to row
                right -= 60.0 + 12.0;
            }
            if list.in_use(item.itemID as usize) {
                right -= paint.measured("In use", &self.detail, paint.soft(), right - 60.0, 0.0, 60.0, ROW, true) + 12.0;
            }
            if let Row::App(n) = row {
                let room = width * 0.4;
                let speaker = list.speaker(&list.apps[*n]);
                right -= paint.measured(speaker, &self.detail, paint.soft(), right - room, 0.0, room, ROW, true) + 12.0;
            }
            paint.measured(name, &self.name, paint.front(), 46.0, 0.0, right - 46.0, ROW, false);
        });
    }

    /// Everything around the two native controls.
    fn draw(&self, picker: &Picker) {
        unsafe {
            let mut update = PAINTSTRUCT::default();
            let dc = BeginPaint(picker.window, &mut update);
            let mut client = RECT::default();
            let _ = GetClientRect(picker.window, &mut client);
            let [_, _, width, height] = picker.paint.lengths(&client);
            let paint = &picker.paint;
            paint.draw(dc, &client, (0, 0), || {
                let line = paint.veil(0.1, 0.1);
                let top = height - BAR;
                paint.fill(0.0, SEARCH, width, 1.0, 0.0, line);
                paint.fill(0.0, top, width, BAR, 0.0, paint.veil(0.06, 0.08));
                paint.fill(0.0, top, width, 1.0, 0.0, line);
                paint.icon(solar::SPEAKER, 18.0, top + 12.5, 15.0, paint.soft());
                let on_page = picker.in_settings();
                let mut left = width - 10.0;
                if self.has_button(picker) {
                    let (word, icon) = if on_page { ("Back", 0.0) } else { ("Settings", 20.0) };
                    let text = paint.width(word, &self.bold).ceil() + 1.0;
                    left -= 20.0 + icon + text;
                    let button = Place { x: left, y: top + 7.0, width: 20.0 + icon + text, height: 26.0 };
                    paint.fill(button.x, button.y, button.width, button.height, 7.0, paint.veil(0.06, 0.08));
                    if !on_page {
                        paint.icon(solar::GEAR, left + 10.0, top + 13.0, 14.0, paint.soft());
                    }
                    paint.text(word, &self.bold, paint.soft(), left + 10.0 + icon, top, text, BAR);
                    if picker.is_back_focused() {
                        paint.outline(&button, 5.0, 7.0, paint.front());
                    }
                    self.settings_left.set(left);
                    left -= 8.0;
                }
                if let Some(action) = action(&picker.list.borrow()).filter(|_| !on_page) {
                    let key = left - 22.0;
                    paint.fill(key, top + 10.0, 22.0, 20.0, 5.0, paint.veil(0.06, 0.08));
                    paint.icon(RETURN, key + 5.0, top + 14.0, 12.0, paint.front());
                    let text = paint.measured(&action, &self.bold, paint.front(), key - 248.0, top, 240.0, BAR, true);
                    left = key - 8.0 - text;
                }
                self.action_left.set(left);
                let problem = picker.problem.borrow();
                let keys = crate::app::app().and_then(|app| app.held_keys());
                let (hint, with) = match &*problem {
                    Some(problem) => (problem.clone(), paint.front()),
                    None if on_page => ("Esc goes back".into(), paint.soft()),
                    None if picker.list.borrow().picking.is_some() => (crate::app::STAYS.into(), paint.soft()),
                    None => (keys.map_or("Sound".into(), |keys| format!("{keys} opens this")), paint.soft()),
                };
                paint.measured(&hint, &self.small, with, 41.0, top, left - 41.0 - 16.0, BAR, false);
                if self.edged.get() {
                    paint.fill(0.0, 0.0, width, 1.0, 0.0, line);
                    paint.fill(0.0, height - 1.0, width, 1.0, 0.0, line);
                    paint.fill(0.0, 0.0, 1.0, height, 0.0, line);
                    paint.fill(width - 1.0, 0.0, 1.0, height, 0.0, line);
                }
            });
            let _ = EndPaint(picker.window, &update);
        }
    }

    /// The way to the settings is only in the first view, as on the Mac.
    fn has_button(&self, picker: &Picker) -> bool {
        picker.in_settings() || picker.list.borrow().picking.is_none()
    }
}

impl Look for Classic {
    fn style(&self) -> (WINDOW_EX_STYLE, WINDOW_STYLE) {
        (WINDOW_EX_STYLE(0), WS_VSCROLL)
    }

    fn is_list(&self) -> bool {
        true
    }

    fn font_size(&self) -> f32 {
        17.0
    }

    fn icon_size(&self) -> f32 {
        // at twice the size that is 48, which most icons have
        24.0
    }

    fn created(&self, picker: &Picker) {
        let set = |attribute, value: u32| unsafe { DwmSetWindowAttribute(picker.window, attribute, &value as *const u32 as _, 4) };
        let _ = set(DWMWA_USE_IMMERSIVE_DARK_MODE, picker.paint.colours.dark as u32);
        self.edged.set(set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32).is_err());
        if picker.paint.colours.dark {
            let _ = unsafe { SetWindowTheme(picker.rows, w!("DarkMode_Explorer"), None) };
        }
    }

    /// The window grows downwards, so only its bar moves, and no row.
    fn arrange(&self, picker: &Picker) -> bool {
        let px = |v: f32| pixels(v, picker.dpi);
        let area = &picker.area;
        let high = area.bottom - area.top;
        let width = px(WIDTH).min(area.right - area.left);
        let scale = picker.dpi as f32 / 96.0;
        let height = match picker.page_height((width - 2 * px(EDGE)) as f32 / scale) {
            Some(page) => around(picker.dpi) + (page * scale).ceil() as i32,
            None => window_height(&picker.list.borrow(), picker.room.get(), picker.dpi),
        };
        let height = height.min(px(560.0).min(high * 8 / 10));
        let (left, top) = ((area.left + area.right - width) / 2, area.top + high / 5);
        let (above, edge) = (px(SEARCH + 1.0 + EDGE), px(EDGE));
        for (window, x, y, width, height) in [
            (picker.window, left, top, width, height),
            (picker.edit, px(18.0), px(16.0), width - 2 * px(18.0), px(24.0)),
            (picker.rows, edge, above, width - 2 * edge, height - above - edge - px(BAR)),
        ] {
            let _ = unsafe { SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        false
    }

    fn show_chosen(&self, picker: &Picker, _slide: bool, _scroll: bool) {
        // the highest number takes the highlight away
        let chosen = picker.list.borrow().chosen.unwrap_or(usize::MAX);
        send(picker.rows, LB_SETCURSEL, chosen, 0);
        // the first one brings its heading along
        if chosen == 1 {
            send(picker.rows, LB_SETTOPINDEX, 0, 0);
        }
    }

    fn step(&self, key: VIRTUAL_KEY) -> Option<Step> {
        match key {
            VK_DOWN => Some(Step::Next),
            VK_UP => Some(Step::Previous),
            _ => None,
        }
    }

    fn hint(&self, picker: &Picker) -> (String, HFONT) {
        if picker.in_settings() {
            return ("Settings".into(), *picker.font);
        }
        let speakers = picker.list.borrow().picking.is_some();
        (if speakers { "Search speakers\u{2026}" } else { "Search sound devices\u{2026}" }.into(), *picker.font)
    }

    fn press(&self, picker: &Picker, l: LPARAM) -> Option<Press> {
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(picker.window, &mut client) };
        let (x, y) = point(l);
        if y < client.bottom - pixels(BAR, picker.dpi) {
            return None;
        }
        if self.has_button(picker) && x >= pixels(self.settings_left.get(), picker.dpi) {
            return Some(if picker.in_settings() { Press::Back } else { Press::Settings });
        }
        (!picker.in_settings() && x >= pixels(self.action_left.get(), picker.dpi)).then_some(Press::Confirm)
    }

    fn message(&self, picker: &Picker, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT if window == picker.window => {
                self.draw(picker);
                Some(LRESULT(0))
            }
            WM_ERASEBKGND if window == picker.window => Some(LRESULT(1)),
            // the rows paint themselves, so only what is below them is cleared
            WM_ERASEBKGND if window == picker.rows => unsafe {
                let mut below = RECT::default();
                let _ = GetClientRect(window, &mut below);
                let count = send(window, LB_GETCOUNT, 0, 0);
                if count > 0 {
                    below.top = picker.place(count as usize - 1).bottom;
                }
                FillRect(HDC(w.0 as _), &below, *picker.back);
                Some(LRESULT(1))
            },
            WM_MEASUREITEM => {
                let item = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
                let is_heading = matches!(picker.list.borrow().rows.get(item.itemID as usize), Some(Row::Heading(_)));
                item.itemHeight = pixels(if is_heading { HEADING } else { ROW }, picker.dpi) as u32;
                Some(LRESULT(1))
            }
            WM_DRAWITEM => {
                self.draw_row(picker, unsafe { &*(l.0 as *const DRAWITEMSTRUCT) });
                Some(LRESULT(1))
            }
            _ => None,
        }
    }
}

/// What Return does, for the bar.
fn action(list: &List) -> Option<String> {
    Some(match (list.current()?, list.app()) {
        (_, Some(app)) => format!("Use for {}", app.name),
        (Row::App(_), None) => "Choose speaker".into(),
        (Row::Device(n), None) => format!("Use for {}", list.devices[*n].side.title()),
        _ => return None,
    })
}

/// The height of all but the rows.
fn around(dpi: u32) -> i32 {
    pixels(SEARCH + 1.0 + EDGE, dpi) + pixels(EDGE, dpi) + pixels(BAR, dpi)
}

/// For every device and that many apps, so the window keeps its size while you type.
fn window_height(list: &List, apps: usize, dpi: u32) -> i32 {
    let sides = [Side::Output, Side::Input].iter().filter(|&&side| list.devices.iter().any(|d| d.side == side)).count();
    let headings = sides + (apps > 0) as usize;
    let rows = (list.devices.len() + apps).max(1);
    around(dpi) + headings as i32 * pixels(HEADING, dpi) + rows as i32 * pixels(ROW, dpi)
}

impl Paint {
    /// Returns how wide the text came out, which is never more than the width given.
    #[allow(clippy::too_many_arguments)]
    pub fn measured(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        with: Colour,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        trailing: bool,
    ) -> f32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            let Ok(layout) = self.write.CreateTextLayout(&text, format, width.max(0.0), height) else {
                return 0.0;
            };
            if trailing {
                let _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
            }
            self.colour(with);
            self.target.DrawTextLayout(crate::app::at(x, y).point, &layout, &self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let _ = layout.GetMetrics(&mut size);
        }
        size.width.min(width.max(0.0))
    }
}
