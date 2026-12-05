//! **The "new in your library" toast** — a poster, a label and a title that appear for eight seconds
//! when the server has added something, then fade. Shared and non-interactive: it takes no key, owns
//! no focus and has no dismiss, so every key keeps doing what it did (the lab upload read-out,
//! `src/lab/toast.rs`, is the precedent). What it says and when it is announced are the data
//! layer's (`plx_data::stores::library_toast`); this draws the words it is handed.
//!
//! **Two shapes, one per state by default.** While browsing it is a [`Shape::Card`], 596x232, its right edge on
//! the safe margin ([`MARGIN_X`]) and [`BELOW_BAR`] under the tab track: the poster, a label, the
//! title and, when the words need one, a subline. It wears the tab track's glass in the chrome band
//! ([`crate::hold_hint::glass_face`], the track's rim and lit edge at the fixed weight a surface
//! that cannot read back its ground takes), and the track's flat material where the renderer
//! refuses glass ([`theme::TOAST_CARD_TOP`]). During playback it is a [`Shape::Pill`], 560x104 in
//! the lower right corner of the safe area, and it is SOLID ([`theme::TOAST_PILL_TOP`], the player
//! panel's sheet): the picture is a hardware video plane, there is nothing behind the pill in our
//! framebuffer to refract, and glass is never drawn over video (`docs/liquid-glass.md`,
//! `ui/CLAUDE.md` "Glass, dim and dither").
//!
//! **The viewer places it** ([`Place`], Settings > System > New in your library): either shape in
//! either state, in any [`Corner`] of the safe area. A top corner stands [`BELOW_BAR`] under the tab
//! track wherever the track is drawn ([`Place::bar`]: every page, a trailer preview's included) and on
//! the safe margin in the player. A card over video is drawn in the pill's solid material, never glass.
//!
//! **Life is eight seconds, never under** ([`LIFE_S`]). A title that does not fit rests
//! [`marquee::TOAST`]'s beat (1 s), scrolls once to its end at 80 px/s
//! ([`Marquee::reveal_once_at`]), rests the beat again and only then fades, so the whole title is
//! read before the pop-up leaves. The title is never ellipsised. A label and a subline that do not
//! fit are ellipsised: they are short in every shipped language and do not scroll.
//!
//! **Over video the toast waits while the player's controls are up** ([`LibraryToast::step`]'s
//! `held`): it would stand over the transport. Its life does not start until they are gone. A change
//! of place (the viewer started or left playback) starts the life again.
//!
//! The fade is a [`Spring`] on [`popover::K_APPEAR`], the shared appear stiffness
//! (`ui/CLAUDE.md` rule 4). The life is two readings of the frame clock subtracted
//! (`u32::wrapping_sub`, the idiom of `motion::Phase`: `ci/check-deps.sh`'s `dt` rule bans a
//! `+= dt` accumulator here); the spring takes the frame's `dt`.

use std::ffi::CString;

use plx_machine::machine::Measure;

use crate::consts::{MARGIN_X, MARGIN_Y, SCR_H, SCR_W};
use crate::label::{HAlign, Label, VAlign};
use crate::vstack::{Anchor, VStack};
use crate::hstack::Item;
use crate::{marquee, popover, theme, widgets, Painter, Rect, Spring};

/// How long the toast stands before it fades, at least: 8 s.
pub const LIFE_S: f32 = 8.0;

/// The card's size.
pub const CARD_W: f32 = 596.0;
pub const CARD_H: f32 = 232.0;
/// Air between the tab track's bottom edge and the card's top.
pub const BELOW_BAR: f32 = theme::space::SM;
/// The card's corner radius.
const CARD_RAD: f32 = 32.0;
/// The card's poster: 127x190, the 2:3 of a Plex poster, [`CARD_PAD`] in from the left.
const CARD_POSTER: (f32, f32) = (127.0, 190.0);
const CARD_PAD: f32 = 20.0;
/// Between the card's poster and its text, and from its text to the card's right edge.
const CARD_TEXT_GAP: f32 = 28.0;
const CARD_RIGHT_PAD: f32 = 36.0;

/// The pill's size.
pub const PILL_W: f32 = 560.0;
pub const PILL_H: f32 = 104.0;
/// The pill's poster, 2:3.
const PILL_POSTER: (f32, f32) = (49.0, 74.0);
const PILL_PAD: f32 = 40.0;
const PILL_TEXT_GAP: f32 = 20.0;

/// Between the lines of the text block.
const LINE_GAP: f32 = theme::space::MD;

/// Which of the two layouts is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Browsing: the glass card under the tab bar.
    Card,
    /// Playback: the solid pill in the lower right.
    Pill,
}

/// A corner of the safe area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Where the toast stands and how it is drawn: its shape, its corner, whether it is over video (no
/// glass, and it waits for the player's controls) and whether the tab track is drawn (a top corner
/// stands under it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub shape: Shape,
    pub corner: Corner,
    pub video: bool,
    pub bar: bool,
}

impl Place {
    /// The default while browsing: the card, top right, under the tab track.
    pub const CARD: Place = Place { shape: Shape::Card, corner: Corner::TopRight, video: false, bar: true };
    /// The default while watching: the pill, bottom right, in the player over video.
    pub const PILL: Place = Place { shape: Shape::Pill, corner: Corner::BottomRight, video: true, bar: false };
}

/// What a toast says: its words and the poster's address.
#[derive(Clone)]
pub struct Text {
    label: CString,
    title: CString,
    /// The pill has one line for a title; an episode names its show and itself there.
    pill_title: CString,
    subline: Option<CString>,
    /// The raw id of the server `thumb` is a path on.
    sid: u16,
    thumb: String,
}

impl Text {
    /// A toast's words. `subline` is the card's third line, absent when there is none.
    pub fn new(label: &str, title: &str, pill_title: &str, subline: Option<&str>, sid: u16, thumb: &str) -> Self {
        Self {
            label: cstring(label),
            title: cstring(title),
            pill_title: cstring(pill_title),
            subline: subline.map(cstring),
            sid,
            thumb: thumb.to_owned(),
        }
    }
}

/// A server's text as a C string: an interior NUL ends the run it was in, so it is dropped.
fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Where everything of one shape stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    pub frame: Rect,
    pub poster: Rect,
    /// The column the text stands in: its left edge and its width.
    pub text_x: f32,
    pub text_w: f32,
    pub rad: f32,
}

/// The frame of a `w` x `h` toast at `place`'s corner.
fn corner_frame(place: Place, w: f32, h: f32) -> Rect {
    let x = match place.corner {
        Corner::TopLeft | Corner::BottomLeft => MARGIN_X,
        Corner::TopRight | Corner::BottomRight => SCR_W - MARGIN_X - w,
    };
    let y = match (place.corner, place.bar) {
        (Corner::TopLeft | Corner::TopRight, true) => widgets::TOP_BAR_BOTTOM + BELOW_BAR,
        (Corner::TopLeft | Corner::TopRight, false) => MARGIN_Y,
        (Corner::BottomLeft | Corner::BottomRight, _) => SCR_H - MARGIN_Y - h,
    };
    Rect::new(x, y, w, h)
}

/// The layout at `place`.
pub fn frames(place: Place) -> Frames {
    match place.shape {
        Shape::Card => {
            let frame = corner_frame(place, CARD_W, CARD_H);
            let poster = Rect::new(frame.x + CARD_PAD, frame.cy() - CARD_POSTER.1 * 0.5, CARD_POSTER.0, CARD_POSTER.1);
            let text_x = poster.x + poster.w + CARD_TEXT_GAP;
            Frames { frame, poster, text_x, text_w: frame.x + frame.w - CARD_RIGHT_PAD - text_x, rad: CARD_RAD }
        }
        Shape::Pill => {
            let frame = corner_frame(place, PILL_W, PILL_H);
            let poster = Rect::new(frame.x + PILL_PAD, frame.cy() - PILL_POSTER.1 * 0.5, PILL_POSTER.0, PILL_POSTER.1);
            let text_x = poster.x + poster.w + PILL_TEXT_GAP;
            Frames { frame, poster, text_x, text_w: frame.x + frame.w - PILL_PAD - text_x, rad: PILL_H * 0.5 }
        }
    }
}

/// The type sizes of `shape`: label, title.
fn sizes(shape: Shape) -> (i32, i32) {
    match shape {
        Shape::Card => (theme::size::LABEL, theme::size::TITLE),
        Shape::Pill => (theme::size::CAPTION, theme::size::BODY),
    }
}

/// The toast's state: what it says, how long it has stood, and its fade.
pub struct LibraryToast {
    text: Option<Text>,
    place: Place,
    /// The frame-clock reading (ms) the toast began to stand in `shape`; a pill that waits moves it forward.
    since: u32,
    /// The reading of the last step, to measure a wait.
    last: u32,
    /// Seconds the toast has stood in `shape`, as of the last step.
    age: f32,
    fade: Spring,
}

impl Default for LibraryToast {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryToast {
    pub const fn new() -> Self {
        Self { text: None, place: Place::CARD, since: 0, last: 0, age: 0.0, fade: Spring::at(0.0) }
    }

    /// Announce `text` at frame-clock reading `now_ms`; one already standing is replaced and its life
    /// starts again.
    pub fn show(&mut self, text: Text, now_ms: u32) {
        self.text = Some(text);
        self.since = now_ms;
        self.last = now_ms;
        self.age = 0.0;
    }

    /// Is anything standing, a fading toast included?
    pub fn visible(&self) -> bool {
        self.text.is_some()
    }

    /// How far past its column `shape`'s title runs: the distance it scrolls, 0 for one that fits.
    fn travel(&self, shape: Shape, measure: &dyn Measure) -> f32 {
        let Some(text) = &self.text else { return 0.0 };
        let (_, size) = sizes(shape);
        let title = match shape {
            Shape::Card => &text.title,
            Shape::Pill => &text.pill_title,
        };
        let text_w = frames(Place { shape, ..Place::CARD }).text_w;
        (measure.width(title, size, true) - text_w).max(0.0)
    }

    /// Seconds a toast of `shape` stands: [`LIFE_S`], or longer when its title must scroll: the beat,
    /// the travel at the toast's speed, the beat.
    pub fn life(&self, shape: Shape, measure: &dyn Measure) -> f32 {
        let travel = self.travel(shape, measure);
        if travel == 0.0 {
            return LIFE_S;
        }
        let beat = marquee::TOAST.hold_ms / 1000.0;
        LIFE_S.max(beat + travel / marquee::TOAST.speed + beat)
    }

    /// Advance to frame-clock reading `now_ms` (`dt` seconds after the last) at `place`. `held` is the
    /// player's controls being up: over video the toast waits (fades out, its life not started);
    /// while browsing it is ignored. Returns whether pixels are moving (the
    /// fade or the title's scroll), so the loop owes the toast a frame; a toast at rest asks only to be
    /// woken, so its end of life is not slept through.
    pub fn step(&mut self, now_ms: u32, dt: f32, place: Place, held: bool, measure: &dyn Measure) -> bool {
        if self.text.is_none() {
            return false;
        }
        if place != self.place {
            self.place = place;
            self.since = now_ms;
        }
        let shape = place.shape;
        let waiting = place.video && held;
        if waiting {
            self.since = self.since.wrapping_add(now_ms.wrapping_sub(self.last));
        }
        self.last = now_ms;
        self.age = now_ms.wrapping_sub(self.since) as f32 / 1000.0;
        let standing = !waiting && self.age < self.life(shape, measure);
        let target = if standing { 1.0 } else { 0.0 };
        self.fade.step(target, popover::K_APPEAR, dt);
        let settled = self.fade.land(target, dt);
        if settled && target == 0.0 && !waiting {
            self.text = None;
            return true;
        }
        let beat = marquee::TOAST.hold_ms / 1000.0;
        let travel = self.travel(shape, measure);
        let scrolling = standing && travel > 0.0 && self.age >= beat && self.age < beat + travel / marquee::TOAST.speed;
        if !settled || scrolling {
            return true;
        }
        if !waiting {
            plx_machine::motion::report::note_wait();
        }
        false
    }

    /// How opaque the toast is, 0 to 1.
    pub fn opacity(&self) -> f32 {
        self.fade.pos.clamp(0.0, 1.0)
    }

    /// Draw over everything the frame has drawn. Nothing for a toast that has no text or is faded out.
    pub fn draw(&self, p: Painter, measure: &dyn Measure) {
        let Some(text) = &self.text else { return };
        let opacity = self.opacity();
        // A blur source pass re-draws the page at quarter size to feed the glass; the toast is no part of it.
        if opacity <= 0.0 || plx_gfx::gfx::blur_source_pass() {
            return;
        }
        let f = frames(self.place);
        match self.place.shape {
            Shape::Card if !self.place.video => {
                let glass = widgets::Glass::DYNAMIC_BACKDROP.backdrop(
                    p,
                    f.frame,
                    0.0,
                    f.rad,
                    [1.0, 1.0, 1.0, opacity],
                    plx_gfx::gfx::GlassRim::Standing,
                    widgets::chip_face(crate::hold_hint::glass_face(), opacity),
                    theme::Material::UltraThin,
                );
                if !glass {
                    let boost = theme::GLASS_RIM_LIGHT[3] - theme::GLASS_RIM[3];
                    p.alpha(opacity).rect_rimmed(
                        f.frame, f.rad, theme::TOAST_CARD_TOP, theme::TOAST_CARD_BOT, theme::GLASS_RIM, boost,
                    );
                }
            }
            // Over video, or the pill: the player panel's solid sheet.
            _ => p.alpha(opacity).rect(f.frame, f.rad, theme::TOAST_PILL_TOP, theme::TOAST_PILL_BOT, 0.0),
        }
        let p = p.alpha(opacity);
        widgets::draw_card(p, f.poster, text.sid, &text.thumb, widgets::POSTER_RES, theme::STILL_RADIUS, false, 1.0);
        self.draw_text(p, text, f, measure);
    }

    fn draw_text(&self, p: Painter, text: &Text, f: Frames, measure: &dyn Measure) {
        let shape = self.place.shape;
        let (label_sz, title_sz) = sizes(shape);
        let subline = match shape {
            Shape::Card => text.subline.as_deref(),
            Shape::Pill => None,
        };
        let heights = [measure.cap_h(label_sz), measure.cap_h(title_sz)];
        let items = [
            Item::new(heights[0]),
            Item::new(heights[1]),
            if subline.is_some() { Item::new(measure.cap_h(label_sz)) } else { Item::absent() },
        ];
        let stack = VStack::new(&items, LINE_GAP, Anchor::Centre(f.frame.cy()));
        for span in stack.placed() {
            let line = Rect::new(f.text_x, span.y, f.text_w, span.h);
            match span.i {
                0 => self.draw_quiet(p, &text.label, label_sz, line, measure),
                1 => self.draw_title(p, text, title_sz, line, measure),
                _ => {
                    if let Some(subline) = subline {
                        self.draw_quiet(p, subline, label_sz, line, measure);
                    }
                }
            }
        }
    }

    /// A label or subline: SECONDARY ink, cut with an ellipsis where it overruns its column.
    fn draw_quiet(&self, p: Painter, s: &std::ffi::CStr, size: i32, line: Rect, measure: &dyn Measure) {
        let fitted = measure.fit_line(&s.to_string_lossy(), line.w, size, false);
        Label::new(fitted.as_ptr(), size, theme::TOAST_LABEL).v(VAlign::CapTop).h(HAlign::Start).draw(p, line);
    }

    /// The title: bold primary ink; one that overruns its column rests, scrolls once to its end and
    /// rests ([`marquee::TOAST`]).
    fn draw_title(&self, p: Painter, text: &Text, size: i32, line: Rect, measure: &dyn Measure) {
        let title = match self.place.shape {
            Shape::Card => &text.title,
            Shape::Pill => &text.pill_title,
        };
        let label = Label::new(title.as_ptr(), size, theme::TEXT_PRIMARY).bold().v(VAlign::CapTop);
        let run_w = measure.width(title, size, true);
        if run_w <= line.w {
            label.h(HAlign::Start).draw(p, line);
            return;
        }
        let rtl = plx_gfx::text::is_rtl_paragraph(&title.to_string_lossy());
        let off = marquee::TOAST.reveal_once_at(self.age * 1000.0, run_w, line.w, rtl);
        // The window is the line's cap band grown to the font's line height, so a descender is not cut.
        let lead = (measure.line_h(size) - line.h) * 0.5;
        p.clip(Rect::new(line.x, line.y - lead, line.w, line.h + 2.0 * lead));
        label.h(HAlign::Left).draw(p, Rect::new(line.x + off, line.y, run_w, line.h));
        p.clip_clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::FixtureMeasure;

    fn text(title: &str) -> Text {
        Text::new("Now in Plex", title, title, None, 1, "/library/metadata/1/thumb/1")
    }

    fn toast(title: &str) -> LibraryToast {
        let mut t = LibraryToast::new();
        t.show(text(title), 0);
        t
    }

    /// Steps `t` for `frames` frames of 1/60 s from `clock`, which it advances: the frame clock is whole ms.
    fn run(t: &mut LibraryToast, clock: &mut u32, frames: u32, place: Place, held: bool) -> bool {
        let mut moved = false;
        for _ in 0..frames {
            *clock = clock.wrapping_add(1000 / 60);
            moved = t.step(*clock, 1.0 / 60.0, place, held, &FixtureMeasure);
        }
        moved
    }

    /// The card stands on the safe margin, a rung under the tab track, and its text column is inside it.
    #[test]
    fn the_card_stands_on_the_safe_margin_under_the_tab_track() {
        let f = frames(Place::CARD);
        assert_eq!((f.frame.w, f.frame.h), (596.0, 232.0));
        assert_eq!(f.frame.x + f.frame.w, SCR_W - MARGIN_X);
        assert_eq!(f.frame.y, widgets::TOP_BAR_BOTTOM + 16.0);
        assert!(f.poster.x + f.poster.w < f.text_x && f.text_x + f.text_w < f.frame.x + f.frame.w);
        assert_eq!((f.poster.w, f.poster.h), (127.0, 190.0));
    }

    /// The card's glass region (the card grown by the blur's reach) is the one glass in the app
    /// past the budget a moving host holds 60 fps under, by 5%: the card's 596x232 is the design's.
    /// The television's frame time with it is owed (`PLAN.md` step 8); this pins how far over it is
    /// so a larger card cannot pass unremarked.
    #[test]
    fn the_cards_blur_region_is_within_five_percent_of_the_budget() {
        let f = frames(Place::CARD).frame;
        let reg = plx_gfx::gfx::blur_region(f.x, f.y, f.w, f.h);
        let area = reg[2] * reg[3];
        assert!(
            area <= plx_gfx::gfx::GLASS_REGION_BUDGET * 1.05,
            "the card's region is {area:.0} px^2 against the {:.0} a moving host carries",
            plx_gfx::gfx::GLASS_REGION_BUDGET
        );
    }

    /// The pill stands in the lower right corner of the safe area.
    #[test]
    fn the_pill_stands_in_the_lower_right_inside_the_safe_area() {
        let f = frames(Place::PILL);
        assert_eq!((f.frame.w, f.frame.h), (560.0, 104.0));
        assert!(crate::consts::inside_safe(f.frame));
        assert_eq!(f.frame.x + f.frame.w, SCR_W - MARGIN_X);
        assert_eq!(f.frame.y + f.frame.h, SCR_H - MARGIN_Y);
    }

    /// A title that fits stands eight seconds; one that does not stands the beat, its travel at
    /// 80 px/s and the beat, and never less than eight.
    #[test]
    fn a_clipped_title_lives_its_scroll_and_never_under_eight_seconds() {
        let m = FixtureMeasure;
        let short = toast("Up");
        assert_eq!(short.life(Shape::Card, &m), LIFE_S);
        let long = toast(&"W".repeat(60));
        let travel = m.width(&long.text.as_ref().unwrap().title, theme::size::TITLE, true) - frames(Place::CARD).text_w;
        assert!(travel > 400.0, "the fixture: the title is far wider than its column");
        assert_eq!(long.life(Shape::Card, &m), 1.0 + travel / 80.0 + 1.0);
        let barely = toast(&"W".repeat(20));
        assert_eq!(barely.life(Shape::Card, &m), LIFE_S, "a short scroll is still eight seconds");
    }

    /// The toast fades in, stands its life, fades out and is gone.
    #[test]
    fn the_toast_fades_in_stands_eight_seconds_and_goes() {
        let (mut t, mut clock) = (toast("Up"), 0);
        run(&mut t, &mut clock, 60, Place::CARD, false);
        assert!(t.opacity() > 0.99, "after a second it is fully in");
        run(&mut t, &mut clock, 6 * 60, Place::CARD, false);
        assert!(t.visible() && t.opacity() > 0.99, "and holds until the eighth second");
        assert!(!run(&mut t, &mut clock, 1, Place::CARD, false), "a toast at rest moves nothing, so asks for no frame");
        run(&mut t, &mut clock, 60 + 90, Place::CARD, false);
        assert!(!t.visible(), "then it fades and is removed");
        assert!(!run(&mut t, &mut clock, 1, Place::CARD, false), "and a removed toast asks for no frame");
    }

    /// Over video the toast waits while the player's controls are up, its life not begun; browsing it does not.
    #[test]
    fn over_video_the_toast_waits_for_the_player_controls_and_browsing_it_does_not() {
        let (mut pill, mut clock) = (toast("Up"), 0);
        run(&mut pill, &mut clock, 600, Place::PILL, true);
        assert!(pill.visible() && pill.opacity() < 0.01, "ten seconds held: nothing shown, nothing spent");
        run(&mut pill, &mut clock, 4 * 60, Place::PILL, false);
        assert!(pill.visible() && pill.opacity() > 0.99, "released, it shows and has not spent the wait");
        let (mut card, mut clock) = (toast("Up"), 0);
        run(&mut card, &mut clock, 60, Place::CARD, true);
        assert!(card.opacity() > 0.99);
    }

    /// Starting playback starts the life again, so the pill is not cut short by the time the card spent.
    #[test]
    fn a_change_of_shape_starts_the_life_again() {
        let (mut t, mut clock) = (toast("Up"), 0);
        run(&mut t, &mut clock, 4 * 60, Place::CARD, false);
        run(&mut t, &mut clock, 1 + 3 * 60, Place::PILL, false);
        assert!(t.visible() && t.opacity() > 0.99);
    }

    /// The life is measured on the frame clock, so a clock that wraps does not end it.
    #[test]
    fn the_life_survives_the_frame_clock_wrapping() {
        let mut t = LibraryToast::new();
        let mut clock = u32::MAX - 1500;
        t.show(text("Up"), clock);
        run(&mut t, &mut clock, 3 * 60, Place::CARD, false);
        assert!(clock < 3000, "the fixture: the clock wrapped");
        assert!(t.visible() && t.opacity() > 0.99);
    }

    /// Each corner puts either shape against that corner of the safe area; a top corner sits under the
    /// tab track wherever it is drawn (over a trailer preview too) and on the safe margin in the player.
    #[test]
    fn each_corner_stands_in_its_corner_of_the_safe_area() {
        for shape in [Shape::Card, Shape::Pill] {
            for (video, bar) in [(false, true), (true, true), (true, false)] {
                let at = |corner| frames(Place { shape, corner, video, bar }).frame;
                let (tl, tr, bl, br) = (at(Corner::TopLeft), at(Corner::TopRight), at(Corner::BottomLeft), at(Corner::BottomRight));
                assert_eq!((tl.x, bl.x), (MARGIN_X, MARGIN_X));
                assert_eq!((tr.x + tr.w, br.x + br.w), (SCR_W - MARGIN_X, SCR_W - MARGIN_X));
                assert_eq!((bl.y + bl.h, br.y + br.h), (SCR_H - MARGIN_Y, SCR_H - MARGIN_Y));
                let top = if bar { widgets::TOP_BAR_BOTTOM + BELOW_BAR } else { MARGIN_Y };
                assert_eq!((tl.y, tr.y), (top, top));
                for f in [tl, tr, bl, br] {
                    assert!(crate::consts::inside_safe(f), "{shape:?} video={video}: {f:?}");
                }
            }
        }
    }

    /// A server's title with a NUL in it still reads.
    #[test]
    fn an_interior_nul_in_a_title_is_dropped() {
        assert_eq!(text("a\0b").title.to_str().unwrap(), "ab");
    }
}
