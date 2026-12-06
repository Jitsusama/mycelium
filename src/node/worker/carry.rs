//! A carry a room's session asks of itself, to a room beside its own,
//! on the worker socket, since a room's session has no node socket to
//! ask one through. The node tells the session to carry as it tells
//! any session that asks one of itself, keeps the carry in its record
//! and carries it on: the session's work goes into its quest's
//! handover, the room beside is asked to start it, and that room's
//! node judges for itself whether it takes it.
//!
//! Only a room's seat asks one, as it asks a run ([`super::run`]): a
//! hold the node itself says it started looser than strict, on a
//! machine whose sessions run as an account of their own and that
//! keeps which machine made it ([`sprout::said_looser`]). Who asks is
//! never what the ask says: the kernel names the asking process, the
//! node's own record of the holds names the one it runs below, and
//! the node's own listing names the one session in that hold, which
//! alone is carried, for the quest its presence says. The ask carries
//! a room and a reason, so nothing a session adds names another
//! session, a quest, a fence or a folder, and only a room beside this
//! one, as a sprout may name one ([`sprout::lacking`]), is carried to.
//!
//! No session is lost by one. Its harness parks its hold as it
//! leaves, so the session stays on this machine, asleep, until the
//! room beside holds it: then its hold here is let go, as an
//! unattended room's is. Where that room's own node refuses its
//! start, the hold is woken and the same session runs on here; where
//! nothing answers, it stays parked and the room is asked again, under
//! the same name, at each minute's look, by this node or the one
//! started after it, since the carry is kept in the record.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::net::unix::OwnedWriteHalf;

use super::super::{
    CARRIED_ON_WITHIN, ForWhom, Session, Shared, Vouched, asks_in, held_on, stands, write,
};
use super::{own, reads, sprout};
use crate::carry::through::Through;
use crate::carry::{Done, Hands as _, Ordered, easing, ground, kept, ordered, settle};
use crate::declared::Kind;
use crate::facts::Machine;
use crate::share::exchange::Places;
use crate::share::ledger::is_quest;
use crate::steer;
use crate::store::Store;
use crate::wire::By;

/// The most bytes of a reason a carry takes: why it goes, not a file
/// sent as one.
const WHY_MOST: usize = 1024;

/// A carry as the worker socket takes it: the room beside this one its
/// session goes to and why, nothing else. Any other field refuses the
/// ask, so nothing a session adds can name a session, a quest, a
/// fence or a folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Carrying {
    /// The room beside this one its session goes to.
    to: String,
    /// Why it goes, as its session says.
    why: String,
}

/// What a carry taken is answered: the room its session was told to
/// carry to.
#[derive(Debug, Serialize)]
enum Told {
    /// The session was told, and the node carries it on.
    Carrying {
        /// The room it goes to.
        to: String,
    },
}

/// The holds with a carry to a room beside going in this process: by
/// the folder their node keeps its holds in, and their id there.
type Goings = BTreeSet<(PathBuf, String)>;

static GOING: Mutex<Goings> = Mutex::new(BTreeSet::new());

fn going() -> MutexGuard<'static, Goings> {
    // A panic while holding the lock leaves the set as it was before
    // it, so carrying on with it is sound.
    GOING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The room beside this one that a seat's carry of itself goes to, as
/// the node carrying it on holds it: what lets that one carry name a
/// room, and what that room's own node last answered its start. Its
/// hold has this one carry going until every node holding this is
/// dropped, as the carry ends.
#[derive(Debug)]
pub(in crate::node) struct Beside {
    /// The room it goes to.
    pub(in crate::node) room: String,
    /// The fence this node's own word says it started the hold in,
    /// the strict one where it says none: what the seat is judged to
    /// run in, its process being another account's to read.
    pub(in crate::node) started: Kind,
    /// What that room's node answered the start: nothing yet, that it
    /// started, or why it refused it. One it started is never said
    /// refused after.
    answered: Mutex<Option<Result<(), String>>>,
    /// Its hold, among those with a carry going.
    hold: (PathBuf, String),
}

impl Beside {
    /// A carry of `hold`, a hold of the node keeping its holds in
    /// `folder`, to `room`, a hold its node `started` in that fence;
    /// none where that hold has one going.
    fn going(folder: &Path, hold: &str, room: &str, started: Kind) -> Option<Arc<Self>> {
        let hold = (folder.to_owned(), hold.to_owned());
        going().insert(hold.clone()).then(|| {
            Arc::new(Self {
                room: room.to_owned(),
                started,
                answered: Mutex::default(),
                hold,
            })
        })
    }

    /// Keeps what the room's node answered a start of this carry's:
    /// that it started, or `why` it refused it.
    pub(in crate::node) fn answered(&self, said: Result<(), &str>) {
        let mut answered = self.answered.lock().unwrap_or_else(PoisonError::into_inner);
        if !matches!(*answered, Some(Ok(()))) {
            *answered = Some(said.map_err(str::to_owned));
        }
    }

    /// Why the room's node refused its start, where that is the last
    /// it said and it never started it.
    fn refused(&self) -> Option<String> {
        let answered = self.answered.lock().unwrap_or_else(PoisonError::into_inner);
        answered.clone().and_then(Result::err)
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        going().remove(&self.hold);
    }
}

/// Whether the line kept of `carry` says a seat asked it of itself to
/// a room beside its own, which only this file writes.
pub(in crate::node) fn beside(carry: &kept::Kept) -> bool {
    carry.line.get("beside") == Some(&serde_json::Value::Bool(true))
}

/// Answers a connection whose first ask is the carry `asked`, for the
/// process `client`, in one line: the room its session was told to
/// carry to, or why it isn't carried ([`asking`]).
pub(super) async fn carry<S: Store>(
    shared: &Shared<S>,
    client: (i32, Option<u64>),
    asked: Carrying,
    mut writing: OwnedWriteHalf,
) {
    let told = asking(shared, client, asked)
        .await
        .map(|to| Told::Carrying { to });
    // An asker that hung up already hears nothing either way.
    let _ = write(&mut writing, &told).await;
}

/// Tells the one session in the hold the process `client` runs in to
/// carry to the room beside this one that `asked` names, keeps that
/// carry and carries it on, answering the room: for that session
/// while its process is still the one that connected
/// ([`own::asker_hold`]), for the quest the node's listing of it
/// says, and as an agent in the agent fence, which is as loose as a
/// hold that may ask one was started.
///
/// # Errors
///
/// In one line, with nothing told, kept or asked of any machine:
/// where the reason is blank or longer than [`WHY_MOST`]; where the
/// process runs in no hold here; where that hold is none a room's
/// node itself says it started looser than strict
/// ([`sprout::said_looser`]), which is told nothing of the machines
/// here; where this machine keeps none as having made it, so is no
/// room; where the node lists no one session in the hold; where that
/// session says no quest, or one that is no quest's id; where the room
/// named is none beside this one that a carry may name
/// ([`sprout::lacking`]), this machine and the one that made it among
/// them; where the hold has a carry going already; or where a
/// session's carry of itself is refused wherever it goes
/// ([`Shared::carry_from_here`]).
pub(super) async fn asking<S: Store>(
    shared: &Shared<S>,
    client: (i32, Option<u64>),
    asked: Carrying,
) -> Result<String, String> {
    let Carrying { to: room, why } = asked;
    if why.trim().is_empty() {
        return Err("a carry says why, and a blank reason says nothing".to_owned());
    }
    if why.len() > WHY_MOST {
        return Err(format!(
            "a carry's reason may be {WHY_MOST} bytes at most, so nothing was asked"
        ));
    }
    let hold = own::asker_hold(&shared.held, client, &shared.processes)?;
    // Judged before any machine is named, so a hold that asks none is
    // told nothing of the machines here.
    sprout::said_looser(shared, &hold).map_err(|why| {
        format!(
            "{why}, so {hold} asks no carry to a room beside {}: only a hold its node says \
             it started looser than strict asks one",
            shared.machine
        )
    })?;
    // A machine keeping none as having made it is no room: one it
    // made would take its session as its maker's, unjudged.
    let places = shared
        .shares
        .clone()
        .filter(|places| matches!(places.maker(), Ok(Some(_)) | Err(_)))
        .ok_or_else(|| {
            format!(
                "{} keeps no machine as having made it, so it is no room and none stands \
                 beside it: {hold} asks no carry",
                shared.machine
            )
        })?;
    // One carry at a time, so the session is read as it stands once
    // every carry before this one was told.
    let _carrying = shared.carrying.lock().await;
    let (address, quest) = seat_in(shared, &hold)?;
    if let Some((lacks, could_be)) = sprout::lacking(shared, &room, "a carry")? {
        return Err(format!(
            "{room:?} is no room beside {} that a carry here may name, since {lacks}, so \
             {hold} carries nothing there: {could_be}",
            shared.machine
        ));
    }
    let Some(beside) = shared.seat_free(&hold, &room) else {
        return Err(shared.going_for(&hold));
    };
    // Who asked, where and for which quest: the record of carries
    // keeps the reason, as it keeps any carry's.
    said!("{address} in {hold} asks a carry to {room} for {quest}");
    let mut node = shared.clone();
    node.beside = Some(beside);
    let said = serde_json::json!({ "act": ordered::ACT, "to": room, "why": why });
    let sessions = node.lock().state.sessions();
    let target = node.alone_here(&sessions, &address)?;
    let id = easing::id(target).to_owned();
    let extra = serde_json::json!({ "asker": id, "quest": quest, "itself": true, "beside": true });
    let by = By::Agent(Kind::Fence);
    // Before it is told, so a refusal it writes at once is read as
    // this carry's, not passed over as an earlier one's.
    let began = jiff::Timestamp::now();
    let for_whom = ForWhom::AnAgent(asks_in(by, false));
    node.carry_from_here(target, &address, &said, (&address, for_whom), extra)
        .await?;
    node.carry_on(
        (vec![target.clone()], false, began),
        (quest, room.clone(), places),
        Ordered { by: address, why },
        seat(id),
    );
    Ok(room)
}

/// Whom the node asks as where it carries on a seat's carry of
/// itself: an agent in the agent fence, its starts charged to the
/// session carried, `id`.
fn seat(id: String) -> Vouched {
    Vouched {
        by: By::Agent(Kind::Fence),
        charged: Some(id),
        unfenced: None,
        sprouted_from: None,
    }
}

/// The one session the node lists in `hold`, by its address in
/// capitals, and the quest its presence says; or why it asks no
/// carry.
fn seat_in<S: Store>(shared: &Shared<S>, hold: &str) -> Result<(String, String), String> {
    let session = sprout::listed_in(shared, hold).map_err(|several| {
        if several {
            format!("more than one session is listed in {hold}, so whose carry it is can't be told")
        } else {
            format!("no session is listed in {hold}, so no cell is there to carry")
        }
    })?;
    let address = session.address.to_ascii_uppercase();
    let Some(quest) = session.quest else {
        return Err(format!(
            "{address} in {hold} says no quest it works on, and a room beside {} takes only \
             a quest the room asking was given, so it isn't carried",
            shared.machine
        ));
    };
    if !is_quest(&quest) {
        return Err(format!(
            "{address} in {hold} says it works on what is no quest's id, so it isn't carried"
        ));
    }
    Ok((address, quest))
}

impl<S: Store> Shared<S> {
    /// Whether `machine` is the room beside this one that the carry
    /// this node carries on goes to: never for a client's node.
    pub(in crate::node) fn goes_beside(&self, machine: &str) -> bool {
        self.beside
            .as_ref()
            .is_some_and(|beside| beside.room == machine)
    }

    /// Whether a carry to `to`, the machine `there`, starts nowhere:
    /// a room or a worker, as every carry reads one
    /// ([`ground::kept_as_lent`]), but for the room beside that this
    /// node's own carry goes to, which is refused only where it
    /// reaches what a lent machine alone reaches.
    pub(in crate::node) fn starts_nowhere(&self, to: &str, there: &Machine) -> bool {
        if self.goes_beside(to) {
            ground::Lent::of(there) != ground::Lent::Not
        } else {
            ground::kept_as_lent(there)
        }
    }

    /// A carry of `hold` to `room`, where it has none going: none in
    /// this process, and none in the record of carries that still
    /// waits on its session or on the room it went to.
    fn seat_free(&self, hold: &str, room: &str) -> Option<Arc<Beside>> {
        let beside = Beside::going(&self.held, hold, room, self.started_in(hold))?;
        let now = jiff::Timestamp::now();
        let sightings = self.sightings();
        let newest = self
            .carries_looked_at()
            .into_iter()
            .find(|carry| carry.said("held") == hold && carry.said("from") == self.machine);
        let waits = newest.filter(beside_line).is_some_and(|carry| {
            let seen = sightings.seen(&carry, self.handed(&carry));
            match kept::standing(&carry, &seen) {
                kept::State::Carrying => true,
                // Told, and neither left nor refused: the node waits
                // on it no longer than it carries one on.
                kept::State::Ordered => {
                    now.duration_since(carry.at).unsigned_abs() < CARRIED_ON_WITHIN
                }
                _ => false,
            }
        });
        (!waits).then_some(beside)
    }

    /// The fence this node's own word says it started `hold` in, read
    /// as [`sprout::said_looser`] reads it; the strict one where it
    /// says none or its word can't be taken, the strictest a session
    /// is judged in.
    fn started_in(&self, hold: &str) -> Kind {
        reads::nodes_word(self, hold)
            .ok()
            .flatten()
            .unwrap_or(Kind::Strict)
    }

    /// What a hold with a carry going is told of another.
    fn going_for(&self, hold: &str) -> String {
        let to = self
            .carries_looked_at()
            .into_iter()
            .find(|carry| carry.said("held") == hold && beside_line(carry))
            .map_or_else(
                || "a room beside".to_owned(),
                |carry| carry.said("to").to_owned(),
            );
        format!(
            "{hold} has a carry going to {to} already, so it asks no other until that one \
             has arrived, come back or been refused"
        )
    }

    /// Says how the seat's carry of `sessions` to `to` ended, once the
    /// node has carried it on through `hands`, and wakes its hold
    /// where the room beside refused it ([`Self::wakes_refused`]).
    /// One that `arrived` is let go at a look
    /// ([`Self::let_go_carried`]). One the room never answered, or
    /// that failed here once its session had left, stays parked, and
    /// the room is asked again at each look
    /// ([`Self::ask_beside_again`]). It waits on files, so it runs off
    /// the node's loop.
    pub(in crate::node) fn seat_carried(
        &self,
        hands: &mut Through,
        sessions: &[Session],
        to: &str,
        arrived: bool,
    ) {
        let (Some(beside), [session]) = (&self.beside, sessions) else {
            return;
        };
        let (address, id) = (&session.address, easing::id(session));
        let Some(hold) = session.held.as_deref().filter(|_| !arrived) else {
            return;
        };
        let parked = crate::hold::held(&self.held)
            .iter()
            .find(|one| one.id == hold)
            .map(|one| one.parked);
        match (beside.refused(), parked) {
            (Some(why), _) if held_on(&self.lock().state.sessions(), id, to) => said!(
                "{to} refused the start of {address}, carried there by itself, yet its node \
                 says it holds it, so {hold} is left as it stands here: {why}"
            ),
            (Some(why), Some(true)) => self.wakes_refused(hands, (address, id, hold), to, &why),
            (Some(why), _) => said!(
                "{to} refused the start of {address}, carried there by itself, and {hold} \
                 isn't parked here, so nothing here wakes it: what it carried waits in its \
                 quest's handover: {why}"
            ),
            (None, Some(true)) => said!(
                "{address}, carried to {to} by itself, isn't held there yet, so {hold} stays \
                 parked here and {to} is asked again, under the same name, at each look"
            ),
            (None, _) => {}
        }
    }

    /// Wakes `hold`, parked here by the session `id` going by
    /// `address` as it left on its own carry to `to`, whose node
    /// refused its start for `why`: the same session runs on here.
    /// Its done file is marked started first, so no later carry
    /// starts it anywhere while it runs here.
    fn wakes_refused(
        &self,
        hands: &mut Through,
        (address, id, hold): (&str, &str, &str),
        to: &str,
        why: &str,
    ) {
        let done = hands.done().map(|done| {
            done.into_iter()
                .find(|one: &Done| one.session == id)
                .map(|one| hands.started(&one, &self.machine))
        });
        if let Err(unmarked) | Ok(Some(Err(unmarked))) = done {
            said!(
                "{address}'s done file here couldn't be marked started, so move it out of \
                 the handover before carrying again: {unmarked}"
            );
        }
        match steer::wake(&crate::hold::wake(&self.held, hold), address) {
            Ok(()) => said!(
                "{to} refused the start of {address}, carried there by itself, so {hold}, \
                 parked here, is woken and it runs on here: {why}"
            ),
            Err(error) => said!(
                "{to} refused the start of {address}, carried there by itself, and {hold}, \
                 parked here, couldn't be woken: {error}; `mycelium steer {address}` wakes \
                 it: {why}"
            ),
        }
        self.said.sessions_moved();
    }

    /// Asks again each room beside that a seat here carried itself to
    /// and that never answered: each hold's newest carry from here,
    /// where its line says a seat asked it of itself, its session left
    /// and refused nothing, its hold stands parked with no wake beside
    /// it and no other session in it, the session runs nowhere, and
    /// no carry of the hold is going in this process. A node started
    /// afresh finds each in the record, so a carry outlives the node
    /// that was asked it. Asked under the name it was first asked
    /// under, so a start that landed unanswered is joined, never made
    /// twice, while the room's node holds that name.
    pub(in crate::node) fn ask_beside_again(&self) {
        let Some(places) = self.shares.clone() else {
            return;
        };
        let holds = crate::hold::held(&self.held);
        if !holds.iter().any(|one| one.parked) {
            return;
        }
        let sessions = self.lock().state.sessions();
        let sightings = self.sightings();
        let mut named = BTreeSet::new();
        for carry in settle::newest_each(self.carries_looked_at()) {
            let (hold, to) = (carry.said("held").to_owned(), carry.said("to").to_owned());
            // Newest first, so a hold a later carry named is that one's.
            if !named.insert(hold.clone()) || !beside_line(&carry) {
                continue;
            }
            let parked = holds.iter().any(|one| one.parked && one.id == hold);
            let woken = crate::hold::wake(&self.held, &hold)
                .symlink_metadata()
                .is_ok();
            let stood_in = sessions.iter().any(|one| {
                stands(one) && one.machine == self.machine && one.held.as_deref() == Some(&*hold)
            });
            let seen = sightings.seen(&carry, self.handed(&carry));
            let waits = seen.left && kept::standing(&carry, &seen) == kept::State::Carrying;
            if !parked || woken || stood_in || !waits || carry.said("from") != self.machine {
                continue;
            }
            let started = self.started_in(&hold);
            let Some(beside) = Beside::going(&self.held, &hold, &to, started) else {
                continue;
            };
            let mut node = self.clone();
            node.beside = Some(beside);
            let places = Arc::clone(&places);
            // Off the node's loop, on its runtime, which carries it on.
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                drop(runtime.spawn_blocking(move || node.asks_again(&carry, places)));
            }
        }
    }

    /// Carries on again the seat's carry `carry`, where its session's
    /// done file here is still to start; one started already waits on
    /// the room that started it, or was woken here. It reads the
    /// handover, so it runs off the node's loop.
    fn asks_again(&self, carry: &kept::Kept, places: Arc<Places>) {
        let (id, quest, to) = (carry.said("session"), carry.said("quest"), carry.said("to"));
        let mut hands = Through::new(self.node.clone(), (*places).clone(), quest, Duration::ZERO);
        if !hands
            .done()
            .is_ok_and(|done| done.iter().any(|one| one.session == id))
        {
            return;
        }
        let address = carry.said("address");
        let listed = self.lock().state.sessions();
        let listed = listed
            .into_iter()
            .find(|one| one.machine == self.machine && easing::id(one) == id);
        let Some(mut session) = listed else {
            return;
        };
        // Its hold as its line kept it: a session that ended names none.
        session.held = Some(carry.said("held").to_owned());
        said!("{address}, carried to {to} by itself and not held there yet: {to} is asked again");
        let ordered = Ordered {
            by: address.to_owned(),
            why: carry.said("why").to_owned(),
        };
        self.carry_on(
            (vec![session], false, carry.at),
            (quest.to_owned(), to.to_owned(), places),
            ordered,
            seat(id.to_owned()),
        );
    }
}

/// Whether `carry` is a seat's of itself to a room beside, from a hold
/// its line names.
fn beside_line(carry: &kept::Kept) -> bool {
    beside(carry) && !carry.said("held").is_empty()
}

#[cfg(test)]
mod tests;
