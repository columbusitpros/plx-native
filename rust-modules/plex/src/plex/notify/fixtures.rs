//! The `timeline` and `activity` frames [`super::classify`] is tested against, in one place.
//!
//! **CAPTURED SHAPE, SCRUBBED.** These are built from passive captures of a real server's feed
//! (`docs/pms-api.md` §9): `event: timeline`, `data: {"TimelineEntry":{...}}`, ONE object per frame, no
//! `NotificationContainer`; `sectionID` and `itemID` strings, `type` and `state` integers. Titles, ids
//! and section ids are synthetic ("Movie A"), `updatedAt` is rebased to 1760000000, and the order of
//! the frames inside each sequence is the order they arrived in. Each constant is the `data:` text of
//! the frames of one item's sequence, in arrival order.
//!
//! What the captures show: a movie or show runs state 5 (`metadataState` "processing"), 4 ("loading"),
//! then 5 with NO `metadataState` (the finished frame); a season runs 2 ("matching"), 5, 3 ("queued"),
//! 3 ("processing"), 4 ("loading"), 5 and its episodes interleave; a music track (type 10) is two
//! state-5 frames, the first with `mediaState` "analyzing". No movie delete was observed:
//! [`MOVIE_DELETED`] is the community-documented state 9 and is NOT a recording; [`EPISODE_DELETED`],
//! [`SEASON_DELETED`] and [`SHOW_DELETED`] are.
//!
//! The episode and `activity` frames are from a second capture (2026-12-04, a scan of a new show),
//! scrubbed the same way; the activity uuids are as captured.

/// A movie add, as captured: processing, loading, then the finished frame.
pub const MOVIE_ADD: [&str; 3] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"1","itemID":"1001","type":1,"title":"Movie A","state":5,"metadataState":"processing","updatedAt":1760000001}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"1","itemID":"1001","type":1,"title":"Movie A","state":4,"metadataState":"loading","updatedAt":1760000002}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"1","itemID":"1001","type":1,"title":"Movie A","state":5,"updatedAt":1760000002}}"#,
];

/// A show add: the same three frames as a movie with type 2.
pub const SHOW_ADD: [&str; 3] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"2","itemID":"2001","type":2,"title":"Show A","state":5,"metadataState":"processing","updatedAt":1760000101}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"2","itemID":"2001","type":2,"title":"Show A","state":4,"metadataState":"loading","updatedAt":1760000102}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"2","itemID":"2001","type":2,"title":"Show A","state":5,"updatedAt":1760000102}}"#,
];

/// A season with two episodes, in arrival order: season matching, season 5, season queued and
/// processing and loading, the episodes (each 5, 4, 4, 5), the season's finished frame last. Nothing
/// here is a movie or a show.
pub const SEASON_AND_EPISODES: [&str; 20] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":2,"metadataState":"matching","updatedAt":1760000201}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":5,"updatedAt":1760000201}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":3,"metadataState":"queued","updatedAt":1760000201}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":3,"metadataState":"processing","updatedAt":1760000201}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":4,"metadataState":"loading","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3002","type":4,"title":"Episode A","state":5,"metadataState":"processing","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3002","type":4,"title":"Episode A","state":4,"metadataState":"loading","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3002","type":4,"title":"Episode A","state":4,"metadataState":"loading","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3002","type":4,"title":"Episode A","state":5,"updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3003","type":4,"title":"Episode B","state":5,"metadataState":"processing","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3003","type":4,"title":"Episode B","state":4,"metadataState":"loading","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3003","type":4,"title":"Episode B","state":4,"metadataState":"loading","updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3003","type":4,"title":"Episode B","state":5,"updatedAt":1760000202}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3004","type":4,"title":"Episode C","state":5,"metadataState":"processing","updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3004","type":4,"title":"Episode C","state":4,"metadataState":"loading","updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3004","type":4,"title":"Episode C","state":4,"metadataState":"loading","updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3004","type":4,"title":"Episode C","state":5,"updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3001","type":3,"title":"Season 1","state":5,"updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3005","type":4,"title":"Episode D","state":4,"metadataState":"loading","updatedAt":1760000203}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"3","itemID":"3005","type":4,"title":"Episode D","state":5,"updatedAt":1760000203}}"#,
];

/// A music track (type 10), as captured: an `analyzing` frame, then the bare state-5 frame. The
/// identifier is the library plugin's; the TYPE is what makes it not ours.
pub const MUSIC_TRACK: [&str; 2] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"4","itemID":"4001","type":10,"title":"Track A","state":5,"mediaState":"analyzing","updatedAt":1760000301}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"4","itemID":"4001","type":10,"title":"Track A","state":5,"updatedAt":1760000301}}"#,
];

/// A delete as the community docs show it (state 9). NOT a recording: no delete has been observed.
pub const MOVIE_DELETED: &str = r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"1","itemID":"1002","type":1,"title":"Movie B","state":9,"updatedAt":1760000401}}"#;

/// The envelope the community docs show (`NotificationContainer` around a `TimelineEntry` ARRAY, ids
/// and numbers as strings), which the parser still reads although the captured shape differs.
pub const COMMUNITY_ENVELOPE: &str = r#"{"NotificationContainer":{"type":"timeline","size":2,"TimelineEntry":[
    {"identifier":"com.plexapp.plugins.library","sectionID":"1","itemID":"1003","type":"1","state":"5"},
    {"identifier":"com.plexapp.plugins.library","sectionID":"2","itemID":"2003","type":2,"state":5}]}}"#;

/// Another plugin's finished movie: not the library's.
pub const OTHER_PLUGIN: &str = r#"{"TimelineEntry":{"identifier":"tv.plex.provider.other","sectionID":"1","itemID":"1004","type":1,"title":"Movie C","state":5,"updatedAt":1760000501}}"#;

/// Entries missing a field or carrying one of the wrong shape: each is dropped, none panics.
pub const MALFORMED: [&str; 9] = [
    r#"{"TimelineEntry":{"type":1,"state":5}}"#,
    r#"{"TimelineEntry":{"itemID":"30","state":5}}"#,
    r#"{"TimelineEntry":{"itemID":"31","type":1}}"#,
    r#"{"TimelineEntry":{"itemID":"","type":1,"state":5}}"#,
    r#"{"TimelineEntry":{"itemID":{"a":1},"type":1,"state":5}}"#,
    r#"{"TimelineEntry":{"itemID":"32","type":"movie","state":5}}"#,
    r#"{"TimelineEntry":{"itemID":"33","type":1,"state":null}}"#,
    r#"{"TimelineEntry":"not an object"}"#,
    r#"{"TimelineEntry":[]}"#,
];

/// One episode's add, as captured when a scan found a new show: state 0 (with its `parentItemID` and
/// `rootItemID`), states 1 and 4 carrying `metadataState` and `mediaState`, and three bare state-5
/// frames, each a finished frame.
pub const EPISODE_ADD: [&str; 18] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","parentItemID":"5002","rootItemID":"5001","type":4,"title":"","state":0,"metadataState":"created","updatedAt":1760000600}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":1,"metadataState":"created","updatedAt":1760000600}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":1,"metadataState":"created","mediaState":"analyzing","updatedAt":1760000600}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":1,"metadataState":"created","updatedAt":1760000600}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":1,"metadataState":"processing","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":1,"metadataState":"processing","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":5,"updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","mediaState":"analyzing","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","mediaState":"thumbnailing","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":5,"updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":5,"metadataState":"processing","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":4,"metadataState":"loading","updatedAt":1760000601}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","type":4,"title":"Show A S01 E01","state":5,"updatedAt":1760000601}}"#,
];

/// An existing episode refreshed by a re-scan, as captured (a season of 52 was): the same finished
/// frame an add ends with, but NO state-0 frame before it.
pub const EPISODE_REFRESH: [&str; 4] = [
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5101","type":4,"title":"Show B S01 E01","state":5,"metadataState":"processing","updatedAt":1760000700}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5101","type":4,"title":"Show B S01 E01","state":4,"metadataState":"loading","updatedAt":1760000700}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5101","type":4,"title":"Show B S01 E01","state":4,"metadataState":"loading","updatedAt":1760000700}}"#,
    r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5101","type":4,"title":"Show B S01 E01","state":5,"updatedAt":1760000700}}"#,
];

/// An episode's delete, as captured: state 9 with `metadataState` "deleted" and its parent and root ids.
pub const EPISODE_DELETED: &str = r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5003","parentItemID":"5002","rootItemID":"5001","type":4,"title":"Show A S01 E01","state":9,"metadataState":"deleted","updatedAt":1760000607}}"#;

/// A season's delete, as captured: it names its show as `parentItemID` and has no `rootItemID`.
pub const SEASON_DELETED: &str = r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5002","parentItemID":"5001","type":3,"title":"Season 1","state":9,"metadataState":"deleted","updatedAt":1760000607}}"#;

/// A show's delete, as captured: no parent and no root.
pub const SHOW_DELETED: &str = r#"{"TimelineEntry":{"identifier":"com.plexapp.plugins.library","sectionID":"5","itemID":"5001","type":2,"title":"Show A (2026)","state":9,"metadataState":"deleted","updatedAt":1760000607}}"#;

/// One `media.generate.intros` activity, as captured: its `subtitle` is empty at the start and the end and
/// names the season (never an item key) on an update.
pub const INTROS: [&str; 3] = [
    r#"{"ActivityNotification":{"event":"started","uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","Activity":{"uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","type":"media.generate.intros","cancellable":false,"userID":1,"title":"Detecting intros","subtitle":"","progress":-1}}}"#,
    r#"{"ActivityNotification":{"event":"updated","uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","Activity":{"uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","type":"media.generate.intros","cancellable":false,"userID":1,"title":"Detecting intros","subtitle":"Show A S01","progress":0}}}"#,
    r#"{"ActivityNotification":{"event":"ended","uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","Activity":{"uuid":"e3ce166c-bb9d-4876-b309-05d9e4dc699d","type":"media.generate.intros","cancellable":false,"userID":1,"title":"Detecting intros","subtitle":"","progress":100}}}"#,
];

/// One `media.generate.credits` activity, as captured: its `subtitle` names the episode by title.
pub const CREDITS: [&str; 3] = [
    r#"{"ActivityNotification":{"event":"started","uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","Activity":{"uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","type":"media.generate.credits","cancellable":false,"userID":1,"title":"Detecting Credits","subtitle":"Show A S01 E01","progress":-1}}}"#,
    r#"{"ActivityNotification":{"event":"updated","uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","Activity":{"uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","type":"media.generate.credits","cancellable":false,"userID":1,"title":"Detecting Credits","subtitle":"Show A S01 E01","progress":75}}}"#,
    r#"{"ActivityNotification":{"event":"ended","uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","Activity":{"uuid":"6c503157-66d3-4d2e-bfdb-9bc79e75a4c2","type":"media.generate.credits","cancellable":false,"userID":1,"title":"Detecting Credits","subtitle":"Show A S01 E01","progress":100}}}"#,
];

/// One frame each of the other activity types the server sent during the scan: classified as nothing.
pub const OTHER_ACTIVITY: [&str; 6] = [
    r#"{"ActivityNotification":{"event":"ended","uuid":"0363e0c6-0010-4b35-8cbf-76f96a3444d8","Activity":{"uuid":"0363e0c6-0010-4b35-8cbf-76f96a3444d8","type":"library.update.section","cancellable":false,"userID":1,"title":"Scanning TV Shows","subtitle":"Show A (2026) - Season 01","progress":100,"Context":{"librarySectionID":"5"}}}}"#,
    r#"{"ActivityNotification":{"event":"started","uuid":"695483ca-4f5d-452b-9f1d-c21e58b48bd2","Activity":{"uuid":"695483ca-4f5d-452b-9f1d-c21e58b48bd2","type":"library.update.item.metadata","cancellable":false,"userID":1,"title":"Updating Metadata","subtitle":"Show A S01","progress":-1}}}"#,
    r#"{"ActivityNotification":{"event":"started","uuid":"061f3d15-7904-4da5-ad37-11703e10d07e","Activity":{"uuid":"061f3d15-7904-4da5-ad37-11703e10d07e","type":"media.generate.chapter.thumbs","cancellable":false,"userID":1,"title":"Generating video chapter thumbnails","subtitle":"Show A S01 E01","progress":-1}}}"#,
    r#"{"ActivityNotification":{"event":"updated","uuid":"61934427-e20d-499e-b62d-b4aa2a86a1bd","Activity":{"uuid":"61934427-e20d-499e-b62d-b4aa2a86a1bd","type":"media.generate.loudness","cancellable":false,"userID":1,"title":"Generating loudness data","subtitle":"Show A S01 E01","progress":0}}}"#,
    r#"{"ActivityNotification":{"event":"started","uuid":"693517a5-c576-4923-ba28-b03edbb1fe50","Activity":{"uuid":"693517a5-c576-4923-ba28-b03edbb1fe50","type":"media.generate.voice.activity","cancellable":false,"userID":1,"title":"Detecting Voice Activity","subtitle":"Show A S01 E01","progress":-1}}}"#,
    r#"{"ActivityNotification":{"event":"started","uuid":"622bb4cb-d2d7-4bc0-aebe-e318fe73a9d6","Activity":{"uuid":"622bb4cb-d2d7-4bc0-aebe-e318fe73a9d6","type":"provider.subscriptions.process","cancellable":true,"userID":1,"title":"Processing subscriptions","subtitle":"","progress":0}}}"#,
];
