//! **What the "new in your library" toast announces, and when** (layer-2 view state): the policy
//! between the PMS feed's finished library entries (`notify::NotifyFeed`) and a toast a widget can
//! draw. It draws nothing and opens no connection; the protocol is `plx_plex::plex::notify`, the
//! frame shapes are `docs/pms-api.md` §9.
//!
//! **Owner only.** An entry is kept only while the active profile is the account's admin
//! ([`ToastInput::admin`]) and the entry's server is one this account OWNS. Anything else is
//! dropped on arrival, and a server that stops qualifying forgets what it held.
//!
//! **An item is new when the server said so, and ready when its entry finished.** A NEW item opens
//! with a state-0 "created" frame (`LibraryState::Added`, with its `parentItemID` and `rootItemID`);
//! a refresh of one the library held sends none, and its finished frame is the same as an add's. So
//! a finished frame (state 5 with no `metadataState` and no `mediaState`) counts only for an
//! `itemID` whose added frame this run saw, and that frame repeats (three times for one episode), so
//! an `itemID` is counted once. Movies and episodes are announced; a show's own frame is not, its episodes are. With a
//! Plex Pass ([`ToastInput::pass`]) the item also waits for the server to finish detecting its
//! credits (an `ended` credits activity whose `subtitle` is the item's title, the only join the
//! feed offers) and, for an episode, for the intros batch on that server to end, at most
//! [`DETECTION_WAIT_US`] from the item's arrival. Intros updates arrive by the thousand and carry
//! nothing a toast needs, so only an intros `started` and `ended` are read. Without a Pass the
//! finished frame is enough.
//!
//! **Grouping and cool-down.** A server's ready items form one toast once its feed has brought no
//! new item for [`COOL_DOWN_US`], so items added close together are one toast and a toast never
//! follows another sooner than [`COOL_DOWN_US`] (across servers too). A feed that never goes quiet
//! that long is announced anyway [`MAX_BATCH_US`] after its first waiting item.
//!
//! **A moved file is not new.** The server re-matches an existing file by deleting its item and
//! creating another under a new `itemID` a few seconds later (`docs/pms-api.md` §9). A created
//! entry whose title a delete named within [`MOVE_WINDOW_US`] is dropped. The title is all the two
//! share; a different file that deletes and re-adds the same title within that window is missed.
//!
//! The ids this run has announced or dropped are kept ([`MAX_SEEN`]), and the ids it saw added
//! ([`MAX_TRACKED`]); an item added before the app started, or whose added frame was evicted, is
//! not announced. A movie's added frame has not been captured, only a show's and an episode's;
//! a movie is treated alike.
//!
//! **The viewer's settings** ([`ToastInput::grouping`], Settings > System > New in your library):
//! with the toast off nothing is kept. `Default` grouping announces each batch while browsing and,
//! during one playback ([`ToastInput::playing`]), one toast per show: an episode of a show already
//! announced in that playback is dropped, and a playback's end forgets the shows. `Every30Min`
//! spaces toasts [`SPACED_US`] apart, so a batch holds everything since the last; `All` announces
//! every batch after the cool-down. The spacing and the shows a playback has announced count only
//! a toast that landed: a lookup the runner refused or the server answered empty commits neither.
//! Turning the toast off drops a lookup still out, so nothing shows after the switch.
//!
//! **The step emits, it never starts.** The toast's text and poster come from the server: a
//! released batch becomes one [`StoreJob::LibraryToast`] reading the first [`LOOKUP`] items
//! (`/library/metadata/{id}`), the answer lands in this store's mailbox and [`Toast`] is what
//! [`LibraryToastStore::take_toast`] hands the widget. One job is out at a time. Time is the `dt`
//! each pump is handed, never a clock (`data/src/AGENTS.md`, rule 8), and the roster, the profile
//! and the subscription arrive as [`ToastInput`], never read from a registry.

use super::notify::NotifyFeed;
use super::{Fetch, StoreId, StoreJob};
use crate::pms::{parse_item, PmsMovie};
use plx_machine::job::{Job, Port};
use plx_machine::machine::{Addr, MachineId, RequestId};
use plx_plex::plex::notify::{ActivityEntry, ActivityKind, ActivityPhase, LibraryEntry, LibraryKind, LibraryState};
use plx_plex::plex::session::ToastGrouping;
use plx_plex::plex::{Client, ClientKey, ClientKeys, ServerId};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

/// How long a server's feed must bring no new item before its batch is announced, and the least
/// spacing between two toasts: 30 s.
pub const COOL_DOWN_US: u64 = 30_000_000;

/// The least spacing between two toasts under `Every30Min` grouping: 30 min.
pub const SPACED_US: u64 = 1_800_000_000;

/// The longest a server's batch waits for its feed to go quiet, counted from its first item: 2 min.
pub const MAX_BATCH_US: u64 = 120_000_000;

/// The longest an item waits for the server to finish detecting its intros and credits: 5 min.
pub const DETECTION_WAIT_US: u64 = 300_000_000;

/// How long after a delete a created entry of the same title reads as the same file moved: 60 s.
pub const MOVE_WINDOW_US: u64 = 60_000_000;

/// Items one server holds waiting for a toast. Past it an item is counted ([`Toast::total`]) and
/// not kept: a bulk import names its size without its memory.
pub const MAX_PENDING: usize = 256;

/// Items one toast looks up: the ones it can name.
pub const LOOKUP: usize = 8;

/// Ids remembered as announced or dropped, per server; the oldest goes first.
pub const MAX_SEEN: usize = 1024;

/// Deleted titles, finished credits titles and open intros jobs remembered per server.
pub const MAX_TRACKED: usize = 256;

/// Everything a step may read from outside the store, captured by the caller.
pub struct ToastInput<'a> {
    pub keys: &'a ClientKeys,
    /// The active profile is the account's admin (`session::active_profile_is_admin`).
    pub admin: bool,
    /// The servers whose `serverinfo::subscription_of` is `Yes`. An unknown subscription is not here.
    pub pass: &'a [ServerId],
    /// Microseconds since the last pump.
    pub dt_us: u32,
    /// The viewer's grouping, `None` with the toast off.
    pub grouping: Option<ToastGrouping>,
    /// A video is playing (the player is the route).
    pub playing: bool,
}

/// One announcement: what a widget draws.
#[derive(Clone)]
pub struct Toast {
    pub sid: ServerId,
    /// How many items the batch held, the ones in `items` included.
    pub total: usize,
    /// The first [`LOOKUP`] items the server could read, in arrival order. An episode's `thumb` is
    /// its show's poster (`parse_item`).
    pub items: Vec<PmsMovie>,
    /// The batch's items counted by the season and show their added frames named, in first-seen
    /// order: what a per-show grouping reads. An item past [`MAX_PENDING`] is in `total` only.
    pub groups: Vec<ToastGroup>,
}

/// How many items of a batch share one `(parentItemID, rootItemID)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastGroup {
    pub parent_id: Option<String>,
    pub root_id: Option<String>,
    pub count: usize,
}

/// A finished item waiting for its toast.
struct Waiting {
    id: String,
    kind: LibraryKind,
    title: String,
    /// The season and show the item's added frame named.
    parent_id: Option<String>,
    root_id: Option<String>,
    arrived_us: u64,
}

/// What one owned server's feed has said, not yet announced.
struct Server {
    sid: ServerId,
    batch: Vec<Waiting>,
    /// Items past [`MAX_PENDING`], counted and not kept.
    overflow: usize,
    first_arrival_us: u64,
    last_arrival_us: u64,
    /// Items whose added frame was seen, with the parent and root it named.
    added: Vec<(String, Option<String>, Option<String>)>,
    seen: Vec<String>,
    /// `(title, when)` of deleted items.
    gone: Vec<(String, u64)>,
    /// `(uuid, when)` of intros jobs started and not ended.
    intros: Vec<(String, u64)>,
    /// Titles whose credits detection ended.
    credits: Vec<String>,
}

impl Server {
    fn new(sid: ServerId) -> Self {
        Self { sid, batch: Vec::new(), overflow: 0, first_arrival_us: 0, last_arrival_us: 0, added: Vec::new(), seen: Vec::new(), gone: Vec::new(),
            intros: Vec::new(), credits: Vec::new() }
    }

    fn library(&mut self, e: LibraryEntry, now: u64) {
        if e.kind == LibraryKind::Show {
            return;
        }
        match e.state {
            LibraryState::Deleted => {
                self.batch.retain(|w| w.id != e.item_id);
                if !e.title.is_empty() {
                    push_bounded(&mut self.gone, (e.title, now));
                }
            }
            LibraryState::Added => {
                if !self.added.iter().any(|(id, ..)| *id == e.item_id) {
                    push_bounded(&mut self.added, (e.item_id, e.parent_id, e.root_id));
                }
            }
            LibraryState::Created => {
                if self.seen.contains(&e.item_id) {
                    return;
                }
                let Some((_, parent_id, root_id)) = self.added.iter().find(|(id, ..)| *id == e.item_id).cloned() else {
                    return;
                };
                push_bounded_to(&mut self.seen, e.item_id.clone(), MAX_SEEN);
                if let Some(at) = self.gone.iter().position(|(t, when)| *t == e.title && now - when < MOVE_WINDOW_US) {
                    self.gone.remove(at);
                    return;
                }
                if self.batch.is_empty() {
                    self.first_arrival_us = now;
                }
                self.last_arrival_us = now;
                if self.batch.len() < MAX_PENDING {
                    self.batch.push(Waiting { id: e.item_id, kind: e.kind, title: e.title, parent_id, root_id, arrived_us: now });
                } else {
                    self.overflow += 1;
                }
            }
        }
    }

    fn activity(&mut self, a: ActivityEntry, now: u64) {
        match (a.kind, a.phase) {
            (ActivityKind::Intros, ActivityPhase::Started) => push_bounded(&mut self.intros, (a.uuid, now)),
            (ActivityKind::Intros, ActivityPhase::Ended) => self.intros.retain(|(u, _)| *u != a.uuid),
            (ActivityKind::Credits, ActivityPhase::Ended) if !a.subtitle.is_empty() => {
                push_bounded(&mut self.credits, a.subtitle);
            }
            _ => {}
        }
    }

    /// Has detection finished for `w`, or has it waited as long as it may?
    fn detected(&self, w: &Waiting, now: u64) -> bool {
        if now - w.arrived_us >= DETECTION_WAIT_US {
            return true;
        }
        let intros_running = w.kind == LibraryKind::Episode
            && self.intros.iter().any(|(_, since)| now - since < DETECTION_WAIT_US);
        self.credits.contains(&w.title) && !intros_running
    }

    /// Is the batch to be announced at `now`: something is in it, the feed has been quiet or the
    /// first item has waited [`MAX_BATCH_US`] and, with a Pass, detection is over for every item?
    fn due(&self, now: u64, pass: bool) -> bool {
        !self.batch.is_empty()
            && (now - self.last_arrival_us >= COOL_DOWN_US || now - self.first_arrival_us >= MAX_BATCH_US)
            && (!pass || self.batch.iter().all(|w| self.detected(w, now)))
    }
}

fn push_bounded<T>(list: &mut Vec<T>, v: T) {
    push_bounded_to(list, v, MAX_TRACKED);
}

fn push_bounded_to<T>(list: &mut Vec<T>, v: T, max: usize) {
    if list.len() == max {
        list.remove(0);
    }
    list.push(v);
}

/// The batch a job reads, kept to name the toast its answer builds.
struct Flight {
    gen: u32,
    sid: ServerId,
    total: usize,
    groups: Vec<ToastGroup>,
    /// The shows this toast announces during a playback (`Default` grouping), committed when it lands.
    shows: Vec<String>,
}

pub struct LibraryToastStore {
    now_us: u64,
    last_toast_us: Option<u64>,
    servers: Vec<Server>,
    /// Feed batches handed over since the last pump, read there under that pump's gate.
    inbox: Vec<NotifyFeed>,
    flight: Option<Flight>,
    ready: Option<Toast>,
    /// The shows (`rootItemID`) announced during the current playback, under `Default` grouping.
    played_shows: Vec<String>,
    next_gen: u32,
    adapter: Arc<LibraryToastAdapter>,
    jobs: Vec<StoreJob>,
}

impl Default for LibraryToastStore {
    fn default() -> Self {
        Self { now_us: 0, last_toast_us: None, servers: Vec::new(), inbox: Vec::new(), flight: None,
            ready: None, played_shows: Vec::new(), next_gen: 0, adapter: Arc::default(), jobs: Vec::new() }
    }
}

impl LibraryToastStore {
    /// Hand over what the feed brought this frame (`NotifyOut::feed`). It is read by the next [`pump`](Self::pump).
    pub fn feed(&mut self, feed: Vec<NotifyFeed>) {
        self.inbox.extend(feed);
    }

    /// The toast that is ready to draw, once.
    pub fn take_toast(&mut self) -> Option<Toast> {
        self.ready.take()
    }

    /// Take the jobs the pump emitted since the last take. The caller OWES each one to a runner.
    #[must_use]
    pub fn take_jobs(&mut self) -> Vec<StoreJob> {
        std::mem::take(&mut self.jobs)
    }

    pub fn has_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// One frame: advance the clock, take the landing, read what the feed brought and emit the
    /// toast's lookup when one is due. `true` when a [`Toast`] became ready.
    pub fn pump(&mut self, gate: &plx_machine::landgate::Gate, input: &ToastInput<'_>) -> bool {
        self.now_us += u64::from(input.dt_us);
        let now = self.now_us;
        let landed = self.land(gate);
        if !input.playing {
            self.played_shows.clear();
        }
        if input.grouping.is_none() {
            self.flight = None;
            self.ready = None;
        }
        self.servers.retain(|s| qualifies(input, s.sid));
        for feed in std::mem::take(&mut self.inbox) {
            if !qualifies(input, feed.sid) {
                continue;
            }
            let at = match self.servers.iter().position(|s| s.sid == feed.sid) {
                Some(at) => at,
                None => {
                    self.servers.push(Server::new(feed.sid));
                    self.servers.len() - 1
                }
            };
            let server = &mut self.servers[at];
            server.gone.retain(|(_, when)| now - when < MOVE_WINDOW_US);
            for e in feed.library {
                server.library(e, now);
            }
            for a in feed.activity {
                server.activity(a, now);
            }
        }
        self.release(input);
        landed
    }

    /// Take the lookup's answer into [`Toast`], and forget a lookup the runner refused.
    fn land(&mut self, gate: &plx_machine::landgate::Gate) -> bool {
        let adapter = &self.adapter;
        let mail = super::take_landing_owed(gate, StoreId::Notify, || adapter.fetch.busy(),
            || adapter.fetch.take_current(|m| m.gen));
        let Some(gen) = self.flight.as_ref().map(|f| f.gen) else { return false };
        if adapter.fetch.take_refused(gen) {
            self.flight = None;
            return false;
        }
        let Some(mail) = mail.filter(|m| m.gen == gen) else { return false };
        let Flight { sid, total, groups, shows, .. } = self.flight.take().expect("a flight was just read");
        if mail.items.is_empty() {
            return false;
        }
        self.last_toast_us = Some(self.now_us);
        for r in shows {
            if !self.played_shows.contains(&r) {
                push_bounded(&mut self.played_shows, r);
            }
        }
        self.ready = Some(Toast { sid, total, items: mail.items, groups });
        true
    }

    /// Emit the lookup of the oldest server batch that is due, if no toast is out, waiting or
    /// still cooling down.
    fn release(&mut self, input: &ToastInput<'_>) {
        let now = self.now_us;
        let spacing = if input.grouping == Some(ToastGrouping::Every30Min) { SPACED_US } else { COOL_DOWN_US };
        if self.flight.is_some() || self.ready.is_some()
            || self.last_toast_us.is_some_and(|at| now - at < spacing) {
            return;
        }
        let Some(server) = self.servers.iter_mut()
            .filter(|s| s.due(now, input.pass.contains(&s.sid)) && input.keys.key(s.sid).is_some())
            .min_by_key(|s| s.last_arrival_us) else { return };
        let mut shows: Vec<String> = Vec::new();
        if input.playing && input.grouping == Some(ToastGrouping::Default) {
            let played = &self.played_shows;
            let before = server.batch.len();
            server.batch.retain(|w| w.root_id.as_ref().is_none_or(|r| !played.contains(r)));
            if server.batch.len() < before {
                // Items past the cap have no show to filter by: with some of the batch dropped they are not counted.
                server.overflow = 0;
            }
            if server.batch.is_empty() {
                return;
            }
            for w in &server.batch {
                if let Some(r) = &w.root_id {
                    if !shows.contains(r) {
                        shows.push(r.clone());
                    }
                }
            }
        }
        let (sid, key) = (server.sid, input.keys.key(server.sid).expect("filtered above"));
        let total = server.batch.len() + std::mem::take(&mut server.overflow);
        let ids: Vec<String> = server.batch.iter().take(LOOKUP).map(|w| w.id.clone()).collect();
        let mut groups: Vec<ToastGroup> = Vec::new();
        for w in &server.batch {
            match groups.iter_mut().find(|g| g.parent_id == w.parent_id && g.root_id == w.root_id) {
                Some(g) => g.count += 1,
                None => groups.push(ToastGroup { parent_id: w.parent_id.clone(), root_id: w.root_id.clone(), count: 1 }),
            }
        }
        server.batch.clear();
        self.next_gen = self.next_gen.checked_add(1).expect("toast generations exhausted");
        let gen = self.next_gen;
        self.adapter.fetch.claim(gen);
        self.flight = Some(Flight { gen, sid, total, groups, shows });
        self.jobs.push(StoreJob::LibraryToast(
            Job { addr: toast_addr(gen), req: LibraryToastReq { sid, key, ids } },
            LibraryToastPort(Arc::clone(&self.adapter)),
        ));
    }

    /// A profile reset: everything held is forgotten and a lookup still out lands into the retired mailbox.
    pub fn reset(&mut self) {
        *self = Self { now_us: self.now_us, next_gen: self.next_gen, ..Self::default() };
    }
}

/// Does `sid`'s feed belong to a toast: the toast is on, the profile is the admin and the account owns the server?
fn qualifies(input: &ToastInput<'_>, sid: ServerId) -> bool {
    input.grouping.is_some() && input.admin && input.keys.key(sid).is_some()
        && input.keys.facts(sid).and_then(|f| f.described).is_some_and(|f| f.owned)
}

fn toast_addr(gen: u32) -> Addr {
    Addr { to: MachineId::Store(StoreId::Notify.ord()), req: RequestId(gen) }
}

/// The one request a [`StoreJob::LibraryToast`] carries. `key` is the client the step decided on; a
/// runner starts the request only if the registry still holds that client at the launch.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryToastReq {
    sid: ServerId,
    key: ClientKey,
    ids: Vec<String>,
}

impl LibraryToastReq {
    /// The server to ask and the client the step decided to ask it through.
    pub fn server(&self) -> (ServerId, ClientKey) {
        (self.sid, self.key)
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }
}

struct Mail {
    gen: u32,
    items: Vec<PmsMovie>,
}

#[derive(Default)]
pub struct LibraryToastAdapter {
    fetch: Fetch<Mail>,
}

/// A request's answer, opaque to the runner: the rows the server named, in request order, those it
/// could not read left out.
pub struct LibraryToastAnswer(Vec<PmsMovie>);

/// Where a request's ONE answer goes: the store's mailbox, captured with the job when it was
/// emitted. A store that has since been `reset` holds a new adapter and this port still reaches
/// the retired one nobody pumps. Two ports are equal when they reach the same adapter.
#[derive(Clone)]
pub struct LibraryToastPort(Arc<LibraryToastAdapter>);

impl PartialEq for LibraryToastPort {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for LibraryToastPort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LibraryToastPort({:p})", Arc::as_ptr(&self.0))
    }
}

impl Port<LibraryToastAnswer> for LibraryToastPort {
    fn done(&self, addr: Addr, out: LibraryToastAnswer) {
        self.0.fetch.post(Mail { gen: addr.req.0, items: out.0 }, |old| old.gen < addr.req.0);
    }

    /// The request was never started: hand the claim back and let the pump see it
    /// ([`Fetch::refuse_for`]), which drops the toast.
    fn refused(&self, addr: Addr) {
        self.0.fetch.refuse_for(addr.req.0);
    }
}

/// The request's IO body and its completion: read each item through `client` (a background read,
/// `skipRefresh=1`) and post the rows, or none when the read unwinds, to `port`.
pub fn finish_library_toast_job(port: &LibraryToastPort, addr: Addr, client: &'static Client, req: LibraryToastReq) {
    let LibraryToastReq { sid, ids, .. } = req;
    let items = catch_unwind(AssertUnwindSafe(|| {
        ids.iter().filter_map(|id| client.metadata_background(id)).map(|row| parse_item(&row, sid)).collect()
    })).unwrap_or_default();
    port.done(addr, LibraryToastAnswer(items));
}

#[cfg(test)]
#[path = "library_toast_tests.rs"]
mod tests;
