//! How the new window moves, and what its shell looks like on the way. All of it is worked out from the
//! time, so a late frame skips ahead, and none of it needs Windows, so its tests run anywhere.
//! Times are in seconds since the window opened, lengths in pixels.
use crate::{EAR, Place, RADIUS};

/// How long a spring takes for one swing, and how soon it calms down; the same as on the Mac.
const OPEN: (f32, f32) = (0.47, 0.76);
const CLOSE: (f32, f32) = (0.54, 0.9);
/// By then nothing can be seen to move any more.
const CLOSING: f32 = 0.6;
const FADE: f32 = 0.15;
const SLIDE: f32 = 0.2;
/// Between two frames, in milliseconds. Windows makes it about 16.
pub const FRAME: u32 = 15;
/// The ring around the dot of what is in use: from one start to the next, how long it grows, and the
/// milliseconds between two of its frames, three ticks of Windows' clock, for it is small.
const RING: f32 = 1.8;
const GROWING: f32 = 0.8 * RING;
const BEAT: u32 = 46;
/// The spring goes past its end by at most this part of the way.
pub const BEYOND: f32 = 0.04;
/// What the shell grows out of: a line at the edge of the screen, in 96ths of an inch.
const CLOSED: f32 = 200.0;

/// Moves from one value to another, and can be sent elsewhere on the way without a jolt.
struct Spring {
    from: f32,
    to: f32,
    speed: f32,
    start: f32,
    kind: (f32, f32),
}

impl Spring {
    fn at(value: f32) -> Spring {
        Spring { from: value, to: value, speed: 0.0, start: 0.0, kind: OPEN }
    }

    /// The value and its speed.
    fn now(&self, now: f32) -> (f32, f32) {
        let (response, damping) = self.kind;
        let full = std::f32::consts::TAU / response;
        let (calm, swing) = (damping * full, full * (1.0 - damping * damping).sqrt());
        let time = (now - self.start).max(0.0);
        let a = self.from - self.to;
        let b = (self.speed + calm * a) / swing;
        let (sin, cos) = (swing * time).sin_cos();
        let left = (-calm * time).exp();
        // too little to see, for a part of the way as well as for pixels
        if left * (a.abs() + b.abs()) < 0.0005 * a.abs().max(1.0) {
            return (self.to, 0.0);
        }
        (self.to + left * (a * cos + b * sin), left * ((b * swing - calm * a) * cos - (a * swing + calm * b) * sin))
    }

    fn turn(&mut self, to: f32, kind: (f32, f32), now: f32) {
        let (from, speed) = self.now(now);
        *self = Spring { from, to, speed, start: now, kind };
    }

    fn rests(&self, now: f32) -> bool {
        self.now(now) == (self.to, 0.0)
    }
}

fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Everything that moves in the window but the ring.
pub struct Stage {
    /// Nothing moves: Windows' animations are off, or the screen is somewhere else.
    pub still: bool,
    /// How far the shell is open.
    open: Spring,
    /// Of the open shell.
    height: Spring,
    /// Since when the shell is wide and high enough for what is in it.
    covers: Option<f32>,
    /// Since when new cards fade in.
    changed: f32,
    /// Where the highlight comes from, and since when.
    slide: Option<(Place, f32)>,
    closing: Option<f32>,
}

impl Stage {
    pub fn new(still: bool) -> Stage {
        let open = Spring::at(if still { 1.0 } else { 0.0 });
        Stage { still, open, height: Spring::at(0.0), covers: still.then_some(-1.0), changed: -1.0, slide: None, closing: None }
    }

    pub fn open(&mut self, now: f32) {
        if !self.still {
            self.open.turn(1.0, OPEN, now);
        }
    }

    /// The first height, and every one without motion, is there at once.
    pub fn grow(&mut self, height: f32, now: f32) {
        if self.still || self.height.to == 0.0 {
            self.height = Spring::at(height);
        } else {
            self.height.turn(height, OPEN, now);
        }
    }

    pub fn close(&mut self, now: f32) {
        self.open.turn(0.0, CLOSE, now);
        self.closing = Some(now);
    }

    pub fn is_closed(&self, now: f32) -> bool {
        self.closing.is_some_and(|start| now - start >= CLOSING)
    }

    /// How far the shell is open, and how high it is when it is.
    pub fn shell(&self, now: f32) -> (f32, f32) {
        (self.open.now(now).0.clamp(0.0, 1.0 + BEYOND), self.height.now(now).0)
    }

    pub fn height(&self, now: f32) -> i32 {
        self.height.now(now).0.round() as i32
    }

    /// How solid the content is. It is a plain rectangle, so it has to wait until the shell is behind all of it.
    pub fn content(&mut self, now: f32) -> f32 {
        if self.covers.is_none() && self.open.now(now).0 >= 0.99 {
            self.covers = Some(now);
        }
        self.covers.map_or(0.0, |start| smooth((now - start) / FADE))
    }

    pub fn change(&mut self, now: f32) {
        if !self.still {
            self.changed = now;
        }
    }

    /// How solid the cards are that have just come.
    pub fn fresh(&self, now: f32) -> f32 {
        smooth((now - self.changed) / FADE)
    }

    pub fn slide(&mut self, from: Option<Place>, now: f32) {
        self.slide = from.filter(|_| !self.still).map(|from| (from, now));
    }

    /// Where the highlight is on its way to a card.
    pub fn highlight(&self, to: Place, now: f32) -> Place {
        let Some((from, start)) = self.slide else { return to };
        let part = smooth((now - start) / SLIDE);
        let between = |from: f32, to: f32| from + (to - from) * part;
        Place {
            x: between(from.x, to.x),
            y: between(from.y, to.y),
            width: between(from.width, to.width),
            height: between(from.height, to.height),
        }
    }

    pub fn is_sliding(&self, now: f32) -> bool {
        self.slide.is_some_and(|(_, start)| now - start < SLIDE)
    }

    /// Whether there is still a frame to draw.
    pub fn is_busy(&self, now: f32) -> bool {
        self.closing.is_some()
            || !self.open.rests(now)
            || !self.height.rests(now)
            || self.covers.is_none_or(|start| now - start < FADE)
            || self.fresh(now) < 1.0
            || self.is_sliding(now)
    }
}

/// The ring at some time: how large it is, as so many times the dot, and how solid. None while it rests.
pub fn ring(now: f32) -> Option<(f32, f32)> {
    let part = now % RING / GROWING;
    // the curve cubic-bezier(0.23, 1, 0.32, 1) of the design: the point on it that is `part` to the right
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let at: f32 = (low + high) / 2.0;
        let left = 1.0 - at;
        if 3.0 * left * at * (0.23 * left + 0.32 * at) + at * at * at < part { low = at } else { high = at }
    }
    let grown = 1.0 - (1.0 - low).powi(3);
    // the curve is slow at its end, where the ring is too faint to see and not worth a frame
    (grown < 0.994).then_some((1.0 + 2.0 * grown, 0.7 * (1.0 - grown)))
}

/// How long the ring stays as it is, in milliseconds.
pub fn next_beat(now: f32) -> u32 {
    if ring(now).is_some() { BEAT } else { ((RING - now % RING) * 1000.0).ceil() as u32 }
}

/// The shell in its window, which is larger by the room for the shadow at both sides and above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Of the window, in whole pixels.
    pub size: (i32, i32),
    left: f32,
    top: f32,
    ear: f32,
    radius: f32,
    scale: f32,
}

impl Shape {
    /// `width` and `height` are of the open shell without its ears.
    pub fn new(width: f32, height: f32, open: f32, scale: f32) -> Shape {
        let closed = (CLOSED * scale).min(width);
        let (width, height, part) = (closed + (width - closed) * open, height * open, open.min(1.0));
        let room = (EAR * scale).round() as i32;
        // an even width, so the middle does not tremble
        let size = (2 * ((width / 2.0).round() as i32 + room), height.ceil() as i32 + room);
        let ear = (EAR * scale * part).min(height / 2.0);
        let radius = ((10.0 + (RADIUS - 10.0) * part) * scale).min(height - ear);
        Shape { size, left: (size.0 as f32 - width) / 2.0, top: size.1 as f32 - height, ear, radius, scale }
    }

    /// How far a point in the left half is outside the shell; less than nothing inside.
    fn outside(&self, x: f32, y: f32) -> f32 {
        let (foot, tip) = (self.size.1 as f32 - self.ear, self.left - self.ear);
        if y > foot {
            return match x {
                _ if x >= self.left => self.left - x - self.ear,
                // the ear is what is left of a square beside a circle
                _ if x > tip => self.ear - (x - tip).hypot(y - foot),
                _ => (tip - x).hypot(self.size.1 as f32 - y),
            };
        }
        let (side, top) = (self.left + self.radius, self.top + self.radius);
        if x < side && y < top { (side - x).hypot(top - y) - self.radius } else { (self.left - x).max(self.top - y) }
    }

    /// A pixel with its transparency mixed in.
    fn pixel(&self, x: i32, y: i32, white: bool) -> u32 {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let outside = self.outside(x, y);
        let body = (0.5 - outside).clamp(0.0, 1.0);
        let room = EAR * self.scale;
        // it also fades towards the sides, or it would end in an upright line above the tips of the ears
        let near = |far: f32| (1.0 - far.max(0.0) / room).max(0.0);
        let low = ((self.size.1 as f32 - self.top) / room).min(1.0);
        let shadow = 0.22 * near(outside) * near(outside) * near(self.left - x) * low;
        let byte = |part: f32| (part * 255.0).round() as u32;
        byte(body + (1.0 - body) * shadow) << 24 | if white { byte(body) * 0x01_0101 } else { 0 }
    }

    /// Draws all of it into the top left of a picture with rows of `stride` pixels. Only the curves are
    /// worked out point by point, so this is quick enough for every frame.
    pub fn draw(&self, pixels: &mut [u32], stride: usize, white: bool) {
        let (width, height) = (self.size.0 as usize, self.size.1 as usize);
        let half = width / 2;
        // from here to the middle a row has one colour
        let plain = ((self.left + self.radius).ceil() as usize + 1).min(half - 1);
        for (y, row) in pixels.chunks_mut(stride).take(height).enumerate() {
            for x in 0..plain {
                let pixel = self.pixel(x as i32, y as i32, white);
                (row[x], row[width - 1 - x]) = (pixel, pixel);
            }
            row[plain..width - plain].fill(self.pixel(plain as i32, y as i32, white));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_goes_a_little_too_far_and_rests() {
        let mut spring = Spring::at(0.0);
        assert!(spring.rests(0.0));
        spring.turn(1.0, OPEN, 5.0);
        let values: Vec<f32> = (0..200).map(|n| spring.now(5.0 + n as f32 * 0.01).0).collect();
        assert!(values[0] == 0.0 && values[1] > 0.0 && values[5] < 0.5);
        let most = values.iter().copied().fold(0.0, f32::max);
        assert!(most > 1.01 && most < 1.0 + BEYOND, "{most}");
        assert!(!spring.rests(5.3) && spring.rests(6.0) && values[199] == 1.0);
        // turned on the way, it goes on from where it is and as fast
        let before = spring.now(5.1);
        spring.turn(0.0, CLOSE, 5.1);
        let after = spring.now(5.1);
        assert!((before.0 - after.0).abs() < 0.001 && (before.1 - after.1).abs() < 0.01);
        assert!(spring.now(5.7).0.abs() < 0.01);
    }

    #[test]
    fn a_stage_opens_changes_and_closes() {
        let mut stage = Stage::new(false);
        stage.grow(400.0, 0.0);
        assert_eq!((stage.shell(0.0), stage.height(0.0)), ((0.0, 400.0), 400));
        stage.open(0.0);
        assert_eq!(stage.content(0.1), 0.0);
        assert_eq!(stage.content(0.3), 0.0);
        assert!(stage.content(0.35) > 0.0 && stage.content(0.46) == 1.0);
        assert!(stage.is_busy(0.5) && !stage.is_busy(1.2));
        assert_eq!(stage.shell(1.2), (1.0, 400.0));

        stage.grow(200.0, 2.0);
        assert!(stage.height(2.0) == 400 && stage.height(2.1) < 400 && stage.is_busy(2.1));
        assert!(stage.height(3.5) == 200 && !stage.is_busy(3.5));
        stage.change(4.0);
        assert!(stage.fresh(4.0) == 0.0 && stage.fresh(4.15) == 1.0);

        let (from, to) = (Place { x: 0.0, width: 100.0, ..Default::default() }, Place { x: 50.0, width: 200.0, ..Default::default() });
        stage.slide(Some(from), 5.0);
        assert_eq!((stage.highlight(to, 5.0), stage.highlight(to, 5.2)), (from, to));
        assert!((stage.highlight(to, 5.1).x - 25.0).abs() < 0.01);

        stage.close(6.0);
        assert!(!stage.is_closed(6.5) && stage.is_closed(6.7) && stage.shell(6.6).0 < 0.02);
    }

    #[test]
    fn a_still_stage_is_there_at_once() {
        let mut stage = Stage::new(true);
        stage.grow(400.0, 0.0);
        stage.open(0.0);
        stage.change(0.0);
        stage.slide(Some(Place::default()), 0.0);
        assert_eq!((stage.shell(0.0), stage.content(0.0), stage.fresh(0.0)), ((1.0, 400.0), 1.0, 1.0));
        assert!(!stage.is_busy(0.0) && !stage.is_sliding(0.0));
        stage.grow(300.0, 0.0);
        assert_eq!(stage.height(0.0), 300);
    }

    #[test]
    fn the_ring_grows_fades_and_rests() {
        assert_eq!(ring(0.0).map(|(size, solid)| ((size * 100.0).round(), (solid * 100.0).round())), Some((100.0, 70.0)));
        let seen: Vec<_> = (0..180).map_while(|n| ring(n as f32 * 0.01)).collect();
        assert!(seen.is_sorted_by(|a, b| a.0 < b.0 && a.1 > b.1));
        let last = seen[seen.len() - 1];
        assert!(last.0 > 2.95 && last.0 <= 3.0 && last.1 < 0.01);
        // it rests for the remaining time, in one go, and then starts again
        assert!((80..144).contains(&seen.len()) && (seen.len()..180).all(|n| ring(n as f32 * 0.01).is_none()));
        assert!(ring(1.81).is_some_and(|(size, _)| size < 1.2));
        assert_eq!((next_beat(0.5), next_beat(1.3)), (BEAT, 500));
        let (mut now, mut frames) = (0.0, 0);
        while now < 18.0 {
            now += next_beat(now) as f32 / 1000.0;
            frames += 1;
        }
        assert!((150..250).contains(&frames), "{frames} in 18 seconds");
    }

    #[test]
    fn draws_the_shell_even_and_without_hard_ends() {
        for scale in [1.0, 1.5] {
            for open in [0.0, 0.01, 0.3, 1.0, 1.03] {
                let shape = Shape::new(744.0 * scale, 300.0 * scale, open, scale);
                let (width, height) = (shape.size.0 as usize, shape.size.1 as usize);
                let mut pixels = vec![0xdead_beef; (width + 7) * height];
                shape.draw(&mut pixels, width + 7, true);
                let at = |x: usize, y: usize| pixels[y * (width + 7) + x];
                for y in 0..height {
                    assert_eq!(at(width, y), 0xdead_beef);
                    assert!((0..width).all(|x| at(x, y) == at(width - 1 - x, y)));
                    // a colour is never above its transparency, and the sides and the top are clear
                    assert!((0..width).all(|x| at(x, y) & 255 <= at(x, y) >> 24));
                    assert!(at(0, y) >> 24 <= 8, "{} at {y}, open {open}", at(0, y) >> 24);
                }
                assert!((0..width).all(|x| at(x, 0) >> 24 <= 2));
                assert_eq!(at(width / 2, height - 1) == u32::MAX, open > 0.0);
            }
        }
        // full size: the body is solid and stands on wide feet
        let shape = Shape::new(744.0, 300.0, 1.0, 1.0);
        assert_eq!(shape.size, (792, 324));
        assert_eq!([(24, 100), (56, 24), (12, 323), (40, 40)].map(|(x, y)| shape.pixel(x, y, true)), [u32::MAX; 4]);
        assert!([(23, 100), (56, 23), (4, 318), (26, 26)].iter().all(|&(x, y)| shape.pixel(x, y, true) >> 24 < 64));
        assert_eq!(shape.pixel(400, 100, false), 0xff00_0000);
    }
}
