//! Picks the sound output or microphone from a small window, opened with Ctrl + Alt + O.
//! This file holds what needs no Windows, so its tests run anywhere.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod sound;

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
    fn label(&self) -> String {
        let mut label = format!("{}, {}", self.name, self.side.title());
        if self.current {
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

enum Row {
    Heading(Side),
    /// A place in the list's devices.
    Device(usize),
    Message(String),
}

/// The rows on show and the highlighted one, which is always a device.
struct List {
    devices: Vec<Device>,
    search: String,
    rows: Vec<Row>,
    chosen: Option<usize>,
}

impl List {
    fn new(devices: Vec<Device>) -> List {
        let mut list = List { devices, search: String::new(), rows: Vec::new(), chosen: None };
        list.build();
        list.chosen = list.likely();
        list
    }

    fn build(&mut self) {
        let search = self.search.to_lowercase();
        self.rows.clear();
        for side in [Side::Output, Side::Input] {
            let mut shown = (0..self.devices.len())
                .filter(|&n| {
                    let device = &self.devices[n];
                    let text = format!("{} {}", device.name, side.title()).to_lowercase();
                    device.side == side && search.split_whitespace().all(|word| text.contains(word))
                })
                .peekable();
            if shown.peek().is_some() {
                self.rows.push(Row::Heading(side));
                self.rows.extend(shown.map(Row::Device));
            }
        }
        if self.rows.is_empty() {
            self.rows.push(Row::Message(if self.devices.is_empty() {
                "No sound device was found.".into()
            } else {
                format!("No device matches \u{201c}{}\u{201d}", self.search)
            }));
        }
    }

    fn device(&self, row: usize) -> Option<&Device> {
        match self.rows.get(row)? {
            Row::Device(n) => self.devices.get(*n),
            _ => None,
        }
    }

    fn current(&self) -> Option<&Device> {
        self.device(self.chosen?)
    }

    fn find(&self, wanted: impl Fn(&Device) -> bool) -> Option<usize> {
        (0..self.rows.len()).find(|&row| self.device(row).is_some_and(&wanted))
    }

    /// The first output not in use, so opening the window and pressing Return swaps between two.
    fn likely(&self) -> Option<usize> {
        self.find(|d| d.side == Side::Output && !d.current).or_else(|| self.find(|_| true))
    }

    fn filter(&mut self, search: String) {
        self.search = search;
        self.build();
        self.chosen = self.find(|_| true);
    }

    /// Moves the highlight one device down or up, past headings and around the ends.
    fn step(&mut self, down: bool) {
        let places: Vec<usize> = (0..self.rows.len()).filter(|&row| self.device(row).is_some()).collect();
        let Some(at) = places.iter().position(|&row| Some(row) == self.chosen) else {
            return;
        };
        let next = if down { at + 1 } else { at + places.len() - 1 };
        self.chosen = Some(places[next % places.len()]);
    }

    /// Takes a new set of devices, keeping the highlight on its device if that is still there.
    fn replace(&mut self, devices: Vec<Device>) {
        let kept = self.current().map(|d| d.id.clone());
        self.devices = devices;
        self.build();
        self.chosen = self.find(|d| Some(&d.id) == kept.as_ref()).or_else(|| self.likely());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, side: Side, current: bool) -> Device {
        Device { id: id.into(), side, name: format!("Studio {id}"), headphones: false, current, volume: Some(40), muted: false }
    }

    fn list() -> List {
        List::new(vec![device("a", Side::Output, true), device("b", Side::Output, false), device("c", Side::Input, true)])
    }

    fn chosen(list: &List) -> &str {
        list.current().map_or("", |d| &d.id)
    }

    #[test]
    fn starts_on_the_first_output_not_in_use() {
        assert_eq!(chosen(&list()), "b");
        assert_eq!(chosen(&List::new(vec![device("a", Side::Output, true), device("c", Side::Input, false)])), "a");
        assert_eq!(chosen(&List::new(vec![device("c", Side::Input, true)])), "c");
        assert!(List::new(vec![]).current().is_none());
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
        let mut empty = List::new(vec![]);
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
        list.replace(vec![device("a", Side::Output, true), device("c", Side::Input, true)]);
        assert_eq!(chosen(&list), "c");
        list.replace(vec![device("a", Side::Output, true)]);
        assert_eq!(chosen(&list), "a");
        list.replace(vec![]);
        assert!(list.current().is_none());
    }

    #[test]
    fn labels_say_what_the_row_shows() {
        let mut device = device("a", Side::Output, true);
        assert_eq!(device.label(), "Studio a, Output, in use, volume 40%");
        device.muted = true;
        assert_eq!(device.label(), "Studio a, Output, in use, muted");
    }

    #[test]
    fn reads_every_icon_to_its_end() {
        use Segment::*;
        assert_eq!(
            segments("M1 2H3V4L5 6C1 2 3 4 5 6Z"),
            [Move(1., 2.), Line(3., 2.), Line(3., 4.), Line(5., 6.), Curve([1., 2., 3., 4., 5., 6.]), Close]
        );
        assert_eq!(segments("M1 2Q3"), [Move(1., 2.)]);
        for icon in [solar::HEADPHONES, solar::MICROPHONE, solar::SPEAKER, solar::VOLUME, RETURN] {
            for line in icon.split('|') {
                let found = segments(line);
                assert_eq!(found.len(), line.chars().filter(|c| c.is_alphabetic()).count());
                assert!(matches!(found[0], Move(..)));
            }
        }
    }
}
