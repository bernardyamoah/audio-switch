//! Picks the sound output or microphone from a small window, opened with Ctrl + Alt + O.
//! This file holds what needs no Windows, so its tests run anywhere.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(any(not(windows), feature = "demo"), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod icon;
#[cfg(all(test, windows, not(feature = "demo")))]
mod player;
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
}
/// The Return key's arrow, on the same 24 by 24 grid.
const RETURN: &str = "M19 6V13H5M10 8L5 13L10 18";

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

impl Device {
    fn icon(&self) -> &'static str {
        match self.side {
            Side::Input => solar::MICROPHONE,
            Side::Output if self.headphones => solar::HEADPHONES,
            Side::Output => solar::SPEAKER,
        }
    }

    fn level(&self) -> Option<String> {
        if self.muted { Some("Muted".into()) } else { self.volume.map(|v| format!("{v}%")) }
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

enum Row {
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
            rows.push(Row::Message(if self.devices.is_empty() {
                "No sound device was found.".into()
            } else if self.apps.is_empty() || self.picking.is_some() {
                format!("No device matches \u{201c}{}\u{201d}", self.search)
            } else {
                format!("No device or app matches \u{201c}{}\u{201d}", self.search)
            }));
        }
        self.rows = rows;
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

    /// What Return does, for the bar.
    fn action(&self) -> Option<String> {
        Some(match (self.current()?, self.app()) {
            (_, Some(app)) => format!("Use for {}", app.name),
            (Row::App(_), None) => "Choose speaker".into(),
            (Row::Device(n), None) => format!("Use for {}", self.devices[*n].side.title()),
            _ => return None,
        })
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

    /// Moves the highlight one place down or up, past headings and around the ends.
    fn step(&mut self, down: bool) {
        let places: Vec<usize> = (0..self.rows.len()).filter(|&row| self.key(row).is_some()).collect();
        let Some(at) = places.iter().position(|&row| Some(row) == self.chosen) else {
            return;
        };
        let next = if down { at + 1 } else { at + places.len() - 1 };
        self.chosen = Some(places[next % places.len()]);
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
            list.step(true);
            seen += chosen(&list);
        }
        list.step(true);
        list.step(false);
        list.step(false);
        assert_eq!((seen.as_str(), chosen(&list)), ("cab", "a"));
        let mut empty = plain(vec![]);
        empty.step(true);
        assert!(empty.current().is_none());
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
        list.step(true);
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
        assert_eq!(list.action().as_deref(), Some("Use for Output"));
        list.step(true);
        list.step(true);
        assert_eq!((chosen(&list), list.action().as_deref()), ("chrome", Some("Choose speaker")));
        let labels: Vec<String> = (6..9).map(|row| list.label(row)).collect();
        assert_eq!(labels, ["Chrome, App, set to Default", "Racing Game, App, set to Studio b", "Spotify, App, set to Not connected"]);
        list.filter("app game".into());
        assert_eq!((list.rows.len(), chosen(&list)), (2, "racing game"));
        list.filter("nothing".into());
        assert!(list.label(0).starts_with("No device or app matches"));
    }

    #[test]
    fn apps_that_come_later_move_nothing() {
        let mut list = list();
        list.step(true);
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
        assert_eq!((chosen(&list), list.action().as_deref()), ("", Some("Use for Racing Game")));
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
        for icon in [solar::HEADPHONES, solar::MICROPHONE, solar::SPEAKER, solar::VOLUME, solar::WINDOW, RETURN] {
            for line in icon.split('|') {
                let found = segments(line);
                assert_eq!(found.len(), line.chars().filter(|c| c.is_alphabetic()).count());
                assert!(matches!(found[0], Move(..)));
            }
        }
    }
}
