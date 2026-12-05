//! **The "new in your library" toast's words and its place in the frame** (`ui::library_toast`
//! draws them). The data layer decides when something is announced and hands over one
//! `stores::library_toast::Toast`; this reads it into the three lines the widget draws and steps the
//! widget once a frame with the facts only the application has: whether a video is playing, whether
//! the player's controls are up (over video the toast waits for them, `ui/library_toast.rs`) and the
//! viewer's size and corners (`route::library_toast`, Settings > System > New in your library).
//!
//! One new item names itself (an episode its show, its season and episode and its own title);
//! several episodes of one show name the show and the count, and the season when they share one;
//! anything else is a count ("5 new items"). The poster is the first item's `thumb`, which for an
//! episode is its show's poster (`pms::parse_item`), drawn through the one poster path
//! (`widgets::draw_card`), so no image is loaded here.

use plx_data::pms::{PmsMovie, KIND_EPISODE};
use plx_data::stores::library_toast::Toast;
use plx_os::i18n::msg;
use plx_plex::plex::session::{LibraryToastPrefs, ToastCorner, ToastSize};
use plx_ui::library_toast::{Corner, Place, Shape, Text};

use super::{bridge, run::Frame, App};

/// What `toast` says, or `None` when the server answered none of its items.
pub(crate) fn text_of(toast: &Toast) -> Option<Text> {
    let first = toast.items.first()?;
    let sid = toast.sid.raw();
    let named = |m: &PmsMovie| if m.show_title.is_empty() { m.title.clone() } else { m.show_title.clone() };
    if toast.total == 1 {
        let numbered = first.kind == KIND_EPISODE && first.season_index > 0 && first.ep_index > 0;
        if !numbered {
            let label = msg::widgets_library_toast_now_in_plex();
            return Some(Text::new(label, &first.title, &first.title, None, sid, &first.thumb));
        }
        let label = msg::widgets_library_toast_new_episode(i64::from(first.season_index), i64::from(first.ep_index));
        let show = named(first);
        let pill = format!("{show}: {}", first.title);
        return Some(Text::new(&label, &show, &pill, Some(&first.title), sid, &first.thumb));
    }
    let one_show = first.kind == KIND_EPISODE
        && toast.items.iter().all(|m| m.kind == KIND_EPISODE && m.show_rk == first.show_rk)
        && toast.groups.iter().all(|g| g.root_id.is_some() && g.root_id == toast.groups[0].root_id);
    if one_show {
        let show = named(first);
        let season = (toast.groups.len() == 1 && first.season_index > 0)
            .then(|| msg::widgets_library_toast_season(i64::from(first.season_index)));
        let label = msg::widgets_library_toast_new_episodes(toast.total as i64);
        return Some(Text::new(&label, &show, &show, season.as_deref(), sid, &first.thumb));
    }
    let title = msg::widgets_library_toast_new_items(toast.total as i64);
    Some(Text::new(msg::widgets_library_toast_now_in_plex(), &title, &title, None, sid, &first.thumb))
}

/// Is the toast over video: the player is the route, or the hardware video plane is bound (the trailer
/// preview binds it on a page). Glass is never drawn over video, so this picks the pill.
fn over_video(player_route: bool, plane_bound: bool) -> bool {
    player_route || plane_bound
}

/// Where the viewer's settings put the toast. `watching` is the player route, the one fact the store's
/// Default grouping also reads: it picks the state's shape (the card while browsing and the pill while
/// watching by default) and corner. `video` is the hardware plane under the frame (the player, or a
/// trailer preview on a page): no glass there.
fn place_of(prefs: LibraryToastPrefs, watching: bool, video: bool) -> Place {
    let shape = match prefs.size {
        ToastSize::Default if watching => Shape::Pill,
        ToastSize::Default => Shape::Card,
        ToastSize::Card => Shape::Card,
        ToastSize::Pill => Shape::Pill,
    };
    let corner = match if watching { prefs.pill_corner } else { prefs.card_corner } {
        ToastCorner::TopLeft => Corner::TopLeft,
        ToastCorner::TopRight => Corner::TopRight,
        ToastCorner::BottomLeft => Corner::BottomLeft,
        ToastCorner::BottomRight => Corner::BottomRight,
    };
    Place { shape, corner, video, bar: !watching }
}

/// One frame: take a toast the pump made ready, then step the widget. `true` when the toast changed
/// what is on screen, so the loop owes a frame.
pub(crate) fn update(app: &mut App, fr: &Frame, ready: bool) -> bool {
    let watching = matches!(app.route(), super::AppArg::Player);
    let video = over_video(watching, app.player.video_plane_bound);
    let mut bridge = app.runtime.bridge(&mut app.bridge);
    #[cfg(feature = "devtriggers")]
    if demo::take() {
        // A synthetic toast through the same `text_of` and `show` a real one takes.
        let sample = PmsMovie { title: "Library toast sample".to_owned(), ..Default::default() };
        let toast = Toast { sid: plx_plex::plex::ServerId::from_raw(0), total: 1, items: vec![sample], groups: Vec::new() };
        if let Some(text) = text_of(&toast) {
            app.library_toast.show(text, fr.now);
        }
    }
    if ready {
        if let Some(text) = bridge.take_library_toast().as_ref().and_then(text_of) {
            app.library_toast.show(text, fr.now);
        }
    }
    // `libtoast` (a dev trigger) forces a shape: the simulator plays no video, so it has no route to read one from.
    let (place, held) = if let Some(shape) = app.scenarios.shots.libtoast_shape {
        // The forced shape in its default place, whatever the settings say.
        (if shape == Shape::Pill { Place::PILL } else { Place::CARD }, false)
    } else if watching {
        // `fr.player` is set later in the frame (`publish_resources`), so here it still holds the value
        // `Frame::begin` gave it, `false`: the route is read directly.
        (place_of(plx_media::route::library_toast(), true, video), bridge::player(&app.pages).is_some_and(|p| p.hud_up(&app.player.session, fr.now)))
    } else {
        (place_of(plx_media::route::library_toast(), false, video), false)
    };
    #[cfg(feature = "devtriggers")]
    demo::trace(ready, place.shape, held, app.library_toast.visible(), fr.now);
    app.library_toast.step(fr.now, fr.dt, place, held, bridge.measure())
}

/// **The debug-build on-demand trigger** (`devtriggers` only, so no release build has it): the
/// remote's BLUE button queues one sample toast, shown by [`update`] on the next frame in the shape
/// the route gives it and waiting for the player's controls like a real one.
#[cfg(feature = "devtriggers")]
mod demo {
    use plx_ui::library_toast::Shape;
    use std::sync::atomic::{AtomicBool, Ordering};

    static QUEUED: AtomicBool = AtomicBool::new(false);

    pub(super) fn queue() {
        QUEUED.store(true, Ordering::Relaxed);
    }

    /// The event log's view of the toast's stages (pump ready, shape, held, standing), one line per change.
    pub(super) fn trace(ready: bool, shape: Shape, held: bool, standing: bool, now: u32) {
        use std::sync::atomic::AtomicU32;
        static LAST: AtomicU32 = AtomicU32::new(0);
        let word = u32::from(ready) | (u32::from(shape == Shape::Pill) << 1) | (u32::from(held) << 2) | (u32::from(standing) << 3);
        if standing || ready {
            if LAST.swap(word, Ordering::Relaxed) != word {
                plx_base::eventlog::log(&format!("libtoast: ready={ready} pill={} held={held} standing={standing} now={now}", shape == Shape::Pill));
            }
        } else {
            LAST.store(0, Ordering::Relaxed);
        }
    }

    pub(super) fn take() -> bool {
        QUEUED.swap(false, Ordering::Relaxed)
    }
}

/// LG's BLUE colour button: `wcode` 489 with `sym` 0 (`docs/remote-keys.md` §9). No page or the player binds it.
#[cfg(feature = "devtriggers")]
pub(crate) fn demo_key(sym: u32, wcode: u32) -> bool {
    let blue = sym == 0 && wcode == 489;
    if blue {
        demo::queue();
    }
    blue
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_settings_choose_the_shape_per_state_and_the_corner_per_state() {
        use plx_plex::plex::session::{LibraryToastPrefs, ToastCorner, ToastSize};
        use plx_ui::library_toast::{Corner, Place, Shape};
        let d = LibraryToastPrefs::DEFAULT;
        assert_eq!(super::place_of(d, false, false), Place::CARD);
        assert_eq!(super::place_of(d, true, true), Place::PILL);
        let card = LibraryToastPrefs { size: ToastSize::Card, pill_corner: ToastCorner::TopLeft, ..d };
        assert_eq!(super::place_of(card, true, true), Place { shape: Shape::Card, corner: Corner::TopLeft, video: true, bar: false });
        let pill = LibraryToastPrefs { size: ToastSize::Pill, card_corner: ToastCorner::BottomLeft, ..d };
        assert_eq!(super::place_of(pill, false, false), Place { shape: Shape::Pill, corner: Corner::BottomLeft, video: false, bar: true });
        // A trailer preview on a page: browsing's shape and corner, under the tab track, drawn solid.
        assert_eq!(super::place_of(d, false, true), Place { video: true, ..Place::CARD });
    }

    #[test]
    fn video_on_the_route_or_the_plane_is_the_pill() {
        assert!(super::over_video(true, false));
        assert!(super::over_video(false, true));
        assert!(!super::over_video(false, false));
    }

    /// A slow frame (a video playing on this set) counts its real time toward the toast's waits, which the
    /// animation `dt`'s 50 ms clamp did not: at 8 frames a second the 30 s quiet wait took a minute.
    #[test]
    fn a_slow_frame_counts_its_real_time() {
        assert_eq!(super::super::run::wall_ms_for_test(1_125, 1_000), 125);
        assert_eq!(super::super::run::wall_ms_for_test(1_000, 0), 0);
        assert_eq!(super::super::run::wall_ms_for_test(90_000, 1_000), 1_000);
    }
}
