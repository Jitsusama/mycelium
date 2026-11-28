//! The line agents' starts wait in for the node's room, so room freed goes
//! to them in a fair order rather than to whichever asks first. Each start
//! short of room joins it and waits to be told its turn may have come;
//! only the first turn is told, and takes it. Turns go round the cells: the
//! cell that took the node's room least lately goes first, and within a
//! cell the oldest ask. A start not yet waiting in the line goes behind
//! every turn there, whichever cell it is of. One past its own cell's
//! number waits for its cell's room as before, holding no one's turn
//! meanwhile, since that room is its cell's alone.
//!
//! A start refused for the node's room keeps its cell's place, one a cell:
//! for [`KEPT_FOR`] from the room it was told of, an ask from its cell takes
//! the node's room ahead of every other, and the room is held from the rest
//! until then. Of two places the one given first goes first, and a cell's
//! oldest start waiting takes up its place, so the two hold one turn.
//!
//! The line, its places and which cell took a turn when are held in memory
//! alone, never in the book's file, so a node started again begins with an
//! empty line. That costs only fairness, never a start: each still asks
//! the book as before.
//!
//! Long because its tests, nearly half of it, walk each way the line
//! orders its turns, keeps its places and wakes the start whose turn it is.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

use super::{
    Admitted, Book, CELL_AN_HOUR, HOUR, Kept, NODE_AN_HOUR, PACED_FOR_AN_AGENT, Room, Starts,
};

/// The most starts waiting in the line and places kept for refused ones,
/// together: far more than the node's hour lets start, so only asks
/// without end fill it. A start past it is refused at once, and a refusal
/// past it keeps no place.
const LINE_MOST: usize = 4 * NODE_AN_HOUR;

/// How long a refused start's place stands from the room it was told of,
/// in milliseconds: long enough for an asker told to ask again then to be
/// a little late, short enough that one never asking again holds the room
/// from others only a little while.
const KEPT_FOR: i64 = 180_000;

/// Why a start can't join the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Full {
    /// It holds [`LINE_MOST`] already.
    Line,
    /// Its cell has [`CELL_AN_HOUR`] starts waiting in it already, as many
    /// as the cell starts in an hour, so one cell can't fill the line.
    Cell,
}

impl Full {
    /// Why a start of `cell` is refused for it.
    fn why(self, cell: Option<&str>) -> String {
        match self {
            Self::Line => format!(
                "{LINE_MOST} starts wait in this node's line for room or hold their place in \
                 it, and it holds no more; ask again in a minute. {PACED_FOR_AN_AGENT}"
            ),
            Self::Cell => format!(
                "{} has {CELL_AN_HOUR} starts waiting in this node's line for room, as many as \
                 a cell starts in an hour, and it holds no more of the cell's; ask again in a \
                 minute. {PACED_FOR_AN_AGENT}",
                cell.unwrap_or("agents of no known cell")
            ),
        }
    }
}

/// A start waiting in the line.
#[derive(Debug, Clone)]
struct Waiter {
    ticket: u64,
    /// The cell it counts toward, none for agents of no known cell.
    cell: Option<String>,
    /// When it was first asked, in milliseconds since the epoch.
    asked_at: i64,
    /// When it stops waiting and is refused, so it holds no turn after.
    until: i64,
    /// Told when its turn may have come, keeping the word till it looks,
    /// so none is lost.
    wake: Arc<Notify>,
}

/// A place kept for a cell one of whose starts was refused for room.
#[derive(Debug, Clone)]
struct Place {
    cell: Option<String>,
    /// The order it was given in, counted with the line's tickets, so of
    /// any two places one is always first.
    given: u64,
    from: i64,
    to: i64,
}

impl Place {
    /// Whether it holds the node's room at `now`.
    fn holds(&self, now: i64) -> bool {
        self.from <= now && now <= self.to
    }

    /// When it counts as taking the node's room, so that room comes again
    /// once it lapses, as it does for a start that leaves the hour then.
    fn taken_at(&self) -> i64 {
        self.to + 1 - HOUR
    }
}

/// A turn the line holds: a start waiting, a place, or a place a start
/// waiting takes up.
#[derive(Debug, Clone, Copy)]
struct Turn<'a> {
    /// Which of its cell's turns it is, from 1.
    round: usize,
    stand: Stand,
    cell: Option<&'a str>,
    /// The start waiting that holds it, none for a place alone.
    ticket: Option<u64>,
    /// When it counts as taking the node's room.
    taken_at: i64,
}

impl Turn<'_> {
    /// Where it goes in the line, no two turns alike.
    fn order(&self) -> (usize, Stand) {
        (self.round, self.stand)
    }
}

/// How a turn stands within its round: places first, in the order given,
/// then starts waiting, the cell that took the node's room least lately
/// first, then the oldest ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stand {
    Placed(u64),
    Waiting {
        took: Option<u64>,
        asked_at: i64,
        ticket: u64,
    },
}

/// The node's line of starts waiting for its room, and the places kept.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    waiting: Vec<Waiter>,
    places: Vec<Place>,
    /// The turn each cell last took the node's room at, counted by
    /// `turns`, so the cell that took it least lately is told apart even
    /// within one millisecond.
    took: BTreeMap<Option<String>, u64>,
    turns: u64,
    next: u64,
    /// When the latest start judged was asked, as which cells are full is
    /// judged when room frees.
    seen: i64,
}

impl Line {
    /// Puts a start of `cell`, asked at `asked_at` and waiting till
    /// `until`, at the end of the line, woken by `wake` when its turn may
    /// have come, answering its ticket; or why it is full.
    fn join(
        &mut self,
        cell: Option<String>,
        asked_at: i64,
        until: i64,
        wake: Arc<Notify>,
    ) -> Result<u64, Full> {
        if self.waiting.len() + self.places.len() >= LINE_MOST {
            return Err(Full::Line);
        }
        if self.waiting.iter().filter(|one| one.cell == cell).count() >= CELL_AN_HOUR {
            return Err(Full::Cell);
        }
        let ticket = self.next;
        self.next += 1;
        self.waiting.push(Waiter {
            ticket,
            cell,
            asked_at,
            until,
            wake,
        });
        Ok(ticket)
    }

    /// Takes the start waiting as `ticket` out of the line.
    fn leave(&mut self, ticket: u64) {
        self.waiting.retain(|one| one.ticket != ticket);
    }

    /// What wakes the start waiting whose turn is first, as the line stood
    /// when last judged, past any place no start waits to take up.
    fn first(&self, full: impl Fn(Option<&str>) -> bool) -> Option<&Notify> {
        let turns = self.turns_at(self.seen, None, full);
        let ticket = turns.iter().find_map(|turn| turn.ticket)?;
        self.waiting
            .iter()
            .find(|one| one.ticket == ticket)
            .map(|one| &*one.wake)
    }

    /// What wakes the oldest start of `cell` waiting, whatever its turn.
    fn first_of(&self, cell: Option<&str>) -> Option<&Notify> {
        self.waiting
            .iter()
            .filter(|one| one.cell.as_deref() == cell)
            .min_by_key(|one| (one.asked_at, one.ticket))
            .map(|one| &*one.wake)
    }

    /// Keeps a place for `cell`, one of whose starts was refused at `now`
    /// and told of room at `room`, unless the cell keeps one already or
    /// the line is full: one place a cell, so a cell asking again and again
    /// holds no more of the node's room from the rest than one asking
    /// once.
    fn keep_place(&mut self, cell: Option<String>, room: i64, now: i64) {
        self.places.retain(|one| one.to >= now);
        let kept = self.places.iter().any(|one| one.cell == cell);
        if kept || self.waiting.len() + self.places.len() >= LINE_MOST {
            return;
        }
        let given = self.next;
        self.next += 1;
        self.places.push(Place {
            cell,
            given,
            from: room,
            to: room + KEPT_FOR,
        });
    }

    /// Notes that a start of `cell` took the node's room at `now`, taking
    /// up the earliest place kept for it, if any is still to lapse.
    fn took(&mut self, cell: Option<&str>, now: i64) {
        self.turns += 1;
        self.took.insert(cell.map(str::to_owned), self.turns);
        // Bounded as the line is: the cell that took its turn longest ago
        // is forgotten first, and so goes first again, as it would anyway.
        if self.took.len() > LINE_MOST
            && let Some(oldest) = self
                .took
                .iter()
                .min_by_key(|(_, turn)| **turn)
                .map(|(cell, _)| cell.clone())
        {
            self.took.remove(&oldest);
        }
        self.places.retain(|one| one.to >= now);
        let earliest = self
            .places
            .iter()
            .enumerate()
            .filter(|(_, one)| one.cell.as_deref() == cell)
            .min_by_key(|(_, one)| one.from)
            .map(|(at, _)| at);
        if let Some(at) = earliest {
            self.places.remove(at);
        }
    }

    /// When each start the line lets take the node's room before `asked`
    /// counts as taking it, waiting as `ticket` if it does, as of when it
    /// was asked: each turn before its own, a place no start waits to take
    /// up till it lapses and any other from then on. One not waiting in
    /// the line, and holding no place, has every turn before it, so a
    /// start asked afresh never takes room ahead of those waiting. One
    /// whose cell is `full`, past its own number, holds no turn, nor one
    /// whose wait is over.
    pub(super) fn ahead(
        &self,
        asked: &Kept,
        ticket: Option<u64>,
        full: impl Fn(Option<&str>) -> bool,
    ) -> Vec<i64> {
        let now = asked.at;
        let cell = asked.started_by.as_deref();
        let turns = self.turns_at(now, ticket, full);
        // Its own turn, or else the place its cell holds that no start
        // waits to take up, which it takes up itself.
        let own = turns
            .iter()
            .find(|turn| ticket.is_some() && turn.ticket == ticket)
            .or_else(|| {
                turns
                    .iter()
                    .find(|turn| turn.ticket.is_none() && turn.cell == cell)
            })
            .map(Turn::order);
        turns
            .iter()
            .filter(|turn| own.is_none_or(|own| turn.order() < own))
            .map(|turn| turn.taken_at)
            .collect()
    }

    /// The turns the line holds at `now`, in order: round by round, each
    /// cell's oldest start first, and in each round the cells holding
    /// places first, in the order given, then the cell that took the
    /// node's room least lately, then the oldest ask. A cell's oldest
    /// start waiting takes up its place, so the two are one turn. The
    /// start waiting as `ticket` is in it whatever its cell or wait.
    fn turns_at(
        &self,
        now: i64,
        ticket: Option<u64>,
        full: impl Fn(Option<&str>) -> bool,
    ) -> Vec<Turn<'_>> {
        let mut places: BTreeMap<Option<&str>, &Place> = BTreeMap::new();
        for one in self.places.iter().filter(|one| one.holds(now)) {
            if !full(one.cell.as_deref()) {
                places.entry(one.cell.as_deref()).or_insert(one);
            }
        }
        let mut waiting: Vec<&Waiter> = self
            .waiting
            .iter()
            .filter(|one| {
                Some(one.ticket) == ticket || (one.until >= now && !full(one.cell.as_deref()))
            })
            .collect();
        waiting.sort_by_key(|one| (one.asked_at, one.ticket));
        let mut rounds: BTreeMap<Option<&str>, usize> = BTreeMap::new();
        let mut turns: Vec<Turn<'_>> = waiting
            .into_iter()
            .map(|one| {
                let cell = one.cell.as_deref();
                let round = rounds.entry(cell).or_default();
                *round += 1;
                let stand = match places.remove(&cell) {
                    Some(place) => Stand::Placed(place.given),
                    None => Stand::Waiting {
                        took: self.took.get(&one.cell).copied(),
                        asked_at: one.asked_at,
                        ticket: one.ticket,
                    },
                };
                Turn {
                    round: *round,
                    stand,
                    cell,
                    ticket: Some(one.ticket),
                    taken_at: now,
                }
            })
            .collect();
        // A place no start waits to take up holds the room till it lapses.
        turns.extend(places.into_values().map(|place| Turn {
            round: 1,
            stand: Stand::Placed(place.given),
            cell: place.cell.as_deref(),
            ticket: None,
            taken_at: place.taken_at(),
        }));
        turns.sort_by_key(Turn::order);
        turns
    }
}

/// A start's place in the line: it leaves the line however its wait ends,
/// so an asker gone, its wait dropped, never holds the turn.
struct Waiting<'a> {
    starts: &'a Starts,
    ticket: Option<u64>,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket.take() {
            let mut book = self.starts.lock();
            book.line.leave(ticket);
            self.starts.wake(&book);
        }
    }
}

impl Starts {
    /// Lets `asked` go ahead as [`Self::admit`] does, but where the limits
    /// refuse it with room again within `waits` milliseconds, waits in the
    /// node's line for its turn and goes then, so a start a little early
    /// goes through by itself; one refused later is told when. It looks
    /// again only when told its turn may have come, or at the room it was
    /// told of, as a start leaves the hour or a place lapses, asking the
    /// book again as of `now`, the wall clock. The wait is kept by a clock
    /// that never steps back, so the wall clock set back meanwhile holds no
    /// start past `waits`.
    ///
    /// # Errors
    ///
    /// Why it is refused.
    pub async fn admitted_in_turn(
        &self,
        asked: Kept,
        waits: i64,
        now: impl Fn() -> i64,
    ) -> Result<Admitted, String> {
        // Each look judges the start as it was asked, so one counted at
        // one look, as a session brought back again, is judged afresh at
        // the next rather than staying counted.
        let first = super::bounded(asked);
        let until = first.at + waits;
        let mut asked = first.clone();
        let began = tokio::time::Instant::now();
        let mut waiting = Waiting {
            starts: self,
            ticket: None,
        };
        let wake = Arc::new(Notify::new());
        loop {
            // Told from before it looks, so nothing freed meanwhile is
            // missed: by the word to every start asking till it waits in
            // the line, and by its own word once it does.
            let outside = waiting.ticket.is_none();
            let freed = self.freed.notified();
            tokio::pin!(freed);
            if outside {
                freed.as_mut().enable();
            }
            let (why, room) = match self.in_turn(&mut asked, waiting.ticket) {
                Ok(admitted) => {
                    waiting.ticket = None;
                    return Ok(admitted);
                }
                Err(refused) => refused,
            };
            let waited = i64::try_from(began.elapsed().as_millis()).unwrap_or(i64::MAX);
            let left = waits.saturating_sub(waited);
            let Some(room) = room.filter(|room| left > 0 && room.at <= until) else {
                let ticket = waiting.ticket.take();
                return Err(self.refused(asked, ticket, why, room.and_then(Room::kept)));
            };
            if outside {
                let joined = {
                    let cell = asked.started_by.clone();
                    let wake = Arc::clone(&wake);
                    self.lock().line.join(cell, asked.at, until, wake)
                };
                match joined {
                    Ok(ticket) => waiting.ticket = Some(ticket),
                    Err(full) => {
                        let why = full.why(asked.started_by.as_deref());
                        return Err(self.refused(asked, None, why, None));
                    }
                }
            }
            // Room freed before it waited in the line is looked at once;
            // from then on only its own word wakes it, never every word
            // to the line.
            let missed = tokio::select! {
                biased;
                () = &mut freed, if outside => true,
                () = std::future::ready(()) => false,
            };
            if !missed {
                // The room it was told of counts the turns ahead of it,
                // places till they lapse, so it looks again then if not
                // told before.
                let sleep = u64::try_from((room.at - asked.at).clamp(0, left)).unwrap_or(0) + 1;
                tokio::select! {
                    () = wake.notified() => {}
                    () = tokio::time::sleep(Duration::from_millis(sleep)) => {}
                }
            }
            asked = Kept {
                at: now(),
                ..first.clone()
            };
        }
    }

    /// Lets `asked`, waiting in line as `ticket` if it does, go ahead
    /// where nothing refuses it, counting it as going and taking it out
    /// of the line, under the one lock, so two asked at once can't both
    /// pass; or answers why not, and when the limits would let it, if it
    /// is they that refuse it.
    pub(super) fn in_turn(
        &self,
        asked: &mut Kept,
        ticket: Option<u64>,
    ) -> Result<Admitted, (String, Option<Room>)> {
        let mut book = self.lock();
        book.line.seen = book.line.seen.max(asked.at);
        let admitted = {
            let refused = Self::coming_back(&book, asked)
                .map(|why| (why, None))
                .or_else(|| {
                    Self::once_an_hour(&book, asked);
                    self.refusal(&book, asked, asked.at, ticket)
                });
            if let Some(refused) = refused {
                return Err(refused);
            }
            let id = book.next;
            book.next += 1;
            if asked.counts() {
                book.line.took(asked.started_by.as_deref(), asked.at);
            }
            if let Some(ticket) = ticket {
                book.line.leave(ticket);
            }
            book.going.push((id, asked.clone()));
            Admitted {
                id,
                asked: asked.clone(),
            }
        };
        // The line moved, so whoever is next looks again.
        self.wake(&book);
        Ok(admitted)
    }

    /// Wakes the start waiting whose turn is first, since only it can take
    /// the room freed, and every start asking that waits in no line yet.
    /// Each wakes the next as it goes or leaves, so freed room wakes one
    /// start, never the whole line.
    pub(super) fn wake(&self, book: &Book) {
        let counted = Self::counted(book, book.line.seen);
        let full = Self::full(&counted);
        if let Some(first) = book.line.first(|cell| full.contains(&cell)) {
            first.notify_one();
        }
        self.freed.notify_waiters();
    }

    /// Wakes the oldest start of `cell` waiting, whose cell's own room
    /// freed, so one past its cell's number goes though it holds no turn.
    pub(super) fn wake_cell(book: &Book, cell: Option<&str>) {
        if let Some(first) = book.line.first_of(cell) {
            first.notify_one();
        }
    }

    /// Wakes every start waiting or asking, as a stop or resume does, since
    /// each is judged afresh by it.
    pub(super) fn wake_all(&self) {
        let book = self.lock();
        for one in &book.line.waiting {
            one.wake.notify_one();
        }
        self.freed.notify_waiters();
    }

    /// Keeps `asked` as refused for `why`, taking it out of the line as
    /// `ticket` if it waits there, and keeps its cell's place where it is
    /// a start that counts refused for want of the node's room till
    /// `place`; and answers `why`.
    pub(super) fn refused(
        &self,
        mut asked: Kept,
        ticket: Option<u64>,
        why: String,
        place: Option<i64>,
    ) -> String {
        let mut book = self.lock();
        let left = ticket.map(|ticket| book.line.leave(ticket)).is_some();
        if let Some(room) = place.filter(|_| asked.counts()) {
            book.line
                .keep_place(asked.started_by.clone(), room, asked.at);
        }
        asked.refused = Some(why.clone());
        self.keep_line(&mut book, asked);
        // Only a start leaving the line moves it, so only then is the next
        // woken; a refusal at a full line wakes none.
        if left {
            self.wake(&book);
        }
        why
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::HOUR;
    use super::*;
    use crate::declared::Kind;
    use crate::wire::By;

    const NOW: i64 = 1_800_000_000_000;

    /// The longest a start waits for room in these, as a node's does.
    const WAITS: i64 = 60_000;

    fn asked(by: By, cell: Option<&str>, at: i64) -> Kept {
        Kept {
            at,
            by,
            started_by: cell.map(str::to_owned),
            folder: None,
            program: Some("pi".to_owned()),
            resumes: None,
            reopens: None,
            carried: None,
            machine: None,
            held: None,
            failed: None,
            refused: None,
            once: None,
            joined: 0,
            again: false,
            declared: None,
            relayed_from: None,
        }
    }

    fn agent(cell: &str, at: i64) -> Kept {
        asked(By::Agent(Kind::Fence), Some(cell), at)
    }

    fn book() -> (tempfile::TempDir, Arc<Starts>) {
        let dir = tempfile::tempdir().expect("a folder");
        let starts = Starts::at(dir.path().join("starts.jsonl"));
        (dir, Arc::new(starts))
    }

    /// Fills the node's hour with starts still going, of cells other than
    /// the ones asking here: the first asked at `first`, the rest at
    /// `rest`, so room comes again an hour after each.
    fn filled(starts: &Starts, first: i64, rest: i64) -> Vec<Admitted> {
        filled_with(starts, 1, first, rest)
    }

    /// Fills the node's hour as [`filled`] does, the first `early` of them
    /// asked at `first`.
    fn filled_with(starts: &Starts, early: usize, first: i64, rest: i64) -> Vec<Admitted> {
        (0..NODE_AN_HOUR)
            .map(|one| {
                let cell = format!("CELL{:02}", one / CELL_AN_HOUR);
                let at = if one < early { first } else { rest };
                starts.admit(agent(&cell, at)).expect("within the hour")
            })
            .collect()
    }

    /// How many starts wait in the node's line.
    fn waiting(starts: &Starts) -> usize {
        starts.lock().line.waiting.len()
    }

    /// Lets every task woken run, so what it does is done.
    async fn settled() {
        for _ in 0..64 {
            tokio::task::yield_now().await;
        }
    }

    type Asking = tokio::task::JoinHandle<Result<Admitted, String>>;

    /// Asks `kept` as a node does, waiting for room, its wall clock
    /// running with the paused clock from when it is asked; answered once
    /// it waits in the line.
    async fn waits(starts: &Arc<Starts>, kept: Kept) -> Asking {
        let before = waiting(starts);
        let began = tokio::time::Instant::now();
        let from = kept.at;
        let clock = move || from + i64::try_from(began.elapsed().as_millis()).expect("short");
        let asking = Arc::clone(starts);
        let task = tokio::spawn(async move { asking.admitted_in_turn(kept, WAITS, clock).await });
        settled().await;
        assert_eq!(waiting(starts), before + 1, "it waits in the line");
        task
    }

    /// The cell of the one start of `asking` let go, once they settle.
    async fn let_go(asking: &mut Vec<Asking>) -> String {
        settled().await;
        let went: Vec<usize> = (0..asking.len())
            .filter(|at| asking[*at].is_finished())
            .collect();
        assert_eq!(went.len(), 1, "one start takes the room freed");
        let admitted = asking
            .remove(went[0])
            .await
            .expect("it ran")
            .expect("let go");
        admitted.asked.started_by.expect("a cell's")
    }

    // 80ECO2 saw one cell's free minute move three times while other
    // cells' starts took it: each waiter woke and raced, so whoever asked
    // most took most.
    #[tokio::test(start_paused = true)]
    async fn two_cells_waiting_take_room_in_turn_though_one_asked_three_times_first() {
        let (_dir, starts) = book();
        let mut going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let mut asking = Vec::new();
        for cell in ["OSPREY", "OSPREY", "OSPREY", "SKIFFS", "SKIFFS", "SKIFFS"] {
            asking.push(waits(&starts, agent(cell, NOW)).await);
        }
        let mut turns = Vec::new();
        for _ in 0..4 {
            let freed = going.pop().expect("one going");
            starts.keep_unbegun(freed, "it didn't begin", 0);
            turns.push(let_go(&mut asking).await);
        }
        assert_eq!(turns, ["OSPREY", "SKIFFS", "OSPREY", "SKIFFS"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_arriving_while_one_waits_is_held_behind_it() {
        let (_dir, starts) = book();
        let mut going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let mut asking = vec![waits(&starts, agent("OSPREY", NOW)).await];
        asking.push(waits(&starts, agent("SKIFFS", NOW)).await);
        let freed = going.pop().expect("one going");
        starts.keep_unbegun(freed, "it didn't begin", 0);
        // Before the one waiting has looked again, the room is its.
        let refused = starts
            .admit(agent("TERNSS", NOW))
            .expect_err("held behind those waiting");
        assert!(
            refused.contains("63 sessions through this node in the last hour and 2 more wait"),
            "{refused}"
        );
        assert_eq!(let_go(&mut asking).await, "OSPREY");
        assert!(!asking[0].is_finished(), "the one that came later waits on");
    }

    // Review round 1 (F3): a start not yet in the line took the first
    // round's turn of its cell, so one of a cell that never took room went
    // ahead of every start waiting whose cell had.
    #[test]
    fn a_start_asked_afresh_goes_behind_those_waiting_whatever_its_cell() {
        let mut line = Line::default();
        for cell in ["OSPREY", "SKIFFS"] {
            line.took(Some(cell), NOW - 1_000);
            line.join(Some(cell.to_owned()), NOW, NOW + WAITS, Arc::default())
                .expect("room in the line");
        }
        let ahead = line.ahead(&agent("TERNSS", NOW), None, |_| false);
        assert_eq!(ahead, [NOW, NOW], "both waiting go first");
    }

    // Review round 1 (F4): a cell's place and its start waiting to take it
    // up each counted as a turn ahead, though they take one room.
    #[test]
    fn a_place_and_the_start_taking_it_up_are_one_turn_ahead() {
        let mut line = Line::default();
        let room = NOW + 30_000;
        line.keep_place(Some("OSPREY".to_owned()), room, NOW);
        let ticket = line
            .join(
                Some("OSPREY".to_owned()),
                NOW + 1,
                NOW + WAITS,
                Arc::default(),
            )
            .expect("room in the line");
        let ahead = line.ahead(&agent("SKIFFS", room), None, |_| false);
        assert_eq!(ahead, [room], "one turn ahead");
        assert!(
            line.ahead(&agent("OSPREY", room), Some(ticket), |_| false)
                .is_empty(),
            "the turn is its own"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_whose_asker_is_gone_gives_up_its_turn_at_once() {
        let (_dir, starts) = book();
        let mut going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let gone = waits(&starts, agent("OSPREY", NOW)).await;
        let mut asking = vec![waits(&starts, agent("SKIFFS", NOW)).await];
        gone.abort();
        settled().await;
        assert_eq!(waiting(&starts), 1, "the gone asker's start left the line");
        let freed = going.pop().expect("one going");
        starts.keep_unbegun(freed, "it didn't begin", 0);
        assert_eq!(let_go(&mut asking).await, "SKIFFS");
    }

    #[test]
    fn a_refused_cell_asking_again_soon_takes_its_place_ahead_of_another() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        let refused = starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        assert!(refused.contains("room again in 1 minute"), "{refused}");
        let held = starts
            .admit(agent("SKIFFS", NOW + 2_000))
            .expect_err("the room freed is OSPREY's");
        assert!(
            held.contains("1 more wait ahead in its line for room or hold their place there"),
            "{held}"
        );
        let _back = starts
            .admit(agent("OSPREY", NOW + 2_000))
            .expect("its place");
    }

    // Review round 1 (F1, F18, F23): two cells refused for one room each
    // counted the other's place as ahead, so the room sat idle till both
    // places lapsed.
    #[test]
    fn of_two_cells_refused_for_one_room_the_first_refused_takes_it_at_once() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        let told = starts
            .admit(agent("SKIFFS", NOW + 1))
            .expect_err("and full still");
        assert!(told.contains("room again in 1 minute"), "{told}");
        starts
            .admit(agent("SKIFFS", NOW + 2_000))
            .expect_err("the room is OSPREY's, refused first");
        let _osprey = starts
            .admit(agent("OSPREY", NOW + 2_000))
            .expect("its place comes first");
    }

    // Review round 1 (F10): a place counted as a start taken for the
    // hour, so others were told to wait an hour for room it held for
    // three minutes at most.
    #[test]
    fn a_place_holds_the_room_from_others_only_till_it_lapses() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        let held = starts
            .admit(agent("SKIFFS", NOW + 2_000))
            .expect_err("the room freed is OSPREY's");
        assert!(held.contains("room again in 3 minutes"), "{held}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_waiting_behind_a_place_takes_the_room_once_it_lapses() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        let lapses = NOW + 1_000 + KEPT_FOR + 1;
        let asked = lapses - 30_000;
        let mut asking = vec![waits(&starts, agent("SKIFFS", asked)).await];
        tokio::time::advance(Duration::from_millis(29_990)).await;
        settled().await;
        assert!(
            !asking[0].is_finished(),
            "the place holds the room till it lapses"
        );
        tokio::time::advance(Duration::from_millis(20)).await;
        assert_eq!(let_go(&mut asking).await, "SKIFFS");
    }

    // Review round 1 (F2, F20, F24): each refusal kept its cell another
    // place, so one cell asking again and again held room from the rest.
    #[test]
    fn a_cell_refused_again_and_again_keeps_one_place() {
        let (_dir, starts) = book();
        let _going = filled_with(&starts, 2, NOW + 1_000 - HOUR, NOW);
        for at in [NOW, NOW + 1, NOW + 2] {
            starts
                .admit(agent("OSPREY", at))
                .expect_err("the node's hour is full");
        }
        // Two rooms free, and OSPREY's one place holds only one of them.
        let _skiffs = starts
            .admit(agent("SKIFFS", NOW + 2_000))
            .expect("the other room");
    }

    // Review round 1 (F11): a start refused for its own cell's limit kept
    // a place too, holding the node's room from the rest for a cell that
    // was past its own number.
    #[test]
    fn a_start_refused_for_its_cells_own_limit_keeps_no_place() {
        let (_dir, starts) = book();
        let _osprey: Vec<Admitted> = (0..CELL_AN_HOUR)
            .map(|one| {
                let at = if one == 0 { NOW + 1_000 - HOUR } else { NOW };
                starts.admit(agent("OSPREY", at)).expect("within its hour")
            })
            .collect();
        let _rest: Vec<Admitted> = (CELL_AN_HOUR..NODE_AN_HOUR)
            .map(|one| {
                let cell = format!("CELL{:02}", one / CELL_AN_HOUR);
                starts.admit(agent(&cell, NOW)).expect("within the hour")
            })
            .collect();
        let refused = starts
            .admit(agent("OSPREY", NOW))
            .expect_err("its cell's hour is full");
        assert!(refused.contains("OSPREY started 8 sessions"), "{refused}");
        let _skiffs = starts
            .admit(agent("SKIFFS", NOW + 2_000))
            .expect("OSPREY kept no place");
    }

    // Review round 1 (F25, F12): one cell could fill the line, and no
    // test filled it.
    #[tokio::test(start_paused = true)]
    async fn a_cell_waits_in_the_line_no_more_than_it_starts_in_an_hour() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let mut asking = Vec::new();
        for _ in 0..CELL_AN_HOUR {
            asking.push(waits(&starts, agent("OSPREY", NOW)).await);
        }
        let refused = starts
            .admitted_in_turn(agent("OSPREY", NOW), WAITS, || NOW)
            .await
            .expect_err("its cell waits its most");
        assert!(refused.contains("OSPREY has 8 starts waiting"), "{refused}");
        assert_eq!(waiting(&starts), CELL_AN_HOUR, "it never joined");
        let _skiffs = waits(&starts, agent("SKIFFS", NOW)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_past_the_lines_most_is_refused_at_once_and_keeps_no_place() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        // Only a minute's room is waited for, so it is places, one a cell,
        // that fill the line.
        for one in 0..LINE_MOST {
            starts
                .admit(agent(&format!("WREN{one:03}"), NOW))
                .expect_err("the node's hour is full");
        }
        assert_eq!(starts.lock().line.places.len(), LINE_MOST);
        let refused = starts
            .admitted_in_turn(agent("OSPREY", NOW), WAITS, || NOW)
            .await
            .expect_err("the line is full");
        assert!(refused.contains("256 starts wait"), "{refused}");
        assert_eq!(waiting(&starts), 0, "it never joined");
        assert_eq!(
            starts.lock().line.places.len(),
            LINE_MOST,
            "nor kept a place"
        );
    }

    #[test]
    fn a_refused_cells_place_lapses_unclaimed() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        // Till it lapses, its place holds the room freed from the rest.
        starts
            .admit(agent("SKIFFS", NOW + 1_000 + KEPT_FOR))
            .expect_err("OSPREY's place holds");
        let _skiffs = starts
            .admit(agent("SKIFFS", NOW + 1_000 + KEPT_FOR + 1))
            .expect("OSPREY never asked again, so its place lapsed");
    }

    #[tokio::test(start_paused = true)]
    async fn the_persons_start_is_never_held() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 1_000 - HOUR, NOW);
        starts
            .admit(agent("OSPREY", NOW))
            .expect_err("the node's hour is full");
        // Review round 1 (F15): this passed with no place held at all.
        let held = NOW + 2_000;
        let person = || asked(By::Person, None, held);
        let _admitted = starts.admit(person()).expect("the person's own start");
        let _waited = starts
            .admitted_in_turn(person(), WAITS, || held)
            .await
            .expect("and it waits for no one");
        assert_eq!(waiting(&starts), 0, "and never joined the line");
        starts
            .admit(agent("SKIFFS", held))
            .expect_err("the place holds the room still");
        let _osprey = starts
            .admit(agent("OSPREY", held))
            .expect("and the person's took none of it");
    }

    // Review round 1 (F7): a start bringing a session back, counted at one
    // look as brought back again, stayed counted at every look after.
    #[tokio::test(start_paused = true)]
    async fn a_session_brought_back_is_judged_afresh_at_each_look() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let back = |at| Kept {
            resumes: Some("WREN001".to_owned()),
            ..agent("OSPREY", at)
        };
        let first = starts
            .admit(back(NOW - 1_000))
            .expect("brought back uncounted");
        let mut asking = vec![waits(&starts, back(NOW)).await];
        // The first brought nothing back, so the second is uncounted after
        // all.
        starts.keep(first, Err("it failed".to_owned()), 0);
        assert_eq!(let_go(&mut asking).await, "OSPREY");
    }

    // Review round 1 (F12): no test let a wait run out.
    #[tokio::test(start_paused = true)]
    async fn a_start_whose_room_never_comes_is_refused_at_its_wait_and_leaves() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        // Its wall clock stands still, so the room it is told of never
        // comes.
        let asking = Arc::clone(&starts);
        let task = tokio::spawn(async move {
            asking
                .admitted_in_turn(agent("OSPREY", NOW), WAITS, || NOW)
                .await
        });
        settled().await;
        assert_eq!(waiting(&starts), 1, "it waits in the line");
        tokio::time::advance(Duration::from_secs(59)).await;
        settled().await;
        assert!(!task.is_finished(), "it waits out its minute");
        tokio::time::advance(Duration::from_secs(2)).await;
        settled().await;
        let refused = task.await.expect("it ran").expect_err("its wait ran out");
        assert!(refused.contains("room again"), "{refused}");
        assert_eq!(waiting(&starts), 0, "and it left the line");
    }

    // Review round 1 (F19, F26): each refusal woke every start waiting, to
    // judge itself again under the book's lock.
    #[tokio::test(start_paused = true)]
    async fn a_start_refused_at_once_wakes_none_waiting() {
        let (_dir, starts) = book();
        let _going = filled(&starts, NOW + 30_000 - HOUR, NOW + 30_000 - HOUR);
        let _osprey = waits(&starts, agent("OSPREY", NOW)).await;
        let _skiffs = waits(&starts, agent("SKIFFS", NOW)).await;
        tokio::time::advance(Duration::from_secs(1)).await;
        settled().await;
        starts
            .admit(agent("TERNSS", NOW))
            .expect_err("those waiting go first");
        settled().await;
        // One woken would have judged itself again a second on.
        assert_eq!(starts.lock().line.seen, NOW, "none woke");
    }

    // Review round 1 (F13): no test showed a start past its cell's own
    // number holding no turn; now only the first is woken, it must be one
    // that can take the room.
    #[tokio::test(start_paused = true)]
    async fn a_start_past_its_cells_number_holds_no_turn_from_another() {
        let (_dir, starts) = book();
        let mut going: Vec<Admitted> = (0..NODE_AN_HOUR)
            .map(|one| {
                // SKIFFS took the node's room last, so but for OSPREY's
                // cell being full, OSPREY's turn would come first.
                let cell = if one < CELL_AN_HOUR {
                    "OSPREY".to_owned()
                } else if one == NODE_AN_HOUR - 1 {
                    "SKIFFS".to_owned()
                } else {
                    format!("CELL{:02}", one / CELL_AN_HOUR)
                };
                let at = NOW + 30_000 - HOUR;
                starts.admit(agent(&cell, at)).expect("within the hour")
            })
            .collect();
        let mut asking = vec![waits(&starts, agent("OSPREY", NOW)).await];
        asking.push(waits(&starts, agent("SKIFFS", NOW)).await);
        let freed = going.remove(CELL_AN_HOUR);
        starts.keep_unbegun(freed, "it didn't begin", 0);
        assert_eq!(let_go(&mut asking).await, "SKIFFS");
    }
}
