//! Picks the sound output or microphone from a small window, opened with a hotkey.
//! This file holds what needs no Windows, so its tests run anywhere.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(any(not(windows), feature = "demo"), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod cards;
#[cfg(windows)]
mod classic;
#[cfg(windows)]
mod icon;
mod motion;
#[cfg(windows)]
mod page;
#[cfg(all(test, windows, not(feature = "demo")))]
mod player;
mod settings;
#[cfg(windows)]
mod sound;
mod update;

fn main() {
    #[cfg(windows)]
    app::run();
}

/// Solar icons (Line Duotone) by 480 Design, CC BY 4.0: the main line, then the paler one after "|".
mod solar {
    pub const HEADPHONES: &str = "M5.56129 21.8728C6.20632 21.9793 6.52883 22.0326 6.78984 21.9788C7.30414 21.8729 7.72826 21.4938 7.90852 20.9791C8 20.7178 8 20.3763 8 19.6934V15.1871C8 14.6088 8 14.3196 7.93097 14.0899C7.77135 13.5588 7.35457 13.156 6.83579 13.0313C6.61143 12.9775 6.33578 13.0002 5.78447 13.0457C4.82772 13.1247 4.34935 13.1642 3.95934 13.3151C3.06004 13.6629 2.3739 14.4394 2.1131 15.4044C2 15.8229 2 16.3248 2 17.3285V17.514C2 18.5431 2 19.0577 2.12305 19.493C2.36454 20.3475 2.942 21.0543 3.71133 21.437C4.10333 21.632 4.58932 21.7123 5.56129 21.8728ZM18.4387 21.8728C17.7937 21.9793 17.4712 22.0326 17.2102 21.9788C16.6959 21.8729 16.2717 21.4938 16.0915 20.9791C16 20.7178 16 20.3763 16 19.6934V15.1871C16 14.6088 16 14.3196 16.069 14.0899C16.2286 13.5588 16.6454 13.156 17.1642 13.0313C17.3886 12.9775 17.6642 13.0002 18.2155 13.0457C19.1723 13.1247 19.6506 13.1642 20.0407 13.3151C20.94 13.6629 21.6261 14.4394 21.8869 15.4044C22 15.8229 22 16.3248 22 17.3285V17.514C22 18.5431 22 19.0577 21.877 19.493C21.6355 20.3475 21.058 21.0543 20.2887 21.437C19.8967 21.632 19.4107 21.7123 18.4387 21.8728Z|M22 17V12C22 6.47715 17.5228 2 12 2C6.47715 2 2 6.47715 2 12V18";
    pub const MICROPHONE: &str = "M12 16C9.23858 16 7 13.7614 7 11V8C7 5.23858 9.23858 3 12 3C14.7614 3 17 5.23858 17 8V11C17 13.7614 14.7614 16 12 16Z|M13 8L17 8M13 11L17 11M20 10V11C20 15.4183 16.4183 19 12 19M4 10V11C4 15.4183 7.58172 19 12 19M12 19V22";
    pub const SPEAKER: &str = "M16 14C16 16.2091 14.2091 18 12 18C9.79086 18 8 16.2091 8 14C8 11.7909 9.79086 10 12 10C14.2091 10 16 11.7909 16 14ZM10 6H14|M12 22C8.22876 22 6.34315 22 5.17157 20.8284C4 19.6569 4 17.7712 4 14V10C4 6.22876 4 4.34315 5.17157 3.17157C6.34315 2 8.22876 2 12 2C15.7712 2 17.6569 2 18.8284 3.17157C20 4.34315 20 6.22876 20 10V14C20 17.7712 20 19.6569 18.8284 20.8284C17.6569 22 15.7712 22 12 22Z";
    pub const VOLUME: &str = "M1.5 11.9998C1.5 12.3222 1.51299 12.6706 1.53479 13.0282C1.60847 14.237 1.64531 14.8414 1.95854 15.4228C2.24473 15.9539 2.7923 16.4692 3.33988 16.7225C3.93921 16.9998 4.62617 16.9998 6.00008 16.9998C6.51215 16.9998 6.76819 16.9998 7.0162 17.0417C7.26138 17.0831 7.50046 17.1548 7.72795 17.2552C7.95806 17.3567 8.17181 17.4977 8.59932 17.7796L8.81825 17.9239C11.3612 19.6006 12.6327 20.4389 13.7001 20.0747C13.9047 20.0049 14.1028 19.9041 14.2797 19.7797C15.2024 19.1313 15.2725 17.6226 15.4127 14.6052C15.4646 13.4879 15.5 12.5317 15.5 11.9998C15.5 11.4679 15.4646 10.5117 15.4127 9.3944C15.2725 6.37699 15.2024 4.86829 14.2797 4.21984C14.1028 4.09551 13.9047 3.9947 13.7001 3.92487C12.6327 3.56063 11.3612 4.39898 8.81825 6.07566L8.59932 6.22002C8.17181 6.50189 7.95806 6.64283 7.72795 6.74438C7.50046 6.84478 7.26138 6.9165 7.0162 6.95791C6.76819 6.99979 6.51215 6.99979 6.00008 6.99979C4.62617 6.99979 3.93921 6.99979 3.33988 7.27707C2.7923 7.53042 2.24473 8.04563 1.95854 8.57679C1.64531 9.15814 1.60847 9.76255 1.53479 10.9714C1.51299 11.329 1.5 11.6774 1.5 11.9998Z|M20 6C20 6 21.5 7.8 21.5 12C21.5 16.2 20 18 20 18M18 9C18 9 18.5 9.9 18.5 12C18.5 14.1 18 15 18 15";
    pub const WINDOW: &str = "M2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12ZM12 6H12.0001|M2 9.5H9M9 9.5H22M9 9.5V21.9799M9 6H9.0001M6 6H6.0001";
    pub const SEARCH: &str = "M18.5 18.5L22 22|M21 11.5C21 16.7467 16.7467 21 11.5 21C6.2533 21 2 16.7467 2 11.5C2 6.2533 6.2533 2 11.5 2C16.7467 2 21 6.2533 21 11.5Z";
    pub const BACK: &str = "M15 5L9 12L15 19";
    pub const GEAR: &str = "M15 12C15 13.657 13.657 15 12 15C10.343 15 9 13.657 9 12C9 10.343 10.343 9 12 9C13.657 9 15 10.343 15 12Z|M13.765 2.152C13.398 2 12.932 2 12 2C11.068 2 10.602 2 10.235 2.152C9.745 2.355 9.355 2.745 9.152 3.235C9.06 3.458 9.023 3.719 9.009 4.098C8.996 4.655 8.698 5.166 8.219 5.451C7.733 5.723 7.141 5.727 6.652 5.459C6.316 5.281 6.073 5.183 5.832 5.151C5.306 5.082 4.775 5.224 4.354 5.547C4.04 5.79 3.806 6.193 3.34 7C2.874 7.807 2.64 8.21 2.589 8.605C2.52 9.131 2.662 9.663 2.985 10.084C3.133 10.276 3.34 10.437 3.661 10.639C4.134 10.936 4.438 11.442 4.438 12C4.438 12.558 4.134 13.064 3.661 13.36C3.34 13.563 3.132 13.724 2.985 13.916C2.662 14.337 2.52 14.869 2.589 15.395C2.641 15.789 2.874 16.193 3.339 17C3.806 17.807 4.039 18.21 4.354 18.453C4.775 18.776 5.307 18.918 5.833 18.849C6.073 18.817 6.316 18.719 6.652 18.541C7.141 18.273 7.733 18.277 8.219 18.549C8.702 18.829 8.989 19.344 9.009 19.902C9.023 20.282 9.059 20.542 9.152 20.765C9.355 21.255 9.745 21.645 10.235 21.848C10.602 22 11.068 22 12 22C12.932 22 13.398 22 13.765 21.848C14.255 21.645 14.645 21.255 14.848 20.765C14.94 20.542 14.977 20.282 14.991 19.902C15.011 19.344 15.298 18.828 15.781 18.549C16.267 18.277 16.859 18.273 17.348 18.541C17.684 18.719 17.927 18.817 18.167 18.849C18.693 18.918 19.225 18.776 19.646 18.453C19.961 18.211 20.194 17.807 20.66 17C21.126 16.193 21.36 15.79 21.411 15.395C21.48 14.869 21.338 14.337 21.015 13.916C20.867 13.724 20.66 13.563 20.339 13.361C19.863 13.072 19.569 12.557 19.562 12C19.562 11.442 19.866 10.936 20.339 10.64C20.66 10.437 20.868 10.276 21.015 10.084C21.338 9.663 21.48 9.131 21.411 8.605C21.359 8.211 21.126 7.807 20.661 7C20.194 6.193 19.961 5.79 19.646 5.547C19.225 5.224 18.693 5.082 18.167 5.151C17.927 5.183 17.684 5.281 17.347 5.459C16.858 5.726 16.267 5.723 15.781 5.451C15.302 5.166 15.004 4.655 14.991 4.098C14.977 3.718 14.941 3.458 14.848 3.235C14.645 2.745 14.255 2.355 13.765 2.152Z";
}
/// The Return key's arrow, on the same 24 by 24 grid.
const RETURN: &str = "M19 6V13H5M10 8L5 13L10 18";
/// The window of the new design in the small picture of it, which is 160 by 84.
const SHELL: &str =
    "M30 76H130C126.667 76 125 74.333 125 71V34C125 28.667 122.333 26 117 26H43C37.667 26 35 28.667 35 34V71C35 74.333 33.333 76 30 76Z";

#[derive(Debug, PartialEq)]
enum Segment {
    Move(f32, f32),
    Line(f32, f32),
    Curve([f32; 6]),
    Close,
}

/// Reads the few SVG path commands the icons use, and stops at any other.
fn segments(path: &str) -> Vec<Segment> {
    let mut found = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let mut rest = path;
    while let Some(command) = rest.chars().next() {
        let body = &rest[command.len_utf8()..];
        let end = body.find(|c: char| c.is_alphabetic()).unwrap_or(body.len());
        let numbers: Vec<f32> = body[..end].split_whitespace().filter_map(|n| n.parse().ok()).collect();
        rest = &body[end..];
        let segment = match (command, &numbers[..]) {
            ('M', &[a, b]) => Segment::Move(a, b),
            ('L', &[a, b]) => Segment::Line(a, b),
            ('H', &[a]) => Segment::Line(a, y),
            ('V', &[b]) => Segment::Line(x, b),
            ('C', &[a, b, c, d, e, f]) => Segment::Curve([a, b, c, d, e, f]),
            ('Z', &[]) => Segment::Close,
            _ => break,
        };
        // H and V keep the other coordinate of the last point
        if let Segment::Move(a, b) | Segment::Line(a, b) | Segment::Curve([.., a, b]) = segment {
            (x, y) = (a, b);
        }
        found.push(segment);
    }
    found
}

// the measures of the window, in 96ths of an inch, as on the Mac
/// How far the window curves out into the edge of the screen on each side. Its shadow needs no more room.
const EAR: f32 = 24.0;
const RADIUS: f32 = 32.0;
const COLUMNS: usize = 3;
const GAP: f32 = 10.0;
/// Between two groups, and the header of one with the space below it.
const GROUP: f32 = 22.0;
const HEADER: f32 = 18.0;
const BELOW: f32 = 8.0;
const BIG: f32 = 136.0;
const SMALL: f32 = 56.0;
/// Room for the picture and words in place of the cards when there is no device.
const EMPTY: f32 = 176.0;

/// Where a card is, from the top left of all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// How far the cards are scrolled: as before, or as little further as shows the one given. Its header,
/// which starts at `top`, comes along if there is room for both.
fn scrolled(places: &[Place], view: f32, before: f32, card: Option<(Place, f32)>) -> f32 {
    let shown = card.map_or(before, |(card, top)| before.min(top).max(card.y + card.height - view).min(card.y));
    let end = places.iter().map(|card| card.y + card.height).fold(0.0, f32::max);
    shown.min(end - view).max(0.0)
}

/// What to say when a person starts the program, before the window opens.
#[derive(Debug, PartialEq)]
enum Greeting {
    /// Whether to start with Windows. Only once, as the menu has it too.
    Ask,
    /// That the file has to move first, because Windows will empty the folder it is in.
    Move,
    Nothing,
}

fn greeting(is_temporary: bool, starts: bool, turned_off: bool, was_asked: bool) -> Greeting {
    match (is_temporary, starts || turned_off || was_asked) {
        (true, _) => Greeting::Move,
        (false, true) => Greeting::Nothing,
        (false, false) => Greeting::Ask,
    }
}

/// Whether a file is somewhere in a folder, for Windows, where capitals make no difference.
fn is_inside(file: &str, folder: &str) -> bool {
    let (file, folder) = (file.to_lowercase(), folder.to_lowercase());
    file.strip_prefix(folder.trim_end_matches('\\')).is_some_and(|rest| rest.starts_with('\\'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Output,
    Input,
}

impl Side {
    fn title(self) -> &'static str {
        if self == Side::Output { "Output" } else { "Input" }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Device {
    id: String,
    side: Side,
    name: String,
    headphones: bool,
    current: bool,
    /// In percent, for an output that has one.
    volume: Option<u8>,
    muted: bool,
}

/// Whether Windows' form of a device (EndpointFormFactor) is headphones, 3, or a headset, 5. All others,
/// such as speakers, line out, digital out, a screen, or one it does not know, get the speaker.
fn is_headphones(form: Option<u32>) -> bool {
    matches!(form, Some(3 | 5))
}

impl Device {
    fn icon(&self) -> &'static str {
        match self.side {
            Side::Input => solar::MICROPHONE,
            Side::Output if self.headphones => solar::HEADPHONES,
            Side::Output => solar::SPEAKER,
        }
    }

    /// How full the volume bar is, in percent.
    fn level(&self) -> Option<u8> {
        if self.muted { Some(0) } else { self.volume }
    }

    /// What a screen reader says for the row.
    fn label(&self, in_use: bool) -> String {
        let mut label = format!("{}, {}", self.name, self.side.title());
        if in_use {
            label += ", in use";
        }
        if self.muted {
            label += ", muted";
        } else if let Some(volume) = self.volume {
            label += &format!(", volume {volume}%");
        }
        label
    }
}

/// A program with sound open. All its processes count as one, and are looked up again before
/// anything is set, because Windows gives the number of an ended process to another program.
#[derive(Clone, Debug, PartialEq)]
struct App {
    /// Its package or file, which tells it apart from another of the same name.
    key: String,
    name: String,
    /// The device chosen for it alone; none follows the computer's default.
    output: Option<String>,
    /// Its file or package as Windows writes it, to read its icon from.
    place: String,
    store: bool,
    icon: Option<Icon>,
}

/// Mixes the colours of a picture with their transparency, as Direct2D wants them.
fn mix(pixels: &mut [u32]) {
    for pixel in pixels {
        let solid = *pixel >> 24;
        let part = |shift: u32| ((*pixel >> shift & 255) * solid / 255) << shift;
        *pixel = solid << 24 | part(16) | part(8) | part(0);
    }
}

/// Whether that can have been done already: a mixed colour is never above its transparency.
fn is_mixed(pixels: &[u32]) -> bool {
    pixels.iter().all(|pixel| [16, 8, 0].iter().all(|shift| pixel >> shift & 255 <= pixel >> 24))
}

/// A square picture in the very size it is drawn, its colours mixed with their transparency.
#[derive(Clone, PartialEq)]
struct Icon {
    side: usize,
    pixels: Vec<u32>,
}

impl std::fmt::Debug for Icon {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(to, "Icon of {}", self.side)
    }
}

impl Icon {
    /// Every new pixel is the average of the part of the picture it covers. None if nothing shows.
    fn new(pixels: &[u32], from: usize, side: usize) -> Option<Icon> {
        let step = from as f32 / side as f32;
        // the old pixels under a new one, and how much of each
        let under = |n: usize| {
            let (start, end) = (n as f32 * step, (n + 1) as f32 * step);
            (start as usize..(end.ceil() as usize).min(from)).map(move |at| (at, end.min(at as f32 + 1.0) - start.max(at as f32)))
        };
        let mut small = Vec::with_capacity(side * side);
        for y in 0..side {
            for x in 0..side {
                let mut sums = [0.0f32; 4];
                for (row, high) in under(y) {
                    for (column, wide) in under(x) {
                        let bytes = pixels[row * from + column].to_le_bytes();
                        sums.iter_mut().zip(bytes).for_each(|(sum, byte)| *sum += byte as f32 * high * wide);
                    }
                }
                small.push(u32::from_le_bytes(sums.map(|sum| (sum / (step * step)).round() as u8)));
            }
        }
        small.iter().any(|pixel| pixel >> 24 != 0).then_some(Icon { side, pixels: small })
    }
}

/// How Windows writes a device's id where it keeps the choice for an app.
const PACKED: (&str, &str) = (r"\\?\SWD#MMDEVAPI#", "#{e6327cad-dcec-4949-ae8a-991e976a79d2}");

fn pack(id: &str) -> String {
    format!("{}{id}{}", PACKED.0, PACKED.1)
}

fn unpack(text: &str) -> Option<String> {
    // without its case, which Windows does not promise to keep
    let id = text.get(PACKED.0.len()..text.len().checked_sub(PACKED.1.len())?)?;
    pack(id).eq_ignore_ascii_case(text).then(|| id.to_lowercase())
}

/// The program file in a sound session's identifier, "device|\Device\...\game.exe%b{...}".
/// It is there even for a process Windows does not let this one look at.
fn session_file(identifier: &str) -> Option<&str> {
    let (file, _) = identifier.split_once('|')?.1.split_once("%b")?;
    file.contains('\\').then_some(file)
}

fn file_name(path: &str) -> &str {
    let name = path.rsplit('\\').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The name an app gave its sound, if all of it has the same. Programs that share a host, such as
/// WebView2, do not, and then the host's own name is the honest one.
fn shared_name(names: &[String]) -> Option<&str> {
    // "@" starts a place in a file where Windows would look the name up
    let mut given = names.iter().map(|name| name.trim()).filter(|name| !name.is_empty() && !name.starts_with('@'));
    let first = given.next()?;
    given.all(|name| name == first).then_some(first)
}

/// Where a key moves the highlight: along the cards, or from line to line.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Next,
    Previous,
    Down,
    Up,
}

/// The cards under one header.
struct Group {
    /// The row with the header.
    heading: usize,
    /// The rows with the cards, three in a line.
    lines: Vec<Vec<usize>>,
    /// Of each card.
    height: f32,
}

/// Only outputs are large, and only up to three of them.
fn card_height(outputs: usize) -> f32 {
    if outputs <= COLUMNS { BIG } else { SMALL }
}

enum Row {
    /// The speakers for an app have one too, but there only screen readers get it.
    Heading(String),
    /// A place in the list's devices.
    Device(usize),
    /// A place in the list's apps.
    App(usize),
    /// An app's choice to follow the computer.
    Default,
    Message(String),
}

/// The rows on show and the highlighted one, which is always one that can be chosen.
struct List {
    devices: Vec<Device>,
    apps: Vec<App>,
    /// The app a speaker is being chosen for, in the second view.
    picking: Option<usize>,
    search: String,
    rows: Vec<Row>,
    chosen: Option<usize>,
}

impl List {
    fn new(devices: Vec<Device>, apps: Vec<App>) -> List {
        let mut list = List { devices, apps, picking: None, search: String::new(), rows: Vec::new(), chosen: None };
        list.build();
        list.chosen = list.likely();
        list
    }

    fn app(&self) -> Option<&App> {
        self.apps.get(self.picking?)
    }

    fn build(&mut self) {
        let search = self.search.to_lowercase();
        let matches = |name: &str, kind: &str| {
            let text = format!("{name} {kind}").to_lowercase();
            search.split_whitespace().all(|word| text.contains(word))
        };
        let devices = |side: Side| {
            let shown =
                |(n, device): (usize, &Device)| (device.side == side && matches(&device.name, side.title())).then_some(Row::Device(n));
            self.devices.iter().enumerate().filter_map(shown).collect::<Vec<_>>()
        };
        let sections = if let Some(app) = self.app() {
            let follow = matches("Default", "").then_some(Row::Default);
            vec![(app.name.clone(), follow.into_iter().chain(devices(Side::Output)).collect())]
        } else {
            let apps = self.apps.iter().enumerate().filter(|(_, app)| matches(&app.name, "Apps")).map(|(n, _)| Row::App(n));
            vec![
                (Side::Output.title().into(), devices(Side::Output)),
                (Side::Input.title().into(), devices(Side::Input)),
                ("Apps".into(), apps.collect()),
            ]
        };
        let mut rows = Vec::new();
        for (title, section) in sections {
            if !section.is_empty() {
                rows.push(Row::Heading(title));
                rows.extend(section);
            }
        }
        if rows.is_empty() {
            rows.push(Row::Message(if self.is_bare() {
                "Plug in a speaker or headphones".into()
            } else {
                format!("Nothing called \u{201c}{}\u{201d}", self.search)
            }));
        }
        self.rows = rows;
    }

    /// Whether there is nothing to choose, whatever the search.
    fn is_bare(&self) -> bool {
        self.devices.is_empty() && self.picking.is_none()
    }

    fn is_app(&self, row: usize) -> bool {
        matches!(self.rows.get(row), Some(Row::App(_)))
    }

    /// Whether the headers are drawn. A single group is known by the name beside the way back.
    fn has_headers(&self) -> bool {
        self.picking.is_none()
    }

    fn groups(&self) -> Vec<Group> {
        let headings = (0..self.rows.len()).filter(|&row| matches!(self.rows[row], Row::Heading(_)));
        let group = |heading: usize| {
            let cards: Vec<usize> = (heading + 1..self.rows.len()).take_while(|&row| self.key(row).is_some()).collect();
            let output = |row: usize| match self.rows[row] {
                Row::Device(n) => self.devices[n].side == Side::Output,
                Row::Default => true,
                _ => false,
            };
            let height = if output(heading + 1) { card_height(cards.len()) } else { SMALL };
            Group { heading, lines: cards.chunks(COLUMNS).map(<[_]>::to_vec).collect(), height }
        };
        headings.map(group).collect()
    }

    /// Where every row is drawn. A message has all the room there is.
    fn places(&self, width: f32, view: f32) -> Vec<Place> {
        let mut places = vec![Place::default(); self.rows.len()];
        if let [Row::Message(_)] = self.rows[..] {
            places[0] = Place { width, height: view, ..Default::default() };
        }
        let wide = (width - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
        let mut y = 0.0;
        for group in self.groups() {
            if self.has_headers() {
                places[group.heading] = Place { x: 0.0, y, width, height: HEADER };
                y += HEADER + BELOW;
            }
            for line in group.lines {
                for (column, row) in line.into_iter().enumerate() {
                    places[row] = Place { x: column as f32 * (wide + GAP), y, width: wide, height: group.height };
                }
                y += group.height + GAP;
            }
            y += GROUP - GAP;
        }
        places
    }

    /// A card and where its header starts, if it is in the first line under it.
    fn with_header(&self, places: &[Place], row: usize) -> Option<(Place, f32)> {
        let card = *places.get(row)?;
        let group = self.groups().into_iter().find(|group| group.lines[0].contains(&row));
        Some((card, group.filter(|_| self.has_headers()).map_or(card.y, |group| places[group.heading].y)))
    }

    /// The room the cards need. It is for every device and that many apps, so the window keeps its size
    /// while you type, unless fewer but larger cards need more.
    fn height(&self, apps: usize) -> f32 {
        if self.is_bare() {
            return EMPTY;
        }
        let count = |side: Side| self.devices.iter().filter(|d| d.side == side).count();
        let outputs = count(Side::Output) + self.picking.is_some() as usize;
        let others = if self.picking.is_some() { [0, 0] } else { [count(Side::Input), apps] };
        let header = if self.has_headers() { HEADER + BELOW } else { 0.0 };
        let mut all = -GROUP;
        for (cards, height) in [(outputs, card_height(outputs)), (others[0], SMALL), (others[1], SMALL)] {
            if cards > 0 {
                all += GROUP + header + cards.div_ceil(COLUMNS) as f32 * (height + GAP) - GAP;
            }
        }
        // a message takes what there is
        let shown = if matches!(self.rows[..], [Row::Message(_)]) { Vec::new() } else { self.places(0.0, 0.0) };
        shown.iter().map(|card| card.y + card.height).fold(all, f32::max)
    }

    /// What tells a row apart when the rows change; none for one that cannot be chosen.
    fn key(&self, row: usize) -> Option<&str> {
        match self.rows.get(row)? {
            Row::Device(n) => Some(&self.devices[*n].id),
            Row::App(n) => Some(&self.apps[*n].key),
            Row::Default => Some(""),
            Row::Heading(_) | Row::Message(_) => None,
        }
    }

    fn current(&self) -> Option<&Row> {
        self.rows.get(self.chosen?)
    }

    /// Whether the row is the choice now in force: the computer's, or in the second view the app's.
    fn in_use(&self, row: usize) -> bool {
        match (self.rows.get(row), self.app()) {
            (Some(Row::Device(n)), None) => self.devices[*n].current,
            (Some(Row::Device(n)), Some(app)) => app.output.as_ref().is_some_and(|id| id.eq_ignore_ascii_case(&self.devices[*n].id)),
            (Some(Row::Default), Some(app)) => app.output.is_none(),
            _ => false,
        }
    }

    /// The name of the speaker an app is set to.
    fn speaker(&self, app: &App) -> &str {
        match &app.output {
            None => "Default",
            Some(id) => self.devices.iter().find(|d| d.id.eq_ignore_ascii_case(id)).map_or("Not connected", |d| &d.name),
        }
    }

    /// What a screen reader says for the row.
    fn label(&self, row: usize) -> String {
        match &self.rows[row] {
            Row::Heading(text) | Row::Message(text) => text.clone(),
            Row::Device(n) => self.devices[*n].label(self.in_use(row)),
            Row::App(n) => format!("{}, App, set to {}", self.apps[*n].name, self.speaker(&self.apps[*n])),
            Row::Default if self.in_use(row) => "Default, in use".into(),
            Row::Default => "Default".into(),
        }
    }

    fn find(&self, wanted: impl Fn(usize) -> bool) -> Option<usize> {
        (0..self.rows.len()).find(|&row| self.key(row).is_some() && wanted(row))
    }

    /// The first output not in use, so opening the window and pressing Return swaps between two.
    fn likely(&self) -> Option<usize> {
        let output = |row: usize| match self.rows[row] {
            Row::Device(n) => self.devices[n].side == Side::Output,
            _ => self.picking.is_some(),
        };
        self.find(|row| output(row) && !self.in_use(row)).or_else(|| self.find(|_| true))
    }

    fn filter(&mut self, search: String) {
        self.search = search;
        self.build();
        self.chosen = self.find(|_| true);
    }

    /// Moves the highlight, around the ends too. Between lines it stays in its column as far as the line goes.
    fn step(&mut self, step: Step) {
        let mut lines: Vec<Vec<usize>> = self.groups().into_iter().flat_map(|group| group.lines).collect();
        if matches!(step, Step::Next | Step::Previous) {
            lines = lines.concat().into_iter().map(|row| vec![row]).collect();
        }
        let column = |line: &Vec<usize>| line.iter().position(|&row| Some(row) == self.chosen);
        let Some((at, column)) = lines.iter().enumerate().find_map(|(at, line)| Some((at, column(line)?))) else {
            return;
        };
        let by = if matches!(step, Step::Next | Step::Down) { 1 } else { lines.len() - 1 };
        let next = &lines[(at + by) % lines.len()];
        self.chosen = Some(next[column.min(next.len() - 1)]);
    }

    /// Takes new devices or apps, keeping the highlight where it was if that is still there.
    fn change(&mut self, change: impl FnOnce(&mut List)) {
        let kept = self.chosen.and_then(|row| self.key(row)).map(str::to_owned);
        change(self);
        self.build();
        self.chosen = self.find(|row| kept.is_some() && self.key(row) == kept.as_deref()).or_else(|| self.likely());
    }

    /// Shows the speakers for an app, or with none goes back to the app it was showing them for.
    fn pick(&mut self, app: Option<usize>) {
        let before = self.app().map(|app| app.key.clone());
        self.picking = app;
        self.search.clear();
        self.build();
        self.chosen = self.find(|row| before.is_some() && self.key(row) == before.as_deref()).or_else(|| self.likely());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, side: Side, current: bool) -> Device {
        Device { id: id.into(), side, name: format!("Studio {id}"), headphones: false, current, volume: Some(40), muted: false }
    }

    fn plain(devices: Vec<Device>) -> List {
        List::new(devices, vec![])
    }

    fn app(name: &str, output: Option<&str>) -> App {
        App { key: name.to_lowercase(), name: name.into(), output: output.map(Into::into), place: String::new(), store: false, icon: None }
    }

    fn with_apps() -> List {
        List::new(list().devices, vec![app("Chrome", None), app("Racing Game", Some("B")), app("Spotify", Some("gone"))])
    }

    fn list() -> List {
        plain(vec![device("a", Side::Output, true), device("b", Side::Output, false), device("c", Side::Input, true)])
    }

    fn chosen(list: &List) -> &str {
        list.chosen.and_then(|row| list.key(row)).unwrap_or("nothing")
    }

    #[test]
    fn starts_on_the_first_output_not_in_use() {
        assert_eq!(chosen(&list()), "b");
        assert_eq!(chosen(&plain(vec![device("a", Side::Output, true), device("c", Side::Input, false)])), "a");
        assert_eq!(chosen(&plain(vec![device("c", Side::Input, true)])), "c");
        assert!(plain(vec![]).current().is_none());
    }

    #[test]
    fn moves_past_headings_and_wraps() {
        let mut list = list();
        let mut seen = String::new();
        for _ in 0..3 {
            list.step(Step::Next);
            seen += chosen(&list);
        }
        list.step(Step::Next);
        list.step(Step::Previous);
        list.step(Step::Previous);
        assert_eq!((seen.as_str(), chosen(&list)), ("cab", "a"));
        let mut empty = plain(vec![]);
        empty.step(Step::Next);
        assert!(empty.current().is_none());
    }

    #[test]
    fn moves_between_lines_in_the_same_column() {
        let mut list = with_apps();
        // a and b, then c, then the three apps
        let mut seen = Vec::new();
        for step in [Step::Down, Step::Down, Step::Next, Step::Next, Step::Down, Step::Up, Step::Previous, Step::Down, Step::Up] {
            list.step(step);
            seen.push(chosen(&list).to_owned());
        }
        assert_eq!(seen, ["c", "chrome", "racing game", "spotify", "b", "racing game", "chrome", "a", "chrome"]);
        list.filter("game".into());
        list.step(Step::Down);
        assert_eq!(chosen(&list), "racing game");
    }

    #[test]
    fn lays_out_the_groups() {
        let mut list = with_apps();
        let places = list.places(320.0, 500.0);
        let card = |x: f32, y: f32, height: f32| Place { x, y, width: 100.0, height };
        let header = |y: f32| Place { x: 0.0, y, width: 320.0, height: HEADER };
        assert_eq!(places[..3], [header(0.), card(0., 26., BIG), card(110., 26., BIG)]);
        // 22 below the first group, and 8 between a header and its cards
        assert_eq!(places[3..5], [header(184.), card(0., 210., SMALL)]);
        assert_eq!(places[5..], [header(288.), card(0., 314., SMALL), card(110., 314., SMALL), card(220., 314., SMALL)]);
        assert_eq!((list.height(3), list.height(4), list.height(0)), (370.0, 436.0, 370.0));

        // inputs do not make the outputs small, but a fourth output does
        for id in ["d", "e", "f", "g"] {
            list.change(|l| l.devices.push(device(id, Side::Input, false)));
        }
        assert_eq!((list.places(320.0, 500.0)[1].height, list.height(3)), (BIG, 436.0));
        for id in ["h", "i"] {
            list.change(|l| l.devices.push(device(id, Side::Output, false)));
        }
        assert_eq!((list.places(320.0, 500.0)[1].height, list.height(0)), (SMALL, 422.0));

        // fewer cards are large again, and must fit
        list.apps.clear();
        list.devices.retain(|d| d.side == Side::Output);
        list.filter(String::new());
        assert_eq!(list.height(0), 148.0);
        list.filter("a".into());
        assert_eq!((list.groups().len(), list.height(0)), (1, 162.0));

        list.filter("nothing".into());
        assert_eq!(list.places(320.0, 90.0), [Place { width: 320.0, height: 90.0, ..Default::default() }]);
        // no app, but its choice and the two outputs, without a header
        let mut list = with_apps();
        list.pick(Some(0));
        assert_eq!((list.height(3), list.places(320.0, 500.0)[1].y), (BIG, 0.0));
        assert_eq!((plain(vec![]).height(0), plain(vec![]).label(0).as_str()), (EMPTY, "Plug in a speaker or headphones"));
    }

    #[test]
    fn scrolls_no_further_than_needed() {
        let list = with_apps();
        let places = list.places(320.0, 100.0);
        // the cards are 370 high, and on a small screen the view may be lower
        let to = |view: f32, before: f32, row: usize| scrolled(&places, view, before, list.with_header(&places, row));
        // the first line of a group brings its header along
        assert_eq!((to(200.0, 300.0, 1), to(200.0, 0.0, 1), to(200.0, 0.0, 4)), (0.0, 0.0, 66.0));
        assert_eq!((to(200.0, 0.0, 6), to(200.0, 170.0, 4)), (170.0, 170.0));
        // unless there is no room for both; then the card counts
        assert_eq!((to(60.0, 0.0, 6), to(60.0, 370.0, 4)), (310.0, 206.0));
        assert_eq!(to(30.0, 0.0, 4), 210.0);
        // the wheel stops at both ends
        assert_eq!((scrolled(&places, 200.0, 900.0, None), scrolled(&places, 200.0, -5.0, None)), (170.0, 0.0));
        assert_eq!(scrolled(&places, 500.0, 40.0, None), 0.0);
        // no header to bring along in a second line
        let mut list = with_apps();
        list.change(|l| l.apps.push(app("Zoom", None)));
        let places = list.places(320.0, 100.0);
        assert_eq!(list.with_header(&places, 9), Some((places[9], places[9].y)));
    }

    #[test]
    fn filters_by_every_word() {
        let mut list = list();
        list.filter("  STUDIO in".into());
        assert_eq!((list.rows.len(), chosen(&list)), (2, "c"));
        list.filter("nothing".into());
        assert!(matches!(&list.rows[..], [Row::Message(_)]) && list.current().is_none());
        list.filter(String::new());
        assert_eq!((list.rows.len(), chosen(&list)), (5, "a"));
    }

    #[test]
    fn keeps_the_highlight_when_devices_change() {
        let mut list = list();
        list.step(Step::Next);
        list.change(|l| l.devices = vec![device("a", Side::Output, true), device("c", Side::Input, true)]);
        assert_eq!(chosen(&list), "c");
        list.change(|l| l.devices = vec![device("a", Side::Output, true)]);
        assert_eq!(chosen(&list), "a");
        list.change(|l| l.devices.clear());
        assert!(list.current().is_none());
    }

    #[test]
    fn apps_come_last_and_change_nothing_before_them() {
        let mut list = with_apps();
        assert_eq!((list.rows.len(), chosen(&list)), (9, "b"));
        list.step(Step::Next);
        list.step(Step::Next);
        assert_eq!(chosen(&list), "chrome");
        let labels: Vec<String> = (6..9).map(|row| list.label(row)).collect();
        assert_eq!(labels, ["Chrome, App, set to Default", "Racing Game, App, set to Studio b", "Spotify, App, set to Not connected"]);
        list.filter("app game".into());
        assert_eq!((list.rows.len(), chosen(&list)), (2, "racing game"));
        list.filter("nothing".into());
        assert_eq!(list.label(0), "Nothing called \u{201c}nothing\u{201d}");
    }

    #[test]
    fn apps_that_come_later_move_nothing() {
        let mut list = list();
        list.step(Step::Next);
        let before = list.chosen;
        list.change(|l| l.apps = with_apps().apps);
        assert_eq!((list.chosen, chosen(&list), list.rows.len()), (before, "c", 9));

        list.apps.clear();
        list.filter("chrome".into());
        assert!(list.current().is_none());
        list.change(|l| l.apps = with_apps().apps);
        assert_eq!((list.search.as_str(), list.rows.len(), chosen(&list)), ("chrome", 2, "chrome"));
    }

    #[test]
    fn shrinks_an_icon_evenly() {
        let (red, half, none) = (0xfefe_0000, 0x7f7f_0000, 0);
        let same = Icon::new(&[red, none, none, red], 2, 2).unwrap();
        assert_eq!(same.pixels, [red, none, none, red]);
        assert_eq!(Icon::new(&[red, none, none, red], 2, 1).unwrap().pixels, [half]);
        // the middle one of three covers half of each of its neighbours in four
        let wide: Vec<u32> = (0..16).map(|n| if n % 4 < 2 { red } else { none }).collect();
        assert_eq!(Icon::new(&wide, 4, 3).unwrap().pixels[..3], [red, half, none]);
        let plain = Icon::new(&[red; 48 * 48], 48, 30).unwrap();
        assert!(plain.pixels.len() == 900 && plain.pixels.iter().all(|pixel| *pixel == red));
        assert_eq!(Icon::new(&[none; 4], 2, 1), None);
    }

    #[test]
    fn mixes_colours_with_their_transparency() {
        let mut pixels = [0xff10_2030, 0x80ff_ff00, 0x00ff_ffff];
        assert!(!is_mixed(&pixels));
        mix(&mut pixels);
        assert_eq!(pixels, [0xff10_2030, 0x8080_8000, 0]);
        assert!(is_mixed(&pixels));
    }

    #[test]
    fn uses_the_name_all_the_sound_of_an_app_has() {
        let shared = |names: &[&str]| shared_name(&names.iter().map(|name| name.to_string()).collect::<Vec<_>>()).map(str::to_owned);
        assert_eq!(shared(&["", "Music ", "Music", "@%SystemRoot%\\x.dll,-1"]).as_deref(), Some("Music"));
        assert_eq!(shared(&["Music", "Chat"]), None);
        assert_eq!(shared(&[""]), None);
    }

    #[test]
    fn picks_a_speaker_for_an_app_and_goes_back() {
        let mut list = with_apps();
        list.pick(Some(1));
        let labels: Vec<String> = (0..list.rows.len()).map(|row| list.label(row)).collect();
        assert_eq!(labels, ["Racing Game", "Default", "Studio a, Output, volume 40%", "Studio b, Output, in use, volume 40%"]);
        assert_eq!(chosen(&list), "");
        list.filter("default".into());
        assert_eq!((list.rows.len(), chosen(&list)), (2, ""));
        list.pick(None);
        assert_eq!((list.rows.len(), chosen(&list), list.search.as_str()), (9, "racing game", ""));
        list.pick(Some(0));
        assert_eq!((list.label(1).as_str(), chosen(&list)), ("Default, in use", "a"));
        // its speakers can go away meanwhile
        list.change(|l| l.devices = vec![device("c", Side::Input, true)]);
        assert_eq!((list.rows.len(), chosen(&list)), (2, ""));
    }

    #[test]
    fn packs_and_unpacks_ids() {
        let id = "{0.0.0.00000000}.{a9b8c7d6-0000-1111-2222-333344445555}";
        let packed = r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{a9b8c7d6-0000-1111-2222-333344445555}#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
        assert_eq!(pack(id), packed);
        assert_eq!(unpack(&packed.to_uppercase()).as_deref(), Some(id));
        for other in ["", id, "\u{fc}\u{fc}"] {
            assert_eq!(unpack(other), None);
        }
    }

    #[test]
    fn finds_the_file_of_a_session() {
        let file = r"\Device\HarddiskVolume3\Games\Racing.Game.exe";
        assert_eq!(session_file(&format!("{{0.0.0.00000000}}.{{1}}|{file}%b{{2}}")), Some(file));
        assert_eq!(file_name(file), "Racing.Game");
        assert_eq!(session_file("{0.0.0.00000000}.{1}|#%b{2}"), None);
        assert_eq!(session_file(""), None);
    }

    #[test]
    fn asks_once_and_only_for_a_file_that_stays() {
        assert_eq!(greeting(false, false, false, false), Greeting::Ask);
        for (starts, turned_off, was_asked) in [(true, false, false), (false, true, false), (false, false, true), (true, true, true)] {
            assert_eq!(greeting(false, starts, turned_off, was_asked), Greeting::Nothing);
            assert_eq!(greeting(true, starts, turned_off, was_asked), Greeting::Move);
        }
        assert_eq!(greeting(true, false, false, false), Greeting::Move);
    }

    #[test]
    fn finds_a_file_in_a_folder() {
        let temporary = r"\\?\C:\Users\Ama\AppData\Local\Temp";
        assert!(is_inside(r"\\?\C:\Users\Ama\AppData\Local\Temp\Temp1_Audio.zip\Audio Switch.exe", temporary));
        assert!(is_inside(r"\\?\c:\users\AMA\appdata\local\temp\a.exe", &format!("{temporary}\\")));
        assert!(!is_inside(r"\\?\C:\Users\Ama\AppData\Local\Temporary\a.exe", temporary));
        assert!(!is_inside(r"\\?\C:\Users\Ama\Downloads\Audio Switch.exe", temporary));
    }

    #[test]
    fn icons_say_what_a_device_is() {
        let icon = |side, form| Device { headphones: is_headphones(form), ..device("a", side, false) }.icon();
        // in Windows' order: network, speakers, line, headphones, microphone, headset, handset, digital, SPDIF, screen, unknown
        for form in (0..=11).map(Some).chain([None]) {
            let right = if matches!(form, Some(3 | 5)) { solar::HEADPHONES } else { solar::SPEAKER };
            assert_eq!(icon(Side::Output, form), right, "{form:?}");
            assert_eq!(icon(Side::Input, form), solar::MICROPHONE, "{form:?}");
        }
    }

    #[test]
    fn labels_say_what_the_row_shows() {
        let mut device = device("a", Side::Output, true);
        assert_eq!(device.label(true), "Studio a, Output, in use, volume 40%");
        device.muted = true;
        assert_eq!(device.label(false), "Studio a, Output, muted");
    }

    #[test]
    fn reads_every_icon_to_its_end() {
        use Segment::*;
        assert_eq!(
            segments("M1 2H3V4L5 6C1 2 3 4 5 6Z"),
            [Move(1., 2.), Line(3., 2.), Line(3., 4.), Line(5., 6.), Curve([1., 2., 3., 4., 5., 6.]), Close]
        );
        assert_eq!(segments("M1 2Q3"), [Move(1., 2.)]);
        let icons = [solar::HEADPHONES, solar::MICROPHONE, solar::SPEAKER, solar::VOLUME, solar::WINDOW, solar::SEARCH, solar::BACK];
        for icon in icons.into_iter().chain([solar::GEAR, RETURN, SHELL]) {
            for line in icon.split('|') {
                let found = segments(line);
                assert_eq!(found.len(), line.chars().filter(|c| c.is_alphabetic()).count());
                assert!(matches!(found[0], Move(..)));
            }
        }
    }
}
