//! What the Settings page shows and says, and where, as in Sources/Settings.swift on the Mac. What needs
//! Windows is in app.rs and page.rs, so these tests run anywhere.
use crate::{List, Place};
use std::time::Instant;

// as Windows counts them (HOT_KEY_MODIFIERS)
pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 4;

pub const TAKEN: &str = "Taken by another app";
pub const UNSAVED: &str = "Windows did not save it";
const NO_APPS: &str = "None right now. Go back and click an app to choose its speaker.";

/// The keys that open the window from any app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shortcut {
    pub mods: u32,
    /// Windows' own number of the key.
    pub vk: u32,
}

impl Shortcut {
    pub const STANDARD: Shortcut = Shortcut { mods: CTRL | ALT, vk: b'O' as u32 };

    /// From the number stored. No number, or a wrong one, is the standard, and 0 is none.
    pub fn read(number: Option<u32>) -> Option<Shortcut> {
        let number = number.unwrap_or(u32::MAX);
        if number == 0 {
            return None;
        }
        let (mods, vk) = (number >> 16, number & 0xffff);
        match record(vk, mods, false) {
            Recorded::New(keys) if keys.mods == mods && vk < 0xff => Some(keys),
            _ => Some(Shortcut::STANDARD),
        }
    }

    pub fn number(self) -> u32 {
        self.mods << 16 | self.vk
    }

    pub fn title(self) -> String {
        self.parts().join(" + ")
    }

    /// As Windows writes keys in a menu.
    pub fn menu(self) -> String {
        self.parts().join("+")
    }

    fn parts(self) -> Vec<String> {
        let held = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")].into_iter().filter(|(flag, _)| self.mods & flag != 0);
        held.map(|(_, name)| name.into()).chain([key_name(self.vk, sign(self.vk))]).collect()
    }
}

/// What a key types on the keyboard in use, for those that are not named after their number.
#[cfg(windows)]
fn sign(vk: u32) -> Option<char> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW};
    // the highest bit marks a dead key
    char::from_u32(unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0x7fff)
}
#[cfg(not(windows))]
fn sign(_: u32) -> Option<char> {
    None
}

/// Not from Windows, which answers in the language of the keyboard.
fn key_name(vk: u32, sign: Option<char>) -> String {
    let name = match vk {
        0x30..=0x39 | 0x41..=0x5a => return (vk as u8 as char).into(),
        0x60..=0x69 => return format!("Num {}", vk - 0x60),
        0x70..=0x87 => return format!("F{}", vk - 0x6f),
        0x09 => "Tab",
        0x0d => "Enter",
        0x13 => "Pause",
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2c => "Print Screen",
        0x2d => "Insert",
        0x6a => "Num *",
        0x6b => "Num +",
        0x6d => "Num -",
        0x6e => "Num .",
        0x6f => "Num /",
        _ => {
            return match sign.filter(|sign| !sign.is_control() && !sign.is_whitespace()) {
                Some(sign) => sign.to_uppercase().collect(),
                None => format!("Key {vk}"),
            };
        }
    };
    name.into()
}

/// What a key means while new ones are being recorded.
#[derive(Debug, PartialEq)]
pub enum Recorded {
    Ignore,
    Cancel,
    Off,
    /// It would be taken from every app.
    NeedsModifier,
    New(Shortcut),
}

pub fn record(vk: u32, mods: u32, held: bool) -> Recorded {
    match vk {
        _ if held => Recorded::Ignore,
        // no key; Shift, Ctrl, Alt, Win and the locks alone; the volume and media keys;
        // and what input methods and odd keyboards send
        0 | 0x10..=0x12 | 0x14 | 0x5b | 0x5c | 0x90 | 0x91 | 0xa0..=0xb7 | 0xe5 | 0xe7 | 0xff => Recorded::Ignore,
        0x1b => Recorded::Cancel,
        0x08 | 0x2e => Recorded::Off,
        _ if mods & (CTRL | ALT) == 0 => Recorded::NeedsModifier,
        _ => Recorded::New(Shortcut { mods: mods & (CTRL | ALT | SHIFT), vk }),
    }
}

/// What Tab can reach and a click can press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    ResetKeys,
    Keys,
    Start,
    /// The older design, or the new one.
    Design(bool),
    Update,
    /// Resets the app at this place in the list's apps.
    App(usize),
    /// Outside of the list, so the design draws it.
    Back,
}

/// A header, card or message.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    General,
    Shortcut,
    Start,
    Design,
    Updates,
    Apps,
    App(usize),
    NoApps,
    Back,
}

#[derive(Debug, PartialEq)]
pub enum Update {
    Unknown,
    Checking,
    Newest,
    /// With the number of the version.
    Ready(String),
    Failed,
}

/// For the size of a text, which only Windows knows.
#[derive(Clone, Copy)]
pub enum Font {
    Name,
    Small,
    Button,
}

/// A line and the controls in it, with their places.
#[derive(Debug)]
pub struct Block {
    pub line: Line,
    pub place: Place,
    pub controls: Vec<(Control, Place)>,
}

pub struct Settings {
    /// The older design has a list in place of cards in two columns.
    pub is_list: bool,
    pub keys: Option<Shortcut>,
    /// Not while another app has them.
    pub is_held: bool,
    pub is_recording: bool,
    pub keys_problem: Option<String>,
    pub starts: bool,
    pub start_problem: Option<&'static str>,
    pub classic: bool,
    pub design_problem: Option<&'static str>,
    pub own: String,
    pub update: Update,
    /// Places in the list's apps, also after Reset. None hides the group.
    pub apps: Option<Vec<usize>>,
    /// The app that could not be reset.
    pub failed: Option<usize>,
    pub focus: Option<Control>,
    /// When a press or an answer last put other buttons where some were.
    pub changed: Option<Instant>,
}

impl Settings {
    fn lines(&self) -> Vec<Line> {
        let mut lines = vec![Line::General, Line::Shortcut, Line::Start, Line::Design, Line::Updates];
        if let Some(apps) = &self.apps {
            lines.push(Line::Apps);
            lines.extend(apps.iter().map(|&n| Line::App(n)));
            if apps.is_empty() {
                lines.push(Line::NoApps);
            }
        }
        lines
    }

    fn controls_in(&self, line: Line, list: &List) -> Vec<Control> {
        match line {
            Line::Shortcut if !self.is_recording && self.keys != Some(Shortcut::STANDARD) => vec![Control::ResetKeys, Control::Keys],
            Line::Shortcut => vec![Control::Keys],
            Line::Start => vec![Control::Start],
            Line::Design => vec![Control::Design(false), Control::Design(true)],
            Line::Updates => vec![Control::Update],
            Line::App(n) if list.apps[n].output.is_some() || self.failed == Some(n) => vec![Control::App(n)],
            Line::Back => vec![Control::Back],
            _ => Vec::new(),
        }
    }

    /// The rows of the native list: every control, and every line that has none.
    pub fn rows(&self, list: &List) -> Vec<(Line, Option<Control>)> {
        let mut rows = Vec::new();
        for line in self.lines().into_iter().chain([Line::Back]) {
            let controls = self.controls_in(line, list);
            if controls.is_empty() {
                rows.push((line, None));
            }
            rows.extend(controls.into_iter().map(|control| (line, Some(control))));
        }
        rows
    }

    /// In the order of Tab.
    pub fn controls(&self, list: &List) -> Vec<Control> {
        self.rows(list).into_iter().filter_map(|(_, control)| control).collect()
    }

    /// Moves the focus, around the ends too.
    pub fn step(&mut self, list: &List, back: bool) {
        let controls = self.controls(list);
        let now = self.focus.and_then(|focus| controls.iter().position(|&control| control == focus));
        let next = match now {
            Some(now) => (now + if back { controls.len() - 1 } else { 1 }) % controls.len(),
            None if back => controls.len() - 1,
            None => 0,
        };
        self.focus = Some(controls[next]);
    }

    /// Whether a press may have been the second half of a double one, for a button that was there before.
    pub fn is_too_soon(&self, limit: u128) -> bool {
        self.changed.is_some_and(|when| when.elapsed().as_millis() < limit)
    }

    /// Which control has the focus, before a change that may take it away.
    pub fn focus_place(&self, list: &List) -> Option<usize> {
        self.controls(list).iter().position(|&control| Some(control) == self.focus)
    }

    /// If the button in focus has gone, Tab goes on from its place.
    pub fn settle(&mut self, list: &List, place: Option<usize>) {
        let controls = self.controls(list);
        if let Some(place) = place
            && !controls.iter().any(|&control| Some(control) == self.focus)
        {
            self.focus = Some(controls[place.min(controls.len() - 1)]);
        }
    }

    pub fn stop_recording(&mut self) -> bool {
        let was = std::mem::take(&mut self.is_recording);
        if was {
            self.keys_problem = None;
        }
        was
    }

    pub fn name<'a>(&self, line: Line, list: &'a List) -> &'a str {
        match line {
            Line::General => "General",
            Line::Shortcut => "Shortcut",
            Line::Start => "Start with Windows",
            Line::Design => "Design",
            Line::Updates => "Updates",
            Line::Apps => "Open apps with their own speaker",
            Line::App(n) => &list.apps[n].name,
            Line::NoApps => NO_APPS,
            Line::Back => "Back",
        }
    }

    /// The text below or beside a name, and whether it tells of a problem.
    pub fn detail(&self, line: Line, list: &List) -> (String, bool) {
        let problem = |problem: Option<&str>| (problem.unwrap_or_default().to_owned(), problem.is_some());
        match line {
            Line::Shortcut if self.keys_problem.is_some() => problem(self.keys_problem.as_deref()),
            Line::Shortcut if self.is_recording => ("Esc cancels, Delete turns it off".into(), false),
            Line::Shortcut if self.keys.is_none() => ("Use the taskbar icon".into(), false),
            Line::Shortcut if self.is_held => ("Opens the window".into(), false),
            Line::Shortcut => problem(Some(TAKEN)),
            Line::Start => problem(self.start_problem),
            Line::Design => problem(self.design_problem),
            Line::Updates => match &self.update {
                Update::Unknown => (format!("You have {}", self.own), false),
                Update::Checking => ("Checking\u{2026}".into(), false),
                Update::Newest => (format!("{} is the newest", self.own), false),
                Update::Ready(newest) => (format!("{newest} is ready"), false),
                Update::Failed => problem(Some("Could not check. Try again.")),
            },
            Line::App(n) if self.failed == Some(n) => problem(Some("Could not reset it")),
            Line::App(n) => (list.speaker(&list.apps[n]).into(), false),
            _ => problem(None),
        }
    }

    /// The text on a button. The others are drawn.
    pub fn button(&self, control: Control) -> String {
        match control {
            Control::Keys if self.is_recording => "Press keys".into(),
            Control::Keys => self.keys.map_or("None".into(), Shortcut::title),
            Control::Update if matches!(self.update, Update::Ready(_)) => "Download".into(),
            Control::Update => "Check".into(),
            Control::ResetKeys | Control::App(_) => "Reset".into(),
            Control::Start | Control::Design(_) | Control::Back => String::new(),
        }
    }

    /// What a screen reader says for a row.
    pub fn label(&self, (line, control): (Line, Option<Control>), list: &List) -> String {
        let name = match control {
            None | Some(Control::Start | Control::Back) => self.name(line, list).into(),
            Some(Control::ResetKeys) => return "Reset the shortcut".into(),
            Some(Control::Keys) if self.is_recording => "Press the new keys".into(),
            Some(Control::Keys) => format!("Change the shortcut, now {}", self.keys.map_or("none".into(), Shortcut::title)),
            Some(Control::Design(classic)) => {
                let name = if classic { "Classic design" } else { "New design" };
                if classic == self.classic {
                    // a choice that was not saved is the other one
                    return format!("{name}, selected");
                }
                name.into()
            }
            Some(Control::Update) if matches!(self.update, Update::Ready(_)) => "Download the update".into(),
            Some(Control::Update) => "Check for updates".into(),
            Some(Control::App(_)) => format!("Reset {}", self.name(line, list)),
        };
        let state = if control == Some(Control::Start) { if self.starts { ", on" } else { ", off" } } else { "" };
        let detail = self.detail(line, list).0;
        if detail.is_empty() { format!("{name}{state}") } else { format!("{name}{state}, {detail}") }
    }

    /// What to say after a control was reached or pressed, also if its button has gone.
    pub fn tell(&self, control: Control, list: &List) -> String {
        let line = match control {
            Control::ResetKeys => (Line::Shortcut, Some(Control::Keys)),
            Control::App(n) if self.controls_in(Line::App(n), list).is_empty() => (Line::App(n), None),
            _ => self.rows(list).into_iter().find(|(_, one)| *one == Some(control)).unwrap_or((Line::General, None)),
        };
        self.label(line, list)
    }

    /// Where everything is drawn, in 96ths of an inch from the top left of all of it.
    pub fn blocks(&self, list: &List, width: f32, measure: &dyn Fn(&str, Font) -> f32) -> Vec<Block> {
        // the second column is not used by the first while there are no apps, so nothing moves as they come
        let (wide, beside) = if self.is_list { (width, 0.0) } else { ((width - 20.0) / 2.0, (width + 20.0) / 2.0) };
        let (mut x, mut y) = (0.0, 0.0);
        let mut blocks = Vec::new();
        for line in self.lines() {
            if line == Line::Apps && !self.is_list {
                (x, y) = (beside, 0.0);
            }
            let mut place = Place { x, y, width: wide, height: if self.is_list { 40.0 } else { 56.0 } };
            let mut controls = Vec::new();
            match line {
                Line::General | Line::Apps => place.height = if self.is_list { 30.0 } else { 23.0 },
                Line::NoApps if !self.is_list => place.height = 120.0,
                Line::Design => {
                    let picture = if self.is_list { 111.0 } else { (wide - 38.0) / 2.0 };
                    // and the name of the design below it
                    let height = picture * MINIATURE.1 / MINIATURE.0 + 6.0 + 16.0;
                    let (left, top) = if self.is_list { (x + wide - 20.0 - 2.0 * picture, y + 8.0) } else { (x + 14.0, y + 38.0) };
                    place.height = if self.is_list { 96.0 } else { 38.0 + height + 12.0 };
                    let at = |x: f32| Place { x, y: top, width: picture, height };
                    controls = vec![(Control::Design(false), at(left)), (Control::Design(true), at(left + picture + 10.0))];
                }
                _ => {
                    let sizes = self.controls_in(line, list).into_iter().map(|control| (control, self.size(control, measure)));
                    let sizes: Vec<_> = sizes.collect();
                    let taken: f32 = sizes.iter().map(|(_, (width, _))| width + 10.0).sum();
                    let mut middle = y + place.height / 2.0;
                    if line == Line::Shortcut {
                        let detail = measure(&self.detail(line, list).0, Font::Small);
                        // in the list the name is beside it
                        let (needed, room, more) = if self.is_list {
                            (detail, (wide * 0.45).min(wide - taken - 100.0), 36.0)
                        } else {
                            (detail.max(measure(self.name(line, list), Font::Name)), wide - taken - 24.0, 40.0)
                        };
                        // long keys get a line of their own, so that they and a problem can be read
                        if needed > room {
                            place.height += more;
                            middle += more;
                        }
                    }
                    let mut left = x + wide - taken;
                    for (control, (width, height)) in sizes {
                        controls.push((control, Place { x: left, y: middle - height / 2.0, width, height }));
                        left += width + 10.0;
                    }
                }
            }
            y += place.height + if self.is_list { 0.0 } else { 8.0 };
            blocks.push(Block { line, place, controls });
        }
        blocks
    }

    fn size(&self, control: Control, measure: &dyn Fn(&str, Font) -> f32) -> (f32, f32) {
        if control == Control::Start {
            return (44.0, 26.0);
        }
        // one more, or a rounded width could bring dots
        let text = measure(&self.button(control), Font::Button).ceil() + 1.0;
        match (self.is_list, control) {
            (true, _) => ((text + 20.0).max(34.0), 26.0),
            (false, Control::Keys) => ((text + 28.0).max(72.0), 32.0),
            (false, _) => ((text + 28.0).max(36.0), 32.0),
        }
    }
}

/// The size the pictures of the two designs are drawn in, before they are made to fit.
pub const MINIATURE: (f32, f32) = (160.0, 84.0);

/// The places of `Settings::rows`. Back is not in the list, so its place is empty.
pub fn row_places(blocks: &[Block]) -> Vec<Place> {
    let mut places = Vec::new();
    for block in blocks {
        if block.controls.is_empty() {
            places.push(block.place);
        }
        places.extend(block.controls.iter().map(|(_, place)| *place));
    }
    places.push(Place::default());
    places
}

/// Every control in the list with its place, to see whether a change has moved any.
pub fn buttons(blocks: &[Block]) -> Vec<(Control, Place)> {
    blocks.iter().flat_map(|block| &block.controls).copied().collect()
}

pub fn height(blocks: &[Block]) -> f32 {
    blocks.iter().map(|block| block.place.y + block.place.height).fold(0.0, f32::max)
}

/// The line a control is in, and where to scroll to for it: the first one brings its header along.
pub fn line_of(blocks: &[Block], control: Control) -> Option<(Place, f32)> {
    let at = blocks.iter().position(|block| block.controls.iter().any(|(one, _)| *one == control))?;
    let above = &blocks[at.saturating_sub(1)];
    let is_first = matches!(above.line, Line::General | Line::Apps);
    Some((blocks[at].place, if is_first { above.place.y } else { blocks[at].place.y }))
}

/// The control at a point. They are easier to hit than they look.
pub fn control_at(blocks: &[Block], x: f32, y: f32) -> Option<Control> {
    let is_in = |place: &Place| (place.x..place.x + place.width).contains(&x) && (place.y - 6.0..place.y + place.height + 6.0).contains(&y);
    blocks.iter().flat_map(|block| &block.controls).find(|(_, place)| is_in(place)).map(|(control, _)| *control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Device, Side};

    const LONG: Shortcut = Shortcut { mods: CTRL | ALT | SHIFT, vk: 0x22 };

    fn list(outputs: &[Option<&str>]) -> List {
        let device = |id: &str| Device {
            id: id.into(),
            side: Side::Output,
            name: format!("Studio {id}"),
            headphones: false,
            current: id == "a",
            volume: None,
            muted: false,
        };
        let app = |(n, output): (usize, &Option<&str>)| App {
            key: n.to_string(),
            name: format!("App {n}"),
            output: output.map(Into::into),
            place: String::new(),
            store: false,
            icon: None,
        };
        List::new(vec![device("a"), device("b")], outputs.iter().enumerate().map(app).collect())
    }

    fn settings(apps: Option<Vec<usize>>) -> Settings {
        Settings {
            is_list: false,
            keys: Some(Shortcut::STANDARD),
            is_held: true,
            is_recording: false,
            keys_problem: None,
            starts: true,
            start_problem: None,
            classic: false,
            design_problem: None,
            own: "1.4".into(),
            update: Update::Unknown,
            apps,
            failed: None,
            focus: None,
            changed: None,
        }
    }

    fn labels(settings: &Settings, list: &List) -> Vec<String> {
        settings.rows(list).into_iter().map(|row| settings.label(row, list)).collect()
    }

    /// About as wide as Segoe UI.
    fn measure(text: &str, font: Font) -> f32 {
        text.chars().count() as f32 * if matches!(font, Font::Small) { 5.7 } else { 7.2 }
    }

    fn change(page: &mut Settings, list: &mut List, change: impl FnOnce(&mut Settings, &mut List)) {
        let place = page.focus_place(list);
        change(page, list);
        page.settle(list, place);
    }

    #[test]
    fn stores_keys_as_one_number() {
        assert_eq!(Shortcut::STANDARD.number(), 0x3004f);
        for keys in [Shortcut::STANDARD, LONG, Shortcut { mods: ALT, vk: 0xbc }] {
            assert_eq!(Shortcut::read(Some(keys.number())), Some(keys));
        }
        assert_eq!((Shortcut::read(None), Shortcut::read(Some(0))), (Some(Shortcut::STANDARD), None));
        // no Ctrl or Alt, no key, a Win key, Esc, a modifier alone, no such key
        for wrong in [0x4f, 0x4004f, 0x30000, 0xb004f, 0x3001b, 0x30011, 0x300ff, 0x3014f, u32::MAX] {
            assert_eq!(Shortcut::read(Some(wrong)), Some(Shortcut::STANDARD), "{wrong:x}");
        }
    }

    #[test]
    fn names_keys() {
        assert_eq!((Shortcut::STANDARD.title().as_str(), Shortcut::STANDARD.menu().as_str()), ("Ctrl + Alt + O", "Ctrl+Alt+O"));
        assert_eq!(LONG.title(), "Ctrl + Alt + Shift + Page Down");
        let names = [(0x37, "7"), (0x70, "F1"), (0x87, "F24"), (0x20, "Space"), (0x25, "Left"), (0x65, "Num 5"), (0x6f, "Num /")];
        for (vk, name) in names {
            // whatever the keyboard types there
            assert_eq!(key_name(vk, Some('x')), name);
        }
        assert_eq!((key_name(0xba, Some('\u{f6}')).as_str(), key_name(0xbc, Some(',')).as_str()), ("\u{d6}", ","));
        assert_eq!((key_name(0xba, None).as_str(), key_name(0xba, Some('\0')).as_str()), ("Key 186", "Key 186"));
    }

    #[test]
    fn records_only_keys_with_ctrl_or_alt() {
        let s = b'S' as u32;
        assert_eq!(record(s, CTRL | ALT, false), Recorded::New(Shortcut { mods: CTRL | ALT, vk: s }));
        assert_eq!(record(s, ALT | SHIFT, false), Recorded::New(Shortcut { mods: ALT | SHIFT, vk: s }));
        assert_eq!((record(s, 0, false), record(s, SHIFT, false)), (Recorded::NeedsModifier, Recorded::NeedsModifier));
        // Shift, Ctrl, Alt, left Win, Num Lock, a key of an input method, and browser, volume, media and app keys
        for alone in [0x10, 0x11, 0x12, 0x5b, 0x90, 0xe5, 0xa6, 0xad, 0xb3, 0xb7] {
            assert_eq!(record(alone, CTRL | ALT, false), Recorded::Ignore);
        }
        // the Space or Return that began it, still held down
        assert_eq!((record(0x20, 0, true), record(0x1b, 0, true)), (Recorded::Ignore, Recorded::Ignore));
        assert_eq!((record(0x1b, 0, false), record(0x2e, 0, false), record(8, 0, false)), (Recorded::Cancel, Recorded::Off, Recorded::Off));
    }

    #[test]
    fn says_what_every_row_shows() {
        let list = list(&[None, Some("b"), Some("gone")]);
        let mut page = settings(Some(vec![1, 2]));
        assert_eq!(
            labels(&page, &list),
            [
                "General",
                "Change the shortcut, now Ctrl + Alt + O, Opens the window",
                "Start with Windows, on",
                "New design, selected",
                "Classic design",
                "Check for updates, You have 1.4",
                "Open apps with their own speaker",
                "Reset App 1, Studio b",
                "Reset App 2, Not connected",
                "Back"
            ]
        );
        (page.keys, page.starts, page.start_problem) = (None, false, Some("Windows did not allow it"));
        (page.classic, page.design_problem, page.failed, page.apps) = (true, Some(UNSAVED), Some(2), None);
        assert_eq!(
            labels(&page, &list)[1..6],
            [
                "Reset the shortcut",
                "Change the shortcut, now none, Use the taskbar icon",
                "Start with Windows, off, Windows did not allow it",
                "New design, Windows did not save it",
                "Classic design, selected"
            ]
        );
        assert_eq!(page.label((Line::App(2), Some(Control::App(2))), &list), "Reset App 2, Could not reset it");
        page.apps = Some(Vec::new());
        assert_eq!(labels(&page, &list)[8], NO_APPS);
    }

    #[test]
    fn says_how_the_shortcut_is() {
        let list = list(&[]);
        let mut page = settings(None);
        let now = |page: &Settings| (page.button(Control::Keys), page.detail(Line::Shortcut, &list));
        let is = |keys: &str, detail: &str, problem: bool| (keys.to_owned(), (detail.to_owned(), problem));
        page.is_held = false;
        assert_eq!(now(&page), is("Ctrl + Alt + O", "Taken by another app", true));
        page.is_recording = true;
        assert_eq!(now(&page), is("Press keys", "Esc cancels, Delete turns it off", false));
        page.keys_problem = Some("Add Ctrl or Alt.".into());
        assert_eq!(now(&page), is("Press keys", "Add Ctrl or Alt.", true));
        assert_eq!(page.tell(Control::Keys, &list), "Press the new keys, Add Ctrl or Alt.");
        page.is_held = true;
        assert!(page.stop_recording() && !page.stop_recording());
        assert_eq!(now(&page), is("Ctrl + Alt + O", "Opens the window", false));
        page.keys_problem = Some("Ctrl + Alt + D is taken".into());
        // it stays after recording has ended
        assert!(!page.stop_recording());
        assert_eq!(now(&page), is("Ctrl + Alt + O", "Ctrl + Alt + D is taken", true));
    }

    #[test]
    fn says_what_a_check_found() {
        let list = list(&[]);
        let mut page = settings(None);
        let mut says = |update| {
            page.update = update;
            (page.detail(Line::Updates, &list).0, page.button(Control::Update), page.tell(Control::Update, &list))
        };
        let is = |detail: &str, button: &str, label: &str| (detail.to_owned(), button.to_owned(), format!("{label}, {detail}"));
        assert_eq!(says(Update::Checking), is("Checking\u{2026}", "Check", "Check for updates"));
        assert_eq!(says(Update::Newest), is("1.4 is the newest", "Check", "Check for updates"));
        assert_eq!(says(Update::Failed), is("Could not check. Try again.", "Check", "Check for updates"));
        assert_eq!(says(Update::Ready("1.5".into())), is("1.5 is ready", "Download", "Download the update"));
        // not with the second press on Check, but a little later
        assert!(!page.is_too_soon(60_000));
        page.changed = Some(Instant::now());
        assert!(page.is_too_soon(60_000) && !page.is_too_soon(0));
    }

    #[test]
    fn knows_when_a_press_moves_the_buttons() {
        for (is_list, width) in [(false, 712.0), (true, 624.0)] {
            let mut list = list(&[Some("b"), Some("b")]);
            let mut page = Settings { is_list, ..settings(Some(vec![0, 1])) };
            let mut moves = |change: &dyn Fn(&mut Settings, &mut List)| {
                let before = buttons(&page.blocks(&list, width, &measure));
                change(&mut page, &mut list);
                before != buttons(&page.blocks(&list, width, &measure))
            };
            // these can be pressed again at once
            assert!(!moves(&|page, _| page.starts = false));
            assert!(!moves(&|page, _| page.classic = true));
            assert!(!moves(&|page, _| page.update = Update::Checking));
            assert!(moves(&|page, _| page.update = Update::Ready("1.5".into())));
            // Reset, of an app, and of no keys and long ones
            assert!(moves(&|_, list| list.apps[0].output = None));
            for keys in [None, Some(LONG)] {
                assert!(moves(&|page, _| page.keys = keys));
                assert!(moves(&|page, _| page.keys = Some(Shortcut::STANDARD)));
            }
            assert!(moves(&|page, _| page.is_recording = true));
        }
    }

    #[test]
    fn tab_goes_round_and_on_from_a_button_that_goes_away() {
        let mut list = list(&[Some("b"), Some("b")]);
        let mut page = settings(Some(vec![0, 1]));
        let all = [Control::Keys, Control::Start, Control::Design(false), Control::Design(true), Control::Update];
        let all = [&all[..], &[Control::App(0), Control::App(1), Control::Back]].concat();
        assert_eq!(page.controls(&list), all);
        page.step(&list, true);
        assert_eq!(page.focus, Some(Control::Back));
        page.step(&list, false);
        assert_eq!(page.focus, Some(Control::Keys));
        page.step(&list, true);
        assert_eq!(page.focus, Some(Control::Back));

        // the row stays and says Default, and Tab is on the next button
        page.focus = Some(Control::App(0));
        change(&mut page, &mut list, |_, list| list.apps[0].output = None);
        assert_eq!((page.focus, page.tell(Control::App(0), &list).as_str()), (Some(Control::App(1)), "App 0, Default"));
        change(&mut page, &mut list, |_, list| list.apps[1].output = None);
        assert_eq!(page.focus, Some(Control::Back));

        page.keys = None;
        assert_eq!(page.controls(&list)[..2], [Control::ResetKeys, Control::Keys]);
        page.focus = Some(Control::ResetKeys);
        change(&mut page, &mut list, |page, _| page.keys = Some(Shortcut::STANDARD));
        assert_eq!((page.focus, page.controls(&list)[0]), (Some(Control::Keys), Control::Keys));
        // without a focus there is still none
        page.focus = None;
        change(&mut page, &mut list, |page, _| page.is_recording = true);
        assert_eq!(page.focus, None);
    }

    #[test]
    fn keeps_every_control_inside_its_line() {
        let list = list(&[Some("b"), None, Some("gone")]);
        for (is_list, width) in [(false, 712.0), (true, 624.0)] {
            for keys in [None, Some(Shortcut::STANDARD), Some(LONG)] {
                for (is_recording, is_refused) in [(false, false), (true, false), (false, true)] {
                    let keys_problem = is_refused.then(|| format!("{} is taken", LONG.title()));
                    let page = Settings { is_list, keys, is_recording, keys_problem, ..settings(Some(vec![0, 1, 2])) };
                    let blocks = page.blocks(&list, width, &measure);
                    assert_eq!(row_places(&blocks).len(), page.rows(&list).len());
                    for Block { line, place, controls } in &blocks {
                        assert!(place.x >= 0.0 && place.x + place.width <= width);
                        let mut end = place.x;
                        for (control, inner) in controls {
                            assert!(inner.x >= end && inner.y > place.y, "{control:?} in {line:?}");
                            assert!(inner.y + inner.height < place.y + place.height);
                            end = inner.x + inner.width;
                            assert_eq!(control_at(&blocks, end - 1.0, inner.y - 3.0), Some(*control));
                        }
                        assert!(end <= place.x + place.width - 10.0 || controls.is_empty(), "{line:?} ends at {end}");
                    }
                }
            }
        }
    }

    #[test]
    fn is_as_high_as_what_it_shows() {
        let list = list(&[Some("b"); 9]);
        let high = |is_list: bool, keys: Shortcut, apps: Option<Vec<usize>>| {
            let page = Settings { is_list, keys: Some(keys), ..settings(apps) };
            height(&page.blocks(&list, if is_list { 624.0 } else { 712.0 }, &measure)).round()
        };
        // the first column of cards has all but the apps, and is the higher one until there are six
        for apps in [None, Some(vec![]), Some(vec![0, 1]), Some(vec![0, 1, 2, 3, 4])] {
            assert_eq!(high(false, Shortcut::STANDARD, apps), 376.0);
        }
        assert_eq!(high(false, Shortcut::STANDARD, Some((0..6).collect())), 407.0);
        // long keys and Reset need a line of their own there
        assert_eq!((high(false, LONG, None), high(true, LONG, None)), (416.0, 246.0));
        // and in the list only when long ones are refused too
        let keys_problem = Some(format!("{} is taken", LONG.title()));
        let page = Settings { is_list: true, keys: Some(LONG), keys_problem, ..settings(None) };
        assert_eq!(height(&page.blocks(&list, 624.0, &measure)).round(), 282.0);
        assert_eq!(high(true, Shortcut::STANDARD, Some(vec![0, 1])), 356.0);
        assert_eq!(high(true, Shortcut::STANDARD, Some(vec![])), 316.0);
    }

    #[test]
    fn scrolls_a_control_into_view_with_its_whole_line() {
        let list = list(&[Some("b"); 9]);
        let page = settings(Some((0..9).collect()));
        let blocks = page.blocks(&list, 712.0, &measure);
        // the header comes along with the first line only
        assert_eq!(line_of(&blocks, Control::Keys).unwrap(), (blocks[1].place, 0.0));
        assert_eq!(line_of(&blocks, Control::App(0)).unwrap().1, 0.0);
        let (last, top) = line_of(&blocks, Control::App(8)).unwrap();
        assert_eq!((top, line_of(&blocks, Control::Back)), (last.y, None));
        let places: Vec<Place> = blocks.iter().map(|block| block.place).collect();
        assert_eq!(crate::scrolled(&places, 200.0, 0.0, Some((last, top))), last.y + last.height - 200.0);
    }
}
