//! The toast's policy against scrubbed feed values: no registry, no worker, time from `dt` alone.

use super::*;
use crate::captured_store_fixture::{key, roster};
use plx_machine::landgate::Gate;

const S: u64 = 1_000_000;

struct Rig {
    store: LibraryToastStore,
    gate: Gate,
    keys: ClientKeys,
    admin: bool,
    pass: Vec<ServerId>,
    grouping: Option<ToastGrouping>,
    playing: bool,
}

fn sid(raw: u16) -> ServerId {
    ServerId::from_raw(raw)
}

fn rig() -> Rig {
    Rig { store: Default::default(), gate: Gate::default(), keys: owned(&[1]), admin: true, pass: Vec::new(), grouping: Some(ToastGrouping::Default), playing: false }
}

/// Servers `raws`, each owned by this account.
fn owned(raws: &[u16]) -> ClientKeys {
    let rows: Vec<_> = raws.iter().map(|&r| (r, Some(key(u32::from(r))), "")).collect();
    roster(&rows, 1, 1)
}

impl Rig {
    /// One pump of `us` microseconds.
    fn pump(&mut self, us: u64) -> bool {
        let input = ToastInput { keys: &self.keys, admin: self.admin, pass: &self.pass, dt_us: us as u32, grouping: self.grouping, playing: self.playing };
        self.store.pump(&self.gate, &input)
    }

    /// `secs` seconds in one-second pumps.
    fn wait(&mut self, secs: u64) {
        for _ in 0..secs {
            self.pump(S);
        }
    }

    fn feed(&mut self, on: u16, library: Vec<LibraryEntry>, activity: Vec<ActivityEntry>) {
        self.store.feed(vec![NotifyFeed { sid: sid(on), library, activity }]);
        self.pump(0);
    }

    /// An item the server added: its state-0 frame, then its finished frame.
    fn add(&mut self, id: &str, kind: LibraryKind, title: &str) {
        let added = LibraryEntry { parent_id: Some("p".into()), root_id: Some("r".into()), ..entry(id, kind, LibraryState::Added, "") };
        self.feed(1, vec![added, entry(id, kind, LibraryState::Created, title)], vec![]);
    }

    /// The ids of the one lookup the store emitted, answered with one row per id.
    fn lookup(&mut self) -> Option<Vec<String>> {
        let mut jobs = self.store.take_jobs();
        assert!(jobs.len() <= 1, "one lookup at a time");
        let StoreJob::LibraryToast(job, port) = jobs.pop()? else { panic!("not a toast lookup") };
        let rows = job.req.ids().iter().map(|id| PmsMovie { rk: id.clone(), title: format!("Title {id}"), ..Default::default() }).collect();
        port.done(job.addr, LibraryToastAnswer(rows));
        Some(job.req.ids().to_vec())
    }
}

impl Rig {
    /// An episode of show `root` the server added.
    fn add_episode(&mut self, id: &str, root: &str) {
        let added = LibraryEntry { parent_id: Some(format!("{root}-s1")), root_id: Some(root.into()), ..entry(id, LibraryKind::Episode, LibraryState::Added, "") };
        self.feed(1, vec![added, entry(id, LibraryKind::Episode, LibraryState::Created, &format!("Show {root} {id}"))], vec![]);
    }

    /// Release, look up and land a toast; its ids.
    fn toast(&mut self) -> Option<Vec<String>> {
        let ids = self.lookup()?;
        self.pump(0);
        self.store.take_toast().expect("the lookup lands");
        Some(ids)
    }
}

fn entry(id: &str, kind: LibraryKind, state: LibraryState, title: &str) -> LibraryEntry {
    LibraryEntry { item_id: id.into(), kind, state, section: Some("5".into()), title: title.into(), parent_id: None, root_id: None }
}

fn job(kind: ActivityKind, phase: ActivityPhase, uuid: &str, subtitle: &str) -> ActivityEntry {
    ActivityEntry { uuid: uuid.into(), kind, phase, subtitle: subtitle.into(), progress: None }
}

#[test]
fn a_finished_episode_is_announced_once_the_feed_has_been_quiet_for_the_cool_down() {
    let mut r = rig();
    for _ in 0..3 {
        r.add("5003", LibraryKind::Episode, "Show A S01 E01");
    }
    r.wait(29);
    assert_eq!(r.lookup(), None, "29 s after the last item is too soon");
    r.wait(1);
    assert_eq!(r.lookup(), Some(vec!["5003".into()]), "the three finished frames are one item");
    assert!(r.pump(0));
    let toast = r.store.take_toast().expect("the answer lands into a toast");
    assert_eq!((toast.sid, toast.total, toast.items[0].title.as_str()), (sid(1), 1, "Title 5003"));
    assert!(r.store.take_toast().is_none());
}

#[test]
fn items_added_close_together_are_one_toast() {
    let mut r = rig();
    for (i, id) in ["1", "2", "3"].into_iter().enumerate() {
        r.add(id, LibraryKind::Episode, &format!("Show A S01 E0{i}"));
        r.wait(10);
    }
    r.add("4", LibraryKind::Movie, "Movie A");
    r.wait(29);
    assert_eq!(r.lookup(), None, "each new item restarts the quiet");
    r.wait(1);
    assert_eq!(r.lookup(), Some(vec!["1".into(), "2".into(), "3".into(), "4".into()]));
    r.pump(0);
    assert_eq!(r.store.take_toast().map(|t| t.total), Some(4));
}

#[test]
fn a_toast_never_follows_another_within_the_cool_down_even_from_another_server() {
    let mut r = rig();
    r.keys = owned(&[1, 2]);
    r.add("1", LibraryKind::Movie, "Movie A");
    r.feed(2, vec![entry("2", LibraryKind::Movie, LibraryState::Added, ""), entry("2", LibraryKind::Movie, LibraryState::Created, "Movie B")], vec![]);
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["1".into()]));
    r.pump(0);
    assert!(r.store.take_toast().is_some());
    r.wait(29);
    assert_eq!(r.lookup(), None, "server 2's batch has been quiet, but a toast was out 29 s ago");
    r.wait(1);
    assert_eq!(r.lookup(), Some(vec!["2".into()]));
}

#[test]
fn only_the_admin_profile_on_an_owned_server_is_announced() {
    let mut r = rig();
    r.admin = false;
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(120);
    r.admin = true;
    r.wait(120);
    assert_eq!(r.lookup(), None, "what the member profile saw is gone, not held");

    r.keys = roster(&[(1, Some(key(1)), "a friend")], 1, 1);
    r.add("2", LibraryKind::Movie, "Movie B");
    r.wait(120);
    assert_eq!(r.lookup(), None, "a share is not ours");
}

#[test]
fn a_show_frame_is_not_announced_and_a_movie_is() {
    let mut r = rig();
    r.add("1", LibraryKind::Show, "Show A");
    r.add("2", LibraryKind::Movie, "Movie A");
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["2".into()]));
}

#[test]
fn with_a_pass_an_item_waits_for_its_credits_and_the_intros_batch() {
    let mut r = rig();
    r.pass = vec![sid(1)];
    r.add("1", LibraryKind::Episode, "Show A S01 E01");
    r.feed(1, vec![], vec![job(ActivityKind::Intros, ActivityPhase::Started, "i", "")]);
    r.wait(60);
    assert_eq!(r.lookup(), None, "nothing has been detected");
    r.feed(1, vec![], vec![job(ActivityKind::Credits, ActivityPhase::Ended, "c", "Show A S01 E01")]);
    for _ in 0..1000 {
        r.feed(1, vec![], vec![job(ActivityKind::Intros, ActivityPhase::Updated, "i", "Season 1")]);
    }
    assert_eq!(r.lookup(), None, "the credits are done, the intros batch is not, and its updates change nothing");
    r.feed(1, vec![], vec![job(ActivityKind::Intros, ActivityPhase::Ended, "i", "")]);
    assert_eq!(r.lookup(), Some(vec!["1".into()]));
}

#[test]
fn with_a_pass_credits_that_ended_before_the_item_finished_still_count() {
    let mut r = rig();
    r.pass = vec![sid(1)];
    r.feed(1, vec![], vec![job(ActivityKind::Credits, ActivityPhase::Ended, "c", "Movie A")]);
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["1".into()]));
}

#[test]
fn with_a_pass_an_item_is_announced_after_five_minutes_without_detection() {
    let mut r = rig();
    r.pass = vec![sid(1)];
    r.add("1", LibraryKind::Episode, "Show A S01 E01");
    r.wait(299);
    assert_eq!(r.lookup(), None);
    r.wait(1);
    assert_eq!(r.lookup(), Some(vec!["1".into()]));
}

#[test]
fn without_a_pass_the_finished_frame_is_enough_whatever_detection_is_doing() {
    let mut r = rig();
    r.add("1", LibraryKind::Episode, "Show A S01 E01");
    r.feed(1, vec![], vec![job(ActivityKind::Intros, ActivityPhase::Started, "i", "")]);
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["1".into()]));
}

#[test]
fn a_file_the_server_deleted_and_created_again_is_not_new() {
    let mut r = rig();
    r.feed(1, vec![entry("5003", LibraryKind::Episode, LibraryState::Deleted, "Show A S01 E01")], vec![]);
    r.wait(3);
    for _ in 0..3 {
        r.add("5010", LibraryKind::Episode, "Show A S01 E01");
    }
    r.wait(120);
    assert_eq!(r.lookup(), None, "the same title under a new id within seconds of its delete");

    r.wait(120);
    r.add("5011", LibraryKind::Episode, "Show A S01 E01");
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["5011".into()]), "long after the delete it is new");
}

#[test]
fn an_item_deleted_before_its_toast_is_not_announced() {
    let mut r = rig();
    r.add("1", LibraryKind::Movie, "Movie A");
    r.feed(1, vec![entry("1", LibraryKind::Movie, LibraryState::Deleted, "Movie A")], vec![]);
    r.wait(60);
    assert_eq!(r.lookup(), None);
}

#[test]
fn a_refused_lookup_drops_its_toast_and_the_next_batch_is_asked_for() {
    let mut r = rig();
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    let mut jobs = r.store.take_jobs();
    let StoreJob::LibraryToast(job, port) = jobs.pop().unwrap() else { panic!("not a toast lookup") };
    port.refused(job.addr);
    assert!(!r.pump(0));
    assert!(r.store.take_toast().is_none());
    r.add("2", LibraryKind::Movie, "Movie B");
    r.wait(60);
    assert_eq!(r.lookup(), Some(vec!["2".into()]));
}

#[test]
fn a_batch_past_the_cap_is_counted_and_only_the_first_items_are_looked_up() {
    let mut r = rig();
    let many: Vec<_> = (0..MAX_PENDING + 10)
        .flat_map(|i| [
            entry(&i.to_string(), LibraryKind::Episode, LibraryState::Added, ""),
            entry(&i.to_string(), LibraryKind::Episode, LibraryState::Created, &format!("Show A S01 E{i}")),
        ])
        .collect();
    r.feed(1, many, vec![]);
    r.wait(30);
    let ids = r.lookup().expect("a lookup");
    assert_eq!(ids.len(), LOOKUP);
    r.pump(0);
    assert_eq!(r.store.take_toast().map(|t| t.total), Some(MAX_PENDING + 10));
}

#[test]
fn a_lookup_that_answers_nothing_shows_no_toast() {
    let mut r = rig();
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    let StoreJob::LibraryToast(job, port) = r.store.take_jobs().pop().unwrap() else { panic!("not a toast lookup") };
    port.done(job.addr, LibraryToastAnswer(Vec::new()));
    assert!(!r.pump(0));
    assert!(r.store.take_toast().is_none());
}

#[test]
fn a_reset_forgets_what_was_waiting_and_ignores_the_answer_still_out() {
    let mut r = rig();
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    let StoreJob::LibraryToast(job, port) = r.store.take_jobs().pop().unwrap() else { panic!("not a toast lookup") };
    r.store.reset();
    port.done(job.addr, LibraryToastAnswer(vec![PmsMovie::default()]));
    r.wait(60);
    assert!(r.store.take_toast().is_none());
    assert!(!r.store.has_jobs());
}

#[test]
fn a_finished_frame_with_no_added_frame_is_a_refresh_and_is_not_announced() {
    let mut r = rig();
    for _ in 0..3 {
        r.feed(1, vec![entry("5101", LibraryKind::Episode, LibraryState::Created, "Show B S01 E01")], vec![]);
    }
    r.wait(120);
    assert_eq!(r.lookup(), None);
    r.add("5101", LibraryKind::Episode, "Show B S01 E01");
    r.wait(30);
    assert_eq!(r.lookup(), Some(vec!["5101".into()]), "an added frame that comes first makes the next finished frame count");
}

#[test]
fn a_toast_names_the_season_and_show_the_added_frames_gave() {
    let mut r = rig();
    for (id, parent, root) in [("1", "s1", "a"), ("2", "s1", "a"), ("3", "s9", "b")] {
        let added = LibraryEntry { parent_id: Some(parent.into()), root_id: Some(root.into()), ..entry(id, LibraryKind::Episode, LibraryState::Added, "") };
        r.feed(1, vec![added, entry(id, LibraryKind::Episode, LibraryState::Created, &format!("Show {root} {id}"))], vec![]);
    }
    r.wait(30);
    r.lookup().expect("a lookup");
    r.pump(0);
    let groups = r.store.take_toast().expect("a toast").groups;
    let group = |p: &str, root: &str, count| ToastGroup { parent_id: Some(p.into()), root_id: Some(root.into()), count };
    assert_eq!(groups, [group("s1", "a", 2), group("s9", "b", 1)]);
}

#[test]
fn a_feed_that_never_goes_quiet_is_announced_two_minutes_after_its_first_item() {
    let mut r = rig();
    r.add("0", LibraryKind::Episode, "Show A S01 E00");
    for i in 1..12 {
        r.wait(10);
        r.add(&i.to_string(), LibraryKind::Episode, &format!("Show A S01 E{i:02}"));
    }
    assert_eq!(r.lookup(), None, "110 s in, with an item 0 s ago");
    r.wait(10);
    let ids = r.lookup().expect("the ceiling releases it");
    assert_eq!(ids.len(), 8, "the first 8 of the 12 are looked up");
    r.pump(0);
    assert_eq!(r.store.take_toast().map(|t| t.total), Some(12));
}

#[test]
fn with_the_toast_off_nothing_is_kept_or_announced() {
    let mut r = rig();
    r.grouping = None;
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    assert_eq!(r.lookup(), None);
    r.grouping = Some(ToastGrouping::Default);
    r.wait(30);
    assert_eq!(r.lookup(), None, "an item that arrived while off is not held for later");
}

#[test]
fn default_grouping_announces_one_toast_per_show_during_one_playback() {
    let mut r = rig();
    r.playing = true;
    r.add_episode("1", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["1".into()]));
    r.add_episode("2", "a");
    r.add_episode("3", "b");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["3".into()]), "show a was announced in this playback");
    r.add_episode("4", "a");
    r.wait(30);
    assert_eq!(r.lookup(), None, "a batch of announced shows only is dropped");
    r.playing = false;
    r.pump(0);
    r.playing = true;
    r.add_episode("5", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["5".into()]), "a new playback forgets the shows");
}

#[test]
fn default_grouping_while_browsing_announces_every_batch() {
    let mut r = rig();
    r.add_episode("1", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["1".into()]));
    r.add_episode("2", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["2".into()]));
}

#[test]
fn every_30_minutes_holds_everything_since_the_last_toast() {
    let mut r = rig();
    r.grouping = Some(ToastGrouping::Every30Min);
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["1".into()]));
    r.add("2", LibraryKind::Movie, "Movie B");
    r.wait(600);
    r.add("3", LibraryKind::Movie, "Movie C");
    r.wait(1_100);
    assert_eq!(r.lookup(), None, "28 min 20 s after the last toast");
    r.wait(100);
    assert_eq!(r.toast(), Some(vec!["2".into(), "3".into()]), "30 min after it");
}

#[test]
fn all_announces_every_batch_of_a_show_during_playback() {
    let mut r = rig();
    r.grouping = Some(ToastGrouping::All);
    r.playing = true;
    r.add_episode("1", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["1".into()]));
    r.add_episode("2", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["2".into()]));
}

#[test]
fn turning_the_toast_off_drops_a_lookup_still_out() {
    let mut r = rig();
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    let mut jobs = r.store.take_jobs();
    let StoreJob::LibraryToast(job, port) = jobs.pop().expect("a lookup") else { panic!("not a toast lookup") };
    r.grouping = None;
    r.pump(0);
    let rows = job.req.ids().iter().map(|id| PmsMovie { rk: id.clone(), ..Default::default() }).collect();
    port.done(job.addr, LibraryToastAnswer(rows));
    assert!(!r.pump(0), "the answer lands into nothing");
    assert!(r.store.take_toast().is_none());
}

#[test]
fn a_lookup_that_shows_nothing_spends_no_spacing_and_announces_no_show() {
    let mut r = rig();
    r.grouping = Some(ToastGrouping::Every30Min);
    r.playing = true;
    r.add("1", LibraryKind::Movie, "Movie A");
    r.wait(30);
    let mut jobs = r.store.take_jobs();
    let StoreJob::LibraryToast(job, port) = jobs.pop().expect("a lookup") else { panic!("not a toast lookup") };
    port.refused(job.addr);
    r.pump(0);
    r.add("2", LibraryKind::Movie, "Movie B");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["2".into()]), "the refused lookup started no 30-minute wait");
    r.grouping = Some(ToastGrouping::Default);
    r.wait(30);
    r.add_episode("3", "a");
    r.wait(30);
    let mut jobs = r.store.take_jobs();
    let StoreJob::LibraryToast(job, port) = jobs.pop().expect("a lookup") else { panic!("not a toast lookup") };
    port.done(job.addr, LibraryToastAnswer(Vec::new()));
    r.pump(0);
    r.wait(30);
    r.add_episode("4", "a");
    r.wait(30);
    assert_eq!(r.toast(), Some(vec!["4".into()]), "show a was never announced, so its next episode is");
}
