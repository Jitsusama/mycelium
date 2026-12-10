//! A recall asked of the machines an ask's sessions run on.
//!
//! Until 10 December 2026 the person's search found nothing a
//! session on another machine wrote: the node asked its own reader,
//! which holds no log of a session that runs on a room. The node now
//! asks each machine its record shows a session on, over the link
//! that reaches it ([`crate::link::starts::Asks::recall`]), while
//! its own reader reads the rest, and answers once with what all of
//! them found.
//!
//! Each machine is asked once for all its sessions the ask names,
//! and all machines at once, so the whole answer comes within the
//! one wait its ask names. Nothing is dialled, asked again or held
//! to wait: a machine no link reaches, one at rest, one whose build
//! carries no recall and one this node is asking already are each
//! said as why its sessions are unread ([`Unread`]), and the next
//! search asks afresh. So a portal that asks again and again puts
//! one frame at a time on a machine's link, never a queue of them.
//!
//! What another machine answers is held to an answer's shape here
//! as this machine's reader's is, and to the one bound on the whole
//! answer's text; why it left a session unread is said in a line of
//! this node's, never in that machine's words.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{AFAR_BUSY, Ask, Found, ONLY_ITS_MAKER, Unread, said_here, shaped};
use crate::link::recall::Recalled;
use crate::link::starts::Asks;
use crate::run::Untold;

/// How much sooner than this node's asker waits another machine's
/// reader is told to be done, in milliseconds: the time its answer
/// has to cross two links' loops and a node.
const CROSSING: u64 = 250;

/// The machines this node is asking a recall of now, so each is
/// asked one at a time whatever asks here.
#[derive(Debug, Default)]
pub(in crate::node) struct Asking(Mutex<HashSet<String>>);

/// One machine's turn to be asked, until dropped.
struct Turn(Arc<Asking>, String);

impl Asking {
    /// The turn to ask `machine`, none while it is being asked.
    fn turn(self: &Arc<Self>, machine: &str) -> Option<Turn> {
        let mut asking = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (asking.insert(machine.to_owned())).then(|| Turn(Arc::clone(self), machine.to_owned()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut asking = (self.0).0.lock().unwrap_or_else(PoisonError::into_inner);
        asking.remove(&self.1);
    }
}

impl Ask {
    /// The ids of the sessions this ask names that `places` shows
    /// on another machine, by that machine, each in the order asked.
    fn afar<'a>(&'a self, places: &'a HashMap<String, String>) -> BTreeMap<&'a str, Vec<&'a str>> {
        let mut afar: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for one in &self.sessions {
            if let Some(machine) = places.get(&one.id) {
                afar.entry(machine).or_default().push(&one.id);
            }
        }
        afar
    }

    /// What another machine's node is asked of the sessions `ids`
    /// names: what this node read of them, never what its asker
    /// wrote, to be done [`CROSSING`] sooner than this ask waits.
    fn asked_afar(&self, ids: &[&str]) -> Value {
        let sessions: Vec<Value> = (self.sessions.iter())
            .filter(|one| ids.contains(&one.id.as_str()))
            .map(|one| json!({"id": one.id, "all": one.all, "any": one.any}))
            .collect();
        let within = self.within.saturating_sub(CROSSING).max(1);
        json!({"sessions": sessions, "most": self.most, "within": within})
    }

    /// What `machine` said of each of the sessions `ids` names,
    /// where asking it went as `recalled`: its lines in shape
    /// ([`shaped`]) or why each is unread. A refusal is said in
    /// the log once for the machine and the kind it is, in this
    /// node's words: the other machine's are compared and dropped.
    fn read_afar(
        &self,
        (machine, ids): (&str, Vec<String>),
        recalled: Recalled,
        untold: &Untold,
    ) -> Vec<(String, Found)> {
        let all = |unread: Unread| ids.iter().map(|id| (id.clone(), Err(unread))).collect();
        let refused = |unread: Unread| {
            let refused = format!(
                "recall: {machine:?} refused the search of what its sessions wrote that \
                 this machine asked over its link, so they are answered as unread, {:?}; \
                 said once",
                unread.said()
            );
            if untold.first(&refused) {
                said!("{refused}");
            }
            all(unread)
        };
        let found = match recalled {
            Recalled::Answered(found) => found,
            Recalled::Unreached => return all(Unread::Unreached),
            Recalled::AtRest => return all(Unread::AtRest),
            Recalled::TooOld => return all(Unread::TooOld),
            Recalled::Unanswered => return all(Unread::Unanswered),
            Recalled::NotItsMaker => return refused(Unread::NotItsMaker),
            Recalled::Refused(why) if why == ONLY_ITS_MAKER => {
                return refused(Unread::NotItsMaker);
            }
            Recalled::Refused(why) if why == AFAR_BUSY => return all(Unread::BusyThere),
            Recalled::Refused(_) => return refused(Unread::Refused),
        };
        let entries = found.get("recalled").and_then(Value::as_array);
        let whys = found.get("unread_why").and_then(Value::as_object);
        let of = |id: &str| {
            let named = |one: &&Value| one.get("id").and_then(Value::as_str) == Some(id);
            match entries.and_then(|entries| entries.iter().find(named)) {
                Some(entry) => {
                    shaped(entry, self.most).ok_or(Unread::There(super::There::Misshapen))
                }
                None => Err(Unread::there(
                    whys.and_then(|whys| whys.get(id)).and_then(Value::as_str),
                )),
            }
        };
        ids.iter().map(|id| (id.clone(), of(id))).collect()
    }
}

/// What each machine `places` shows a session of `ask` on said of
/// it, by the session's id: every such machine asked at once over
/// the link that reaches it now, each once and for this ask's wait
/// at the longest, and none that is being asked already.
async fn asked(
    ask: &Ask,
    places: &HashMap<String, String>,
    (asks, asking, untold): (&Asks, &Arc<Asking>, &Untold),
) -> HashMap<String, Found> {
    let within = Duration::from_millis(ask.within);
    let mut found = HashMap::new();
    let mut answering = tokio::task::JoinSet::new();
    for (machine, ids) in ask.afar(places) {
        let asked = ask.asked_afar(&ids);
        let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
        let Some(turn) = asking.turn(machine) else {
            found.extend(ids.into_iter().map(|id| (id, Err(Unread::Asking))));
            continue;
        };
        let (asks, machine) = (asks.clone(), machine.to_owned());
        answering.spawn(async move {
            let recalled = asks.recall(&machine, asked, within).await;
            drop(turn);
            (machine, ids, recalled)
        });
    }
    // One that ended without its answer leaves its sessions out,
    // which reads as unanswered.
    while let Some(answered) = answering.join_next().await {
        if let Ok((machine, ids, recalled)) = answered {
            found.extend(ask.read_afar((&machine, ids), recalled, untold));
        }
    }
    found
}

/// The answer to `ask`, the person's own, of every machine it
/// reaches: of this machine's reader, run by `words`, for the
/// sessions `places` shows on no other machine, and of each machine
/// `places` shows one on, through `links`, both at once and merged
/// in the order asked under the one bound on an answer's text
/// ([`Ask::answered`]).
pub(in crate::node) async fn answer(
    words: &[String],
    ask: &Ask,
    places: &HashMap<String, String>,
    links: (&Asks, &Arc<Asking>, &Untold),
) -> Map<String, Value> {
    let here = |id: &str| !places.contains_key(id);
    let (said, mut afar) = tokio::join!(said_here(words, ask, here), asked(ask, places, links));
    let said = said.as_ref().map_err(|unread| *unread);
    ask.answered(|id| {
        if here(id) {
            ask.here(said, id)
        } else {
            afar.remove(id).unwrap_or(Err(Unread::Unanswered))
        }
    })
}
