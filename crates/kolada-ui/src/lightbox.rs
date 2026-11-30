//! A picture opened full size, by a double click on it in a note, or a tap
//! on a beamed one in Beam's popup: it grows out of its place (a beamed
//! one, out of the middle of the window) to fill the window, on a spring,
//! over the window's own ground (graphite or paper); a click, Esc or a key
//! puts it back. Nothing leaves the app. Settled, nothing moves.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kolada_text::{Align, Format};

use crate::geom::{Fill, Ink, Rect};
use crate::pixels::Pixels;
use crate::scene::{self, Eng, Fonts, Input, Scene, Target, Text};

/// The room kept around the picture at full size, DIPs.
const MARGIN: f32 = 32.0;
/// The most a picture grows past its own pixels: a small one stays sharp.
const MOST_GROWTH: f32 = 2.0;
/// The spring, critically damped: there in about a quarter of a second,
/// never past.
const OMEGA: f32 = 18.0;
/// Its corners on the page; full size, square.
const PAGE_ROUND: f32 = 8.0;
/// How big a beamed picture starts, of its full size, in the middle.
const START: f32 = 0.6;
/// What shows where a picture can't be decoded and has no thumbnail.
pub const UNSHOWN: &str = "Couldn't show this picture";
/// The double click's time where the OS says none.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// The pixels the shell holds for a picture that isn't a file of the vault
/// (a beamed one): its thumbnail until it is decoded, then it; `failed`
/// once decoding it came to nothing.
#[derive(Clone, Default)]
pub struct Held {
    pub pixels: Option<Arc<Pixels>>,
    pub failed: bool,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({:?}, failed {})", self.pixels.as_ref().map(|p| (p.width, p.height)), self.failed)
    }
}

impl PartialEq for Held {
    fn eq(&self, o: &Held) -> bool {
        self.failed == o.failed
            && match (&self.pixels, &o.pixels) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lightbox {
    /// Where its pixels are read (a note's picture); empty for one whose
    /// pixels the shell holds (`held`).
    pub path: PathBuf,
    /// Where it sits on the page (DIPs), and its own size in pixels.
    pub from: Rect,
    pub size: (u32, u32),
    /// A beamed picture's pixels, which the shell holds: it has no place on
    /// the page, and grows out of the middle of the window.
    pub held: Option<Held>,
    /// When it opened: a click that ends the double click that opened it
    /// leaves it out (`click`).
    pub opened_at: Instant,
    open: bool,
    /// How far out of the page it has come: 0 in its place, 1 full size.
    pub t: f32,
    velocity: f32,
}

impl Lightbox {
    /// The picture at `path`, shown at `from` on the page, `size` pixels.
    pub fn open(path: PathBuf, from: Rect, size: (u32, u32)) -> Lightbox {
        Lightbox { path, from, size, held: None, opened_at: Instant::now(), open: true, t: 0.0, velocity: 0.0 }
    }

    /// A beamed picture of `size` pixels (as it shows, upright), its
    /// thumbnail standing in until the shell has it decoded.
    pub fn beamed(size: (u32, u32), stand_in: Option<Arc<Pixels>>) -> Lightbox {
        let size = if size.0 == 0 || size.1 == 0 { stand_in.as_ref().map_or((4, 3), |p| (p.width, p.height)) } else { size };
        Lightbox { held: Some(Held { pixels: stand_in, failed: false }), ..Lightbox::open(PathBuf::new(), Rect::default(), size) }
    }

    /// The picture decoded at last (None: it couldn't be): it shows in
    /// place of its thumbnail, which stays where it couldn't.
    pub fn decoded(&mut self, pixels: Option<Arc<Pixels>>) {
        if let Some(h) = &mut self.held {
            match pixels {
                Some(p) => h.pixels = Some(p),
                None => h.failed = true,
            }
        }
    }

    /// Back into the page: whether it was out.
    pub fn close(&mut self) -> bool {
        std::mem::replace(&mut self.open, false)
    }

    /// A click on it at `now`: it goes back, unless the click ends the
    /// double click (within `double`) that opened it, so a picture opened
    /// by a double click never flashes out and back. Whether it went.
    pub fn click(&mut self, now: Instant, double: Duration) -> bool {
        if now.saturating_duration_since(self.opened_at) < double {
            return false;
        }
        self.close()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// `dt` seconds on: true while it still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let target = if self.open { 1.0 } else { 0.0 };
        let (x, v, w) = (self.t - target, self.velocity, OMEGA);
        let e = (-w * dt).exp();
        let x1 = (x + (v + w * x) * dt) * e;
        let v1 = (v - w * (v + w * x) * dt) * e;
        if x1.abs() < 0.0005 && v1.abs() < 0.005 {
            self.t = target;
            self.velocity = 0.0;
            return false;
        }
        self.t = target + x1;
        self.velocity = v1;
        true
    }

    pub fn moving(&self) -> bool {
        self.t != if self.open { 1.0 } else { 0.0 } || self.velocity != 0.0
    }

    /// Put back and settled: the shell lets it go.
    pub fn gone(&self) -> bool {
        !self.open && !self.moving()
    }

    /// Where it is full size in a window `width` by `height` DIPs at
    /// `scale` pixels a DIP: as large as the window holds with room around
    /// it, its shape kept, no more than twice its own size; centred. Its
    /// size is rounded to whole device pixels once and it is centred from
    /// that, so the room either side is the same to a pixel (one pixel
    /// apart where what is left is odd).
    pub fn full(&self, width: f32, height: f32, scale: f32) -> Rect {
        let (pw, ph) = (self.size.0.max(1) as f32, self.size.1.max(1) as f32);
        let own = MOST_GROWTH / scale.max(0.1);
        // Device pixels (a screen is never under 1x; a scale not given is 1).
        let s = scale.max(1.0);
        let k = ((width - 2.0 * MARGIN).max(1.0) / pw).min((height - 2.0 * MARGIN).max(1.0) / ph).min(own);
        // In device pixels: its size, then the window's, then the room.
        let (w, h) = ((pw * k * s).round().max(1.0), (ph * k * s).round().max(1.0));
        let (ww, wh) = ((width * s).round(), (height * s).round());
        let (left, top) = (((ww - w) / 2.0).floor(), ((wh - h) / 2.0).floor());
        Rect::new(left / s, top / s, (left + w) / s, (top + h) / s)
    }

    /// The longest side, pixels, to decode it to for a window `width` by
    /// `height` DIPs at `scale`: no more than it shows at full size.
    pub fn edge(&self, width: f32, height: f32, scale: f32) -> u32 {
        let f = self.full(width, height, scale);
        (f.width().max(f.height()) * scale.max(1.0)).ceil().max(1.0) as u32
    }

    /// Where it starts: its place on the page; a beamed one, the middle of
    /// the window, a little smaller than full size.
    pub fn start(&self, width: f32, height: f32, scale: f32) -> Rect {
        if self.held.is_none() {
            return self.from;
        }
        let f = self.full(width, height, scale);
        let (cx, cy, hw, hh) = ((f.left + f.right) / 2.0, (f.top + f.bottom) / 2.0, f.width() * START / 2.0, f.height() * START / 2.0);
        Rect::new(cx - hw, cy - hh, cx + hw, cy + hh)
    }

    /// Where it is drawn now: on its way between the page and full size.
    pub fn rect(&self, width: f32, height: f32, scale: f32) -> Rect {
        let (a, b, t) = (self.start(width, height, scale), self.full(width, height, scale), self.t.clamp(0.0, 1.0));
        let at = |p: f32, q: f32| p + (q - p) * t;
        Rect::new(at(a.left, b.left), at(a.top, b.top), at(a.right, b.right), at(a.bottom, b.bottom))
    }
}

/// What a key does while a picture is full size, for a shell whose keys
/// come as a key going down and then, apart, the character it types
/// (Windows' WM_KEYDOWN, WM_CHAR).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyIs {
    /// It puts the picture back (and its character, if one follows, types
    /// nothing).
    Closes,
    /// A key that types nothing (a modifier alone, a lock, a media key):
    /// the picture stays out, and the page behind takes it not.
    Held,
    /// No picture is out: the page has it.
    Page,
}

/// Keys around a picture full size: the key that puts it back types
/// nothing, and the keys after it reach the page at once, letters and
/// Backspace alike, though the picture is still on its way back.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyGate {
    /// The character of the key that put the picture back is yet to come.
    eat: bool,
}

impl KeyGate {
    /// A key went down: `open`, a picture is out; `inert`, the key types
    /// nothing of itself.
    pub fn down(&mut self, open: bool, inert: bool) -> KeyIs {
        // A new key: the last one's character came, or never will.
        self.eat = false;
        if !open {
            return KeyIs::Page;
        }
        if inert {
            return KeyIs::Held;
        }
        self.eat = true;
        KeyIs::Closes
    }

    /// A character came: whether the page types it. The closing key's own
    /// is eaten once; any under a picture still out, too.
    pub fn typed(&mut self, open: bool) -> bool {
        if std::mem::take(&mut self.eat) {
            return false;
        }
        !open
    }
}

/// Draws it over everything: the page's ground fading in behind it, the
/// picture over that (a note's from the vault, a beamed one from what the
/// shell holds); one that can't be shown, a quiet line in its place. A
/// click anywhere puts it back.
pub fn draw(eng: &Eng, fonts: &Fonts, input: &Input, lightbox: &Lightbox, width: f32, height: f32, scene: &mut Scene) {
    let scale = input.scale.max(0.1);
    let t = lightbox.t.clamp(0.0, 1.0);
    let window = Rect::new(0.0, 0.0, width, height);
    // The ground on a layer of its own, the picture on the next: over it
    // whatever order a layer draws its own in.
    scene.overlay(None);
    scene.fills.push(Fill::faded(Rect::new(-1.0, -1.0, width + 1.0, height + 1.0), 0.0, Ink::Page, t));
    scene.hits.push((window, Target::Lightbox));
    scene.overlay(None);
    let pixels = match &lightbox.held {
        Some(held) => held.pixels.clone(),
        None => {
            // Asked for at its full size once, so it decodes once; until
            // then the page's smaller one stands in (`PictureSource::pixels`).
            let full = lightbox.full(width, height, scale);
            let px = (full.width() * input.scale.max(1.0)).round().max(1.0) as u32;
            input.images.and_then(|images| images.borrow_mut().pixels(&lightbox.path, px)).map(|(pixels, _)| pixels)
        }
    };
    let r = lightbox.rect(width, height, scale);
    match pixels {
        Some(pixels) => {
            let layer = scene.layer_now();
            scene.pictures.push(crate::scene::Picture { layer, rect: r, pixels, alpha: 1.0, round: PAGE_ROUND * (1.0 - t) });
        }
        None if lightbox.held.as_ref().is_some_and(|h| h.failed) => {
            let line = 20.0;
            let f = Format { wrap: false, ellipsis: true, align: Align::Center, ..fonts.small.clone() };
            let layout = scene::single_line(eng, UNSHOWN, &f, (width - 2.0 * MARGIN).max(1.0), line);
            scene.texts.push(Text { x: MARGIN, y: ((height - line) / 2.0).round(), layout, ink: Ink::Muted, alpha: t });
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened() -> Lightbox {
        Lightbox::open(PathBuf::from("sea.png"), Rect::new(100.0, 300.0, 400.0, 500.0), (3000, 2000))
    }

    #[test]
    fn it_grows_from_its_place_to_fill_the_window_and_settles() {
        let mut l = opened();
        let (w, h) = (1600.0, 1000.0);
        assert_eq!(l.rect(w, h, 1.0), l.from, "it starts where it was on the page");
        let full = l.full(w, h, 1.0);
        assert!((full.height() - (h - 2.0 * MARGIN)).abs() <= 1.0, "as tall as the window holds: {full:?}");
        assert!((full.width() / full.height() - 1.5).abs() < 0.01, "its shape kept");
        assert!(((full.left + full.right) / 2.0 - w / 2.0).abs() <= 1.0, "centred");
        let (mut last, mut time) = (0.0, 0.0);
        while l.step(1.0 / 120.0) {
            assert!(l.t >= last - 1e-6 && l.t <= 1.0 + 1e-6, "out without passing its size");
            last = l.t;
            time += 1.0 / 120.0;
        }
        assert!(time < 0.6, "settled in {time} s");
        assert_eq!(l.rect(w, h, 1.0), full);
        assert!(!l.moving() && !l.step(1.0 / 60.0), "settled: no more frames");
    }

    #[test]
    fn a_click_or_esc_puts_it_back_where_it_was() {
        let mut l = opened();
        while l.step(1.0 / 60.0) {}
        assert!(l.close() && !l.is_open() && !l.close(), "closed once");
        assert!(!l.gone(), "on its way back");
        while l.step(1.0 / 60.0) {}
        assert!(l.gone());
        assert_eq!(l.rect(1600.0, 1000.0, 1.0), l.from, "back in its place");
    }

    #[test]
    fn a_small_picture_grows_no_more_than_twice_its_own_size() {
        let l = Lightbox::open(PathBuf::from("icon.png"), Rect::new(0.0, 0.0, 40.0, 40.0), (40, 40));
        assert_eq!(l.full(1600.0, 1000.0, 1.0).width(), 80.0);
        assert_eq!(l.full(1600.0, 1000.0, 2.0).width(), 40.0, "its own pixels count at the screen's scale");
        // A tall picture in a narrow window: the window's width holds it.
        let tall = Lightbox::open(PathBuf::from("t.png"), Rect::default(), (1000, 4000));
        let r = tall.full(300.0, 2000.0, 1.0);
        assert!(r.left >= MARGIN - 1.0 && r.right <= 300.0 - MARGIN + 1.0 && r.top >= 0.0);
    }

    /// The key that puts a picture back types nothing; the keys typed right
    /// after, while it is still on its way back, reach the page: "Hi" and
    /// Backspace alike. A key with no character (Esc's is none on some
    /// shells, an arrow) eats nothing of the next. A lone modifier, a lock
    /// or a media key leaves it out, and the page takes it not.
    #[test]
    fn the_keys_right_after_a_picture_is_put_back_reach_the_page() {
        let mut l = opened();
        while l.step(1.0 / 60.0) {}
        let mut keys = KeyGate::default();
        let mut page = String::new();
        // A key: down, then its character (if it has one) as the shell
        // sends them; the page gets what passes.
        let mut press = |keys: &mut KeyGate, l: &mut Lightbox, page: &mut String, inert: bool, c: Option<char>| {
            match keys.down(l.is_open(), inert) {
                KeyIs::Closes => {
                    l.close();
                }
                KeyIs::Held => {}
                KeyIs::Page if c.is_none() => page.push('\u{8}'),
                KeyIs::Page => {}
            }
            if let Some(c) = c
                && keys.typed(l.is_open())
            {
                page.push(c);
            }
        };
        press(&mut keys, &mut l, &mut page, true, None);
        assert!(l.is_open() && page.is_empty(), "Shift alone, a lock, a volume key: still out");
        press(&mut keys, &mut l, &mut page, false, Some('q'));
        assert!(!l.is_open() && page.is_empty(), "the closing key's letter types nothing");
        assert!(l.moving(), "on its way back");
        press(&mut keys, &mut l, &mut page, false, Some('H'));
        press(&mut keys, &mut l, &mut page, false, Some('i'));
        press(&mut keys, &mut l, &mut page, false, None);
        assert_eq!(page, "Hi\u{8}", "typed at once, Backspace too, while it goes");
        // Esc with no character of its own: the next letter still types.
        let mut l = opened();
        let mut page = String::new();
        press(&mut keys, &mut l, &mut page, false, None);
        assert!(!l.is_open());
        press(&mut keys, &mut l, &mut page, false, Some('x'));
        assert_eq!(page, "x");
    }

    /// A click that ends the double click which opened it leaves it out
    /// (no flash); a click after the double click's time puts it back.
    #[test]
    fn the_click_that_ends_its_opening_double_click_leaves_it_out() {
        let mut l = opened();
        let t0 = l.opened_at;
        assert!(!l.click(t0 + Duration::from_millis(120), DOUBLE_CLICK) && l.is_open(), "the double click's second press");
        assert!(!l.click(t0 + Duration::from_millis(499), DOUBLE_CLICK) && l.is_open());
        assert!(l.click(t0 + Duration::from_millis(500), DOUBLE_CLICK) && !l.is_open(), "past it, a click puts it back");
        let mut quick = opened();
        assert!(quick.click(quick.opened_at + Duration::from_millis(250), Duration::from_millis(200)), "the OS's own time counts");
    }

    /// A beamed picture: sized by its own pixels, not its thumbnail's (a
    /// portrait photo fills the window's height on a 2x screen); it grows
    /// out of the middle of the window; its thumbnail stands in until it is
    /// decoded; one that can't be decoded keeps its thumbnail, and one with
    /// none says so in a quiet line, never an empty ground.
    #[test]
    fn a_beamed_picture_is_sized_by_its_own_pixels_and_says_when_it_cant_show() {
        let thumb = Arc::new(Pixels { width: 270, height: 360, data: vec![0xFF0E9594; 270 * 360] });
        let (w, h, scale) = (1200.0, 900.0, 2.0);
        let mut l = Lightbox::beamed((3024, 4032), Some(thumb.clone()));
        let full = l.full(w, h, scale);
        assert!((full.height() - (h - 2.0 * MARGIN)).abs() <= 1.0, "as tall as the window holds, though its thumbnail is small: {full:?}");
        let start = l.rect(w, h, scale);
        assert!(start.width() < full.width() && ((start.left + start.right) / 2.0 - w / 2.0).abs() <= 1.0, "out of the middle: {start:?}");
        assert_eq!(l.edge(w, h, scale), (full.height() * 2.0).ceil() as u32, "decoded at what it shows");
        // Its thumbnail's shape, where its own size didn't come.
        assert_eq!(Lightbox::beamed((0, 0), Some(thumb.clone())).size, (270, 360));
        let decoded = Arc::new(Pixels { width: 600, height: 800, data: vec![0; 600 * 800] });
        l.decoded(Some(decoded.clone()));
        assert!(l.held.as_ref().unwrap().pixels.as_ref().is_some_and(|p| Arc::ptr_eq(p, &decoded)));
        let mut kept = Lightbox::beamed((3024, 4032), Some(thumb.clone()));
        kept.decoded(None);
        assert!(kept.held.as_ref().is_some_and(|h| h.failed && h.pixels.is_some()), "its thumbnail stays");
        // Drawn: one with nothing to show says so, in the middle, muted.
        let (eng, fonts) = (Eng::new(kolada_text::Engine::new(crate::testing::fonts())), Fonts::new(1.0, 0));
        let input = Input::default();
        let mut none = Lightbox::beamed((0, 0), None);
        while none.step(1.0 / 60.0) {}
        let mut s = Scene::default();
        draw(&eng, &fonts, &input, &none, w, h, &mut s);
        assert!(s.texts.is_empty() && s.pictures.is_empty(), "while it is decoding: the ground");
        none.decoded(None);
        let mut s = Scene::default();
        draw(&eng, &fonts, &input, &none, w, h, &mut s);
        let said = s.texts.iter().find(|t| t.layout.text() == UNSHOWN).expect("the line");
        assert_eq!(said.ink, Ink::Muted);
        assert!((said.y + 10.0 - h / 2.0).abs() <= 1.0, "in the middle");
        assert!(s.hits.iter().any(|(r, t)| *t == Target::Lightbox && r.width() == w), "a click puts it back");
        let mut s = Scene::default();
        draw(&eng, &fonts, &input, &kept, w, h, &mut s);
        assert!(s.texts.is_empty() && s.pictures.len() == 1, "its thumbnail, not the line");
    }
}
