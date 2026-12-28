//! The new design. Its cards are laid out like in Sources/Picker.swift on the Mac, but it stands on the
//! bottom edge of the screen, and is two windows: a shell with the round corners and the shadow, which
//! Windows takes only as one picture, and before it a plain one with the controls. `motion` says where
//! everything is at some moment; one timer of the shell asks it for each frame, and ends when all rests.
use crate::app::{Colours, Look, Paint, Picker, Press, instance, motion_is_off, pixels, point, send};
use crate::motion::{self, Shape, Stage};
use crate::{EAR, GAP, HEADER, List, Place, RETURN, Row, SMALL, Side, Step, scrolled, solar};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::{
    Foundation::*,
    Graphics::{DirectWrite::*, Dwm::*, Gdi::*},
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows::core::{Owned, PCWSTR, Result, w};

// all in 96ths of an inch, as on the Mac
const WIDTH: f32 = 744.0;
/// Around everything in the shell. It keeps the plain window clear of the round corners.
const EDGE: f32 = 16.0;
/// The search or the way back, which is a circle of this size.
const TOP: f32 = 36.0;
/// The line under the speakers for an app.
const LINE: f32 = 18.0;
/// The dot of what is in use, and from its left end to the words "In use" beside it.
const DOT: f32 = 8.0;
const WORDS: f32 = 16.0;
pub const ORANGE: u32 = 0xff7433;

pub const SHELL_CLASS: PCWSTR = w!("AudioSwitchShell");
/// The timer of the shell, and that of the ring, which belongs to the window with the cards.
const FRAME: usize = 2;
const BEAT: usize = 3;

thread_local!(static SHELL: RefCell<Option<Rc<Shell>>> = const { RefCell::new(None) });

// a copy, so the shell can be closed while one of its own messages is handled
fn shell() -> Option<Rc<Shell>> {
    SHELL.with_borrow(Clone::clone)
}

/// The body behind the cards. It is not the owner of their window: Windows could hand the focus to an owner
/// that is still to be seen. So it can also stay a little longer than they do, to play the closing.
struct Shell {
    window: HWND,
    /// Where it stands.
    middle: i32,
    bottom: i32,
    /// Of the open shell without its ears.
    width: i32,
    scale: f32,
    white: bool,
    /// One picture for all frames, as large as the largest of them.
    dc: HDC,
    before: HGDIOBJ,
    bits: *mut u32,
    room: (i32, i32),
    _picture: Owned<HBITMAP>,
    stage: RefCell<Stage>,
    clock: Instant,
}

impl Drop for Shell {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteDC(self.dc);
        }
    }
}

impl Shell {
    fn new(owner: HWND, area: &RECT, dpi: u32, limit: i32, white: bool) -> Result<Rc<Shell>> {
        let px = |v: f32| pixels(v, dpi);
        // even, so that it can stand in the middle
        let width = px(WIDTH).min(area.right - area.left - 2 * px(EAR)) / 2 * 2;
        let more = |length: i32| (length as f32 * (1.0 + motion::BEYOND)).ceil() as i32 + 2;
        let room = (more(width) + 2 * px(EAR), more(more(limit)) + px(EAR));
        unsafe {
            // first the picture, so there is no window to close if there is no memory for it
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (room.0, -room.1);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
            let mut bits = std::ptr::null_mut();
            let picture = Owned::new(CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?);
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                SHELL_CLASS,
                None,
                WS_POPUP,
                area.left,
                area.top,
                1,
                1,
                Some(owner),
                None,
                Some(instance()?),
                None,
            )?;
            let dc = CreateCompatibleDC(None);
            let before = SelectObject(dc, (*picture).into());
            let shell = Rc::new(Shell {
                window,
                middle: (area.left + area.right) / 2,
                bottom: area.bottom,
                width,
                scale: dpi as f32 / 96.0,
                white,
                dc,
                before,
                bits: bits as _,
                room,
                _picture: picture,
                stage: RefCell::new(Stage::new(motion_is_off())),
                clock: Instant::now(),
            });
            SHELL.set(Some(shell.clone()));
            Ok(shell)
        }
    }

    fn now(&self) -> f32 {
        self.clock.elapsed().as_secs_f32()
    }

    /// Messages, keys and clicks come before a timer, so no frame can hold them up.
    fn play(&self) {
        if !self.stage.borrow().still {
            unsafe { SetTimer(Some(self.window), FRAME, motion::FRAME, None) };
        }
    }

    fn draw(&self, now: f32) {
        let (open, height) = self.stage.borrow().shell(now);
        let mut shape = Shape::new(self.width as f32, height, open, self.scale);
        shape.size = (shape.size.0.min(self.room.0), shape.size.1.min(self.room.1));
        let size = SIZE { cx: shape.size.0, cy: shape.size.1 };
        let place = POINT { x: self.middle - size.cx / 2, y: self.bottom - size.cy };
        let blend =
            BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        unsafe {
            // Windows may still be reading the last one
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(self.bits, (self.room.0 * self.room.1) as usize);
            shape.draw(pixels, self.room.0 as usize, self.white);
            // without it the window is only plainer
            let _ = UpdateLayeredWindow(
                self.window,
                None,
                Some(&place),
                Some(&size),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    /// The window with the cards is gone; this goes back down by itself, and no click is for it any more.
    fn close(&self) {
        let mut stage = self.stage.borrow_mut();
        unsafe {
            if stage.still {
                let _ = ShowWindow(self.window, SW_HIDE);
                // later, because Windows is still in the middle of closing the other window
                let _ = PostMessageW(Some(self.window), WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
            let style = GetWindowLongPtrW(self.window, GWL_EXSTYLE);
            SetWindowLongPtrW(self.window, GWL_EXSTYLE, style | WS_EX_TRANSPARENT.0 as isize);
        }
        stage.close(self.now());
        drop(stage);
        self.play();
    }

    fn frame(&self) {
        let now = self.now();
        if self.stage.borrow().is_closed(now) {
            let _ = unsafe { DestroyWindow(self.window) };
        } else if let Some(picker) = crate::app::picker()
            && picker.look.shell() == Some(self.window)
        {
            picker.look.frame(&picker);
        } else {
            self.draw(now);
        }
    }
}

/// The shell only holds its picture. A click on it beside the cards stays with it.
pub unsafe extern "system" fn shell_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(shell) = shell()
        && shell.window == window
    {
        match message {
            WM_TIMER if w.0 == FRAME => {
                shell.frame();
                return LRESULT(0);
            }
            // it must not take the focus, which would close the cards, nor come before them
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_NCDESTROY => drop(SHELL.take()),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

pub fn colours(dark: bool) -> Colours {
    // the soft one is the front at 60% on black, or at 65% on white, but solid, because GDI draws with it too
    if dark {
        Colours { dark, back: 0, front: 0xffffff, soft: 0x999999 }
    } else {
        Colours { dark, back: 0xffffff, front: 0, soft: 0x595959 }
    }
}

pub struct Cards {
    shell: Rc<Shell>,
    /// The most the shell can be high.
    limit: i32,
    name: IDWriteTextFormat,
    /// For a name with nothing under it.
    both_lines: IDWriteTextFormat,
    small: IDWriteTextFormat,
    in_use: IDWriteTextFormat,
    /// How wide the words "In use" are.
    words: f32,
    header: IDWriteTextFormat,
    title: IDWriteTextFormat,
    /// For the name of the app a speaker is being chosen for.
    strong: Owned<HFONT>,
    /// How high the shell will be, without its shadow, and how high the window with the cards is on the way.
    height: Cell<i32>,
    window_height: Cell<i32>,
    /// How far the cards are scrolled.
    offset: Cell<f32>,
    highlight: Cell<Option<Place>>,
    /// The view and what is in it, to tell which cards are new after a change.
    known: RefCell<(Option<usize>, Vec<String>)>,
    fresh: RefCell<Vec<usize>>,
    solid: Cell<u8>,
    /// When the last frame was.
    last: Cell<f32>,
}

impl Cards {
    pub fn new(owner: HWND, paint: &Paint, area: &RECT, dpi: u32) -> Result<Cards> {
        // a new opening ends a closing one at once
        if let Some(old) = shell() {
            let _ = unsafe { DestroyWindow(old.window) };
        }
        let (normal, semi_bold) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        let both_lines = paint.format(14.0, semi_bold)?;
        let title = paint.format(20.0, semi_bold)?;
        unsafe {
            both_lines.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            title.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }
        let in_use = paint.format(12.0, semi_bold)?;
        let mut size = DWRITE_TEXT_METRICS::default();
        let words: Vec<u16> = "In use".encode_utf16().collect();
        unsafe { paint.write.CreateTextLayout(&words, &in_use, 100.0, 17.0)?.GetMetrics(&mut size)? };
        let limit = pixels(560.0, dpi).min((area.bottom - area.top) * 8 / 10);
        Ok(Cards {
            limit,
            name: paint.format(14.0, semi_bold)?,
            both_lines,
            small: paint.format(12.0, normal)?,
            in_use,
            words: size.width,
            header: paint.format(13.0, semi_bold)?,
            title,
            strong: crate::app::font(14.0, 600, dpi),
            height: Cell::new(0),
            window_height: Cell::new(0),
            offset: Cell::new(0.0),
            highlight: Cell::new(None),
            known: RefCell::default(),
            fresh: RefCell::default(),
            solid: Cell::new(0),
            last: Cell::new(0.0),
            // the last thing that can fail, so nothing has to be closed again
            shell: Shell::new(owner, area, dpi, limit, !paint.colours.dark)?,
        })
    }

    /// The window rides on the upper edge of the shell, and shows as much as there is room for.
    fn follow(&self, picker: &Picker, now: f32) {
        let px = |v: f32| pixels(v, picker.dpi);
        let (height, solid) = {
            let mut stage = self.shell.stage.borrow_mut();
            (stage.height(now), (stage.content(now) * 255.0).round() as u8)
        };
        if self.window_height.replace(height) != height {
            let (inner, left) = (self.shell.width - 2 * px(EDGE), self.shell.middle - self.shell.width / 2 + px(EDGE));
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let top = self.shell.bottom - height + px(EDGE);
            let _ = unsafe { SetWindowPos(picker.window, None, left, top, inner, height - 2 * px(EDGE), flags) };
        }
        // never quite clear, because a click would fall through that
        if self.solid.replace(solid.max(1)) != solid.max(1) {
            let _ = unsafe { SetLayeredWindowAttributes(picker.window, COLORREF(0), solid.max(1), LWA_ALPHA) };
        }
    }

    /// How wide and high the part of the window with the cards is.
    fn view(&self, picker: &Picker) -> (f32, f32) {
        let mut view = RECT::default();
        let _ = unsafe { GetClientRect(picker.rows, &mut view) };
        (view.right as f32 * 96.0 / picker.dpi as f32, view.bottom as f32 * 96.0 / picker.dpi as f32)
    }

    /// In pixels, and scrolled.
    fn rect(&self, picker: &Picker, place: &Place) -> RECT {
        let px = |v: f32| pixels(v, picker.dpi);
        let up = px(self.offset.get());
        let (left, right) = (px(place.x), px(place.x + place.width));
        RECT { left, top: px(place.y) - up, right, bottom: px(place.y + place.height) - up }
    }

    /// Where every row is drawn in the list. The Settings page has none of them.
    fn rects(&self, picker: &Picker) -> Vec<RECT> {
        if picker.in_settings() {
            return Vec::new();
        }
        let (width, view) = self.view(picker);
        picker.list.borrow().places(width, view).iter().map(|place| self.rect(picker, place)).collect()
    }

    fn row_at(&self, picker: &Picker, l: LPARAM) -> Option<usize> {
        let (x, y) = point(l);
        self.rects(picker).iter().position(|place| unsafe { PtInRect(place, POINT { x, y }) }.as_bool())
    }

    /// One notch of the wheel is a line of small cards.
    fn wheel(&self, picker: &Picker, w: WPARAM) {
        let notches = (w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
        let (width, view) = self.view(picker);
        let places = picker.list.borrow().places(width, view);
        self.offset.set(scrolled(&places, view, self.offset.get() - notches * (SMALL + GAP), None));
        let _ = unsafe { InvalidateRect(Some(picker.rows), None, false) };
    }

    fn draw_cards(&self, picker: &Picker) {
        unsafe {
            let mut update = PAINTSTRUCT::default();
            let dc = BeginPaint(picker.rows, &mut update);
            let part = update.rcPaint;
            let rects = self.rects(picker);
            let list = picker.list.borrow();
            // as it was at the last frame, which is what that frame asked to have painted
            let now = self.last.get();
            let highlight =
                self.highlight.get().map(|to| self.shell.stage.borrow().highlight(to, now)).map(|place| self.rect(picker, &place));
            let paint = &picker.paint;
            let within = |rect: &RECT, other: &RECT| {
                rect.top < other.bottom && rect.bottom > other.top && rect.left < other.right && rect.right > other.left
            };
            paint.draw(dc, &part, (part.left, part.top), || {
                for (row, rect) in rects.iter().enumerate().filter(|(_, rect)| within(rect, &part)) {
                    if picker.list.borrow().key(row).is_some() {
                        let [x, y, width, height] = paint.lengths(rect);
                        paint.fill(x, y, width, height, 20.0, paint.veil(0.06, 0.08));
                    }
                    self.draw_row(picker, &list, row, rect, false);
                }
                if let Some(over) = highlight.filter(|over| within(over, &part)) {
                    let [x, y, width, height] = paint.lengths(&over);
                    paint.fill(x, y, width, height, 20.0, paint.front());
                    // what it covers is drawn again in the other colour, so it can be read all the way
                    paint.within(&over, || {
                        for (row, rect) in rects.iter().enumerate().filter(|(_, rect)| within(rect, &over)) {
                            if list.key(row).is_some() {
                                self.draw_row(picker, &list, row, rect, true);
                            }
                        }
                    });
                }
                let hidden = 1.0 - self.shell.stage.borrow().fresh(now);
                for rect in self.fresh.borrow().iter().filter(|_| hidden > 0.0).filter_map(|row| rects.get(*row)) {
                    let [x, y, width, height] = paint.lengths(rect);
                    paint.fill(x, y, width, height, 0.0, (paint.back().0, hidden));
                }
            });
            let _ = EndPaint(picker.rows, &update);
        }
    }

    /// Left end and middle of the dot on a card.
    fn dot(&self, picker: &Picker, card: &RECT) -> (f32, f32) {
        let [x, y, width, height] = picker.paint.lengths(card);
        // on a small one a little right of where the name starts, to leave the ring some room
        if is_large(height) { (x + width - 25.0 - self.words - WORDS, y + 27.0) } else { (x + 54.0, y + 37.5) }
    }

    /// What is on a card, or a header or message.
    fn draw_row(&self, picker: &Picker, list: &List, row: usize, card: &RECT, chosen: bool) {
        let paint = &picker.paint;
        let [x, y, width, height] = paint.lengths(card);
        let (right, bottom) = (x + width, y + height);
        let (icon, name, level, status, own) = match &list.rows[row] {
            Row::Heading(text) => {
                let icon = match text {
                    _ if height == 0.0 => return,
                    _ if text == Side::Output.title() => solar::SPEAKER,
                    _ if text == Side::Input.title() => solar::MICROPHONE,
                    _ => solar::WINDOW,
                };
                paint.icon(icon, x + 6.0, y + 1.5, 15.0, paint.soft());
                paint.text(text, &self.header, paint.soft(), x + 27.0, y, width - 27.0, HEADER);
                return;
            }
            Row::Message(text) => {
                let mut top = y + (height - 28.0) / 2.0;
                if list.is_bare() {
                    paint.icon(solar::SPEAKER, x + width / 2.0 - 20.0, top - 26.0, 40.0, paint.front());
                    top += 26.0;
                }
                paint.text(text, &self.title, paint.front(), x, top, width, 28.0);
                return;
            }
            Row::Device(n) => {
                let device = &list.devices[*n];
                (device.icon(), device.name.as_str(), device.level(), None, None)
            }
            Row::App(n) => {
                let app = &list.apps[*n];
                (solar::WINDOW, app.name.as_str(), None, Some(list.speaker(app)), app.icon.as_ref())
            }
            Row::Default => (solar::VOLUME, "Default", None, None, None),
        };
        let ink = if chosen { paint.back() } else { paint.front() };
        let volume = |x: f32, y: f32, width: f32| {
            if let Some(level) = level {
                paint.fill(x, y, width, 5.0, 2.5, if chosen { (ink.0, 0.2) } else { paint.veil(0.1, 0.14) });
                let full = width * level as f32 / 100.0;
                paint.fill(x, y, full, 5.0, 2.5f32.min(full / 2.0), ink);
            }
        };
        let in_use = list.in_use(row);
        if in_use {
            let (left, middle) = self.dot(picker, card);
            if is_large(height) {
                paint.fill(left - 10.0, middle - 13.0, 10.0 + WORDS + self.words + 11.0, 26.0, 13.0, (ink.0, 0.12));
            }
            let round = |size: f32, solid: f32| {
                paint.fill(left + (DOT - size) / 2.0, middle - size / 2.0, size, size, size / 2.0, (ORANGE, solid));
            };
            if !self.shell.stage.borrow().still
                && let Some((size, solid)) = motion::ring(self.shell.now())
            {
                round(size * DOT, solid);
            }
            round(DOT, 1.0);
            // in the colour of the text, because that orange is too faint to read; one more, or it could get dots
            paint.text("In use", &self.in_use, ink, left + WORDS, middle - 8.5, self.words + 1.0, 17.0);
        }
        if is_large(height) {
            paint.icon(icon, x + 24.0, y + 24.0, 24.0, ink);
            if chosen && !in_use {
                paint.icon(RETURN, right - 32.0, y + 14.0, 18.0, ink);
            }
            let line = if level.is_some() { bottom - 46.0 } else { bottom - 33.0 };
            paint.text(name, &self.name, ink, x + 14.0, line, width - 28.0, 19.0);
            volume(x + 14.0, bottom - 19.0, width - 28.0);
            return;
        }
        if !own.is_some_and(|own| paint.picture(own, x + 26.0, y + 28.0)) {
            paint.icon(icon, x + 15.0, y + 17.0, 22.0, ink);
        }
        let (left, wide) = (x + 52.0, width - 66.0);
        if status.is_none() && level.is_none() && !in_use {
            paint.text(name, &self.both_lines, ink, left, y + 8.0, wide, 40.0);
            return;
        }
        paint.text(name, &self.name, ink, left, y + 10.0, wide, 19.0);
        if let Some(status) = status {
            let soft = if chosen { (ink.0, 0.6) } else { paint.soft() };
            paint.text(status, &self.small, soft, left, y + 29.0, wide, 17.0);
        }
        let beside = if in_use { 2.0 + WORDS + self.words + 8.0 } else { 0.0 };
        volume(left + beside, y + 35.0, wide - beside);
    }

    /// Whether it is the view with the search and the way to the settings, and not one with a way back.
    fn is_first(&self, picker: &Picker) -> bool {
        !picker.in_settings() && picker.list.borrow().picking.is_none()
    }

    /// Everything around the two native controls.
    fn draw(&self, picker: &Picker) {
        unsafe {
            let mut update = PAINTSTRUCT::default();
            let dc = BeginPaint(picker.window, &mut update);
            let part = update.rcPaint;
            let paint = &picker.paint;
            paint.draw(dc, &part, (part.left, part.top), || {
                let width = self.view(picker).0;
                if self.is_first(picker) {
                    paint.icon(solar::SEARCH, 6.0, 9.0, 18.0, paint.soft());
                    paint.fill(width - TOP, 0.0, TOP, TOP, TOP / 2.0, paint.veil(0.06, 0.08));
                    paint.icon(solar::GEAR, width - TOP + 9.0, 9.0, 18.0, paint.front());
                    return;
                }
                paint.fill(0.0, 0.0, TOP, TOP, TOP / 2.0, paint.veil(0.06, 0.08));
                paint.icon(solar::BACK, 10.0, 10.0, 16.0, paint.front());
                if picker.is_back_focused() {
                    // inside, because the window ends there
                    paint.outline(&Place { width: TOP, height: TOP, ..Default::default() }, -1.0, TOP / 2.0, paint.front());
                }
                if picker.in_settings() {
                    return;
                }
                // nothing can go wrong in the first view, so only this one has the line; it is under the
                // cards also while the window is higher or lower on its way
                let height = (self.height.get() - 2 * pixels(EDGE, picker.dpi)) as f32 * 96.0 / picker.dpi as f32;
                let problem = picker.problem.borrow();
                let (hint, with) = problem.as_deref().map_or((crate::app::STAYS, paint.soft()), |problem| (problem, paint.front()));
                paint.text(hint, &self.small, with, 6.0, height - LINE, width - 12.0, LINE);
            });
            let _ = EndPaint(picker.window, &update);
        }
    }

    /// The next step of the ring, painted only where it is. Two are painted one after the other: together
    /// Windows would paint all between them.
    fn beat(&self, picker: &Picker) {
        let rects = self.rects(picker);
        for (_, card) in rects.iter().enumerate().filter(|(row, _)| picker.list.borrow().in_use(*row)) {
            let (left, middle) = self.dot(picker, card);
            // as large as it gets
            let (x, half) = (left + DOT / 2.0, 1.5 * DOT);
            let px = |v: f32| pixels(v, picker.dpi);
            let part = RECT { left: px(x - half) - 1, top: px(middle - half) - 1, right: px(x + half) + 1, bottom: px(middle + half) + 1 };
            let _ = unsafe { RedrawWindow(Some(picker.rows), Some(&part), None, RDW_INVALIDATE | RDW_UPDATENOW) };
        }
        // the same timer again, but it sleeps while the ring rests
        unsafe { SetTimer(Some(picker.window), BEAT, motion::next_beat(self.shell.now()), None) };
    }
}

/// With room for how the height was rounded to pixels.
fn is_large(height: f32) -> bool {
    height > 1.5 * SMALL
}

impl Look for Cards {
    fn style(&self) -> (WINDOW_EX_STYLE, WINDOW_STYLE) {
        (WS_EX_LAYERED, WINDOW_STYLE(0))
    }

    fn font_size(&self) -> f32 {
        14.0
    }

    fn icon_size(&self) -> f32 {
        // most icons have one of this size
        32.0
    }

    fn shell(&self) -> Option<HWND> {
        Some(self.shell.window)
    }

    /// As in the last frame, which is what the user saw.
    fn is_seen(&self) -> bool {
        self.solid.get() > 127
    }

    fn created(&self, picker: &Picker) {
        let corners = DWMWCP_DONOTROUND.0 as u32;
        let _ = unsafe { DwmSetWindowAttribute(picker.window, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const u32 as _, 4) };
    }

    /// Stands the shell on the bottom edge of the work area, as high as the cards need.
    fn arrange(&self, picker: &Picker) -> bool {
        let px = |v: f32| pixels(v, picker.dpi);
        let inner = self.shell.width - 2 * px(EDGE);
        let page = picker.page_height(inner as f32 / self.shell.scale);
        let list = picker.list.borrow();
        let picking = list.picking;
        let cards = page.unwrap_or_else(|| list.height(picker.room.get()));
        let above = px(TOP + GAP);
        let below = if picking.is_some() && page.is_none() { px(GAP + LINE) } else { 0 };
        // rounded up, or the last pixel of the cards would have to be scrolled to
        let cards = (cards * self.shell.scale).ceil() as i32;
        let height = (2 * px(EDGE) + above + cards + below).min(self.limit);

        // what was not there before fades in; in another view that is everything
        let name = |row: usize| match &list.rows[row] {
            Row::Heading(text) => text.clone(),
            // or it would fade at every letter
            Row::Message(_) => String::new(),
            _ => format!("card {}", list.key(row).unwrap_or_default()),
        };
        let rows = if page.is_some() { 0 } else { list.rows.len() };
        let names: Vec<String> = (0..rows).map(name).collect();
        let first = self.height.get() == 0;
        let (view, before) = self.known.replace((picking, names.clone()));
        let is_new = |row: &usize| !first && (view != picking || !before.contains(&names[*row]));
        let fresh: Vec<usize> = (0..names.len()).filter(is_new).collect();
        drop(list);
        if view != picking {
            self.offset.set(0.0);
        }

        let now = self.shell.now();
        let mut stage = self.shell.stage.borrow_mut();
        if !fresh.is_empty() {
            stage.change(now);
        }
        self.fresh.replace(fresh);
        if page.is_some() {
            self.highlight.set(None);
        }
        let resized = self.height.replace(height) != height;
        if resized {
            stage.grow(height as f32, now);
        }
        drop(stage);
        // right of the search icon, or of the way back
        let (search, end) = if self.is_first(picker) { (px(34.0), inner - px(TOP + GAP)) } else { (px(TOP + 10.0), inner) };
        let list_height = height - 2 * px(EDGE) - above - below;
        for (window, x, y, width, height) in
            [(picker.edit, search, px(8.0), end - search, px(20.0)), (picker.rows, 0, above, inner, list_height)]
        {
            let _ = unsafe { SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        // the first of them, or the only one without motion
        self.frame(picker);
        resized
    }

    fn opened(&self, picker: &Picker) {
        let now = self.shell.now();
        self.shell.stage.borrow_mut().open(now);
        // just behind the cards, and it never comes to the front by itself
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = unsafe { SetWindowPos(self.shell.window, Some(picker.window), 0, 0, 0, 0, flags) };
        self.shell.play();
        if !self.shell.stage.borrow().still {
            unsafe { SetTimer(Some(picker.window), BEAT, motion::next_beat(now), None) };
        }
    }

    fn closed(&self) {
        self.shell.close();
    }

    fn frame(&self, picker: &Picker) {
        let now = self.shell.now();
        let last = self.last.replace(now);
        // the cards stay within the shell: it grows before them, and shrinks after them
        let grows = self.shell.stage.borrow().height(now) >= self.window_height.get();
        if grows {
            self.shell.draw(now);
        }
        self.follow(picker, now);
        if !grows {
            self.shell.draw(now);
        }
        let stage = self.shell.stage.borrow();
        // also once after the end, to paint how it ended
        let (slides, fades) = (stage.is_sliding(last), stage.fresh(last) < 1.0);
        let is_busy = stage.is_busy(now);
        let mut parts = Vec::new();
        if let Some(to) = self.highlight.get().filter(|_| slides) {
            parts.extend([last, now].map(|at| self.rect(picker, &stage.highlight(to, at))));
        }
        drop(stage);
        if fades {
            let rects = self.rects(picker);
            parts.extend(self.fresh.borrow().iter().filter_map(|row| rects.get(*row).copied()));
        }
        unsafe {
            for part in parts {
                let _ = InvalidateRect(Some(picker.rows), Some(&part), false);
            }
            if is_busy {
                self.shell.play();
            } else {
                let _ = KillTimer(Some(self.shell.window), FRAME);
            }
        }
    }

    fn show_chosen(&self, picker: &Picker, slide: bool, scroll: bool) {
        let (width, view) = self.view(picker);
        let (places, chosen, card) = {
            let list = picker.list.borrow();
            let places = list.places(width, view);
            let card = list.chosen.and_then(|row| list.with_header(&places, row));
            (places, list.chosen, card)
        };
        let now = self.shell.now();
        let to = card.map(|(card, _)| card);
        let from = self.highlight.replace(to).filter(|_| slide);
        let from = from.map(|from| self.shell.stage.borrow().highlight(from, now));
        self.shell.stage.borrow_mut().slide(from, now);
        self.offset.set(scrolled(&places, view, self.offset.get(), card.filter(|_| scroll)));
        // the native list would draw this at once in its own way
        send(picker.rows, WM_SETREDRAW, 0, 0);
        // the highest number takes the highlight away
        send(picker.rows, LB_SETCURSEL, chosen.unwrap_or(usize::MAX), 0);
        send(picker.rows, WM_SETREDRAW, 1, 0);
        let _ = unsafe { InvalidateRect(Some(picker.rows), None, false) };
        self.shell.play();
    }

    fn step(&self, key: VIRTUAL_KEY) -> Option<Step> {
        // with one of these it selects or skips words in the search
        let with = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
        match key {
            VK_DOWN => Some(Step::Down),
            VK_UP => Some(Step::Up),
            _ if with(VK_SHIFT) || with(VK_CONTROL) => None,
            VK_LEFT => Some(Step::Previous),
            _ => Some(Step::Next),
        }
    }

    fn hint(&self, picker: &Picker) -> (String, HFONT) {
        if picker.in_settings() {
            return ("Settings".into(), *self.strong);
        }
        match picker.list.borrow().app() {
            Some(app) => (app.name.clone(), *self.strong),
            None => ("Search".into(), *picker.font),
        }
    }

    fn press(&self, picker: &Picker, l: LPARAM) -> Option<Press> {
        let ((x, y), size) = (point(l), pixels(TOP, picker.dpi));
        let (left, press) = if self.is_first(picker) {
            (self.shell.width - 2 * pixels(EDGE, picker.dpi) - size, Press::Settings)
        } else {
            (0, Press::Back)
        };
        ((left..left + size).contains(&x) && (0..size).contains(&y)).then_some(press)
    }

    fn message(&self, picker: &Picker, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_MOUSEWHEEL => self.wheel(picker, w),
            WM_PAINT if window == picker.rows => self.draw_cards(picker),
            WM_PAINT if window == picker.window => self.draw(picker),
            WM_ERASEBKGND if window != picker.edit => return Some(LRESULT(1)),
            WM_TIMER if window == picker.window && w.0 == BEAT => self.beat(picker),
            WM_MEASUREITEM => {
                let item = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
                // so low that all fit, or the native list would scroll by itself
                item.itemHeight = 1;
                return Some(LRESULT(1));
            }
            // the cards are drawn all at once
            WM_DRAWITEM => return Some(LRESULT(1)),
            // the native list only knows the texts; screen readers and the tests ask it where they are
            LB_GETITEMRECT if window == picker.rows => {
                let Some(place) = self.rects(picker).get(w.0).copied() else { return Some(LRESULT(LB_ERR as isize)) };
                unsafe { *(l.0 as *mut RECT) = place };
                return Some(LRESULT(1));
            }
            // a one in the upper half says that the point is on none of them
            LB_ITEMFROMPOINT if window == picker.rows => return Some(LRESULT(self.row_at(picker, l).unwrap_or(1 << 16) as isize)),
            _ => return None,
        }
        Some(LRESULT(0))
    }
}
