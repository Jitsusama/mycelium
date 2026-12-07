//! One sense's record: how the sense stands, taken or refused, and
//! what its cell was last told of each unit beneath it. A record is
//! told of a change only where its sense takes it, cut to the fields
//! the sense is shown, and is read as its cell reads it or, by a
//! reader only named, as any cell may.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::source::{shown, told_of};
use super::{Kept, MOST_TOLD};
use crate::node::asker::Proof;
use crate::sense::changes::Fields;
use crate::sense::{Event, Refused, Sense, Unit};

/// How a sense stands: taken, as the sense it is, or refused, and why,
/// as its cell reads it and as a reader only named does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stands {
    Taken(Sense),
    Refused(Refused),
}

/// What a cell was told of one unit, last.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Told {
    /// The count it was told at.
    seq: u64,
    /// When, to the second.
    at: String,
    /// The fields that moved, none where it is how the unit stood as
    /// the sense was taken.
    changed: BTreeSet<String>,
    /// What the unit holds, as much as this sense is shown.
    fields: Fields,
}

/// One sense's record: what its cell is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Record {
    /// The cell's address, as its presence says it.
    pub(super) cell: String,
    /// The sense as its cell said it, or nothing where it couldn't be
    /// read as one.
    said: String,
    pub(super) stands: Stands,
    /// Whether the very change it is of is over.
    ended: bool,
    /// The count it last moved at.
    pub(super) seq: u64,
    told: BTreeMap<Unit, Told>,
}

impl Record {
    /// A sense newly taken at `seq`, told how each of `units` beneath
    /// it stands `at` that time.
    pub(super) fn taken(
        cell: &str,
        sense: &Sense,
        units: &BTreeMap<Unit, Kept>,
        seq: u64,
        at: &str,
    ) -> Self {
        let mut record = Self {
            cell: cell.to_owned(),
            said: sense.said().to_owned(),
            stands: Stands::Taken(sense.clone()),
            ended: false,
            seq,
            told: BTreeMap::new(),
        };
        // How a change stands is judged by the sense's terms for what
        // it holds alone: `on` asks what moves, and nothing has.
        let moved: BTreeSet<String> = sense.fields().map(str::to_owned).collect();
        for (unit, kept) in units {
            if !sense.unit().holds(unit) || record.told.len() >= MOST_TOLD {
                continue;
            }
            let stood = Event {
                unit: Some(unit.clone()),
                changed: moved.clone(),
                fields: kept.fields.clone(),
            };
            if sense.takes(&stood) {
                let told = Told {
                    seq,
                    at: at.to_owned(),
                    changed: BTreeSet::new(),
                    fields: told_of(unit, &kept.fields, sense),
                };
                record.told.insert(unit.clone(), told);
            }
            record.ended |= kept.ended && unit == sense.unit();
        }
        record
    }

    /// A sense `refused` at `seq`.
    pub(super) fn refused(cell: &str, refused: &Refused, seq: u64) -> Self {
        Self {
            cell: cell.to_owned(),
            said: String::new(),
            stands: Stands::Refused(refused.clone()),
            ended: false,
            seq,
            told: BTreeMap::new(),
        }
    }

    /// Whether this is a sense taken of `unit`, or of one above it.
    pub(super) fn senses(&self, unit: &Unit) -> bool {
        matches!(&self.stands, Stands::Taken(sense) if sense.unit().holds(unit))
    }

    /// Tells this record of `event`, a change that moved, and whether
    /// it `ends`, where its sense takes it; whether the record moved,
    /// which it then did at `seq`.
    pub(super) fn take(&mut self, event: &Event, ends: bool, at: &str, seq: u64) -> bool {
        let (Stands::Taken(sense), Some(unit)) = (&self.stands, &event.unit) else {
            return false;
        };
        if !sense.unit().holds(unit) {
            return false;
        }
        let mut moved = false;
        // What a cell is told changed is cut to the fields it is shown,
        // so a change of names it isn't shown is no word to it.
        let fields = told_of(unit, &event.fields, sense);
        let changed: BTreeSet<String> = event
            .changed
            .iter()
            .filter(|field| fields.contains_key(*field))
            .cloned()
            .collect();
        if !changed.is_empty() && sense.takes(event) {
            let told = Told {
                seq,
                at: at.to_owned(),
                changed,
                fields,
            };
            self.told.insert(unit.clone(), told);
            if self.told.len() > MOST_TOLD {
                let oldest = self.told.iter().min_by_key(|(_, told)| told.seq);
                if let Some(oldest) = oldest.map(|(unit, _)| unit.clone()) {
                    self.told.remove(&oldest);
                }
            }
            moved = true;
        }
        if sense.unit() == unit && self.ended != ends {
            self.ended = ends;
            moved = true;
        }
        if moved {
            self.seq = seq;
        }
        moved
    }

    /// The record as its cell reads it, the sense going by `want`; or,
    /// where `proof` is only a name, as any reader may: a refusal then
    /// says no row of the table its cell alone may read.
    pub(super) fn shown(&self, want: &str, proof: Proof) -> Value {
        let (state, why) = match (&self.stands, self.ended) {
            (Stands::Refused(refused), _) => {
                let named = refused.named.as_ref().filter(|_| proof == Proof::Named);
                ("refused", Some(named.unwrap_or(&refused.why)))
            }
            (Stands::Taken(_), true) => ("ended", None),
            (Stands::Taken(_), false) => ("taken", None),
        };
        let told: Vec<Value> = self
            .told
            .iter()
            .map(|(unit, told)| {
                json!({
                    "unit": unit.to_string(),
                    "seq": told.seq,
                    "at": told.at,
                    "changed": told.changed,
                    "fields": shown(unit, &told.fields),
                })
            })
            .collect();
        json!({
            "cell": self.cell,
            "want": want,
            "said": self.said,
            "state": state,
            "why": why,
            "seq": self.seq,
            "told": told,
        })
    }

    /// What rests of this record, the sense of `session` going by
    /// `want`: the count it moved at, and of each unit it told the
    /// count, when and which fields moved. Whose it is rests as a
    /// digest alone ([`ours`]), so neither a cell's address nor what
    /// it senses is written, and what a unit holds rests once, with
    /// the unit.
    pub(super) fn resting(&self, session: &str, want: &str) -> Value {
        let ours = match &self.stands {
            Stands::Taken(sense) => ours(&self.cell, &[sense.said()]),
            Stands::Refused(refused) => refusal(&self.cell, refused),
        };
        let told: Vec<Value> = self
            .told
            .iter()
            .map(|(unit, told)| {
                json!({
                    "unit": unit.to_string(),
                    "seq": told.seq,
                    "at": told.at,
                    "changed": told.changed,
                })
            })
            .collect();
        json!({"session": session, "want": want, "ours": ours, "seq": self.seq, "told": told})
    }

    /// The record of `sense`, a sense of the cell at `cell`, taken up
    /// again as `rested` says it stood before this node started,
    /// where the node has counted to `count`: at the count it moved
    /// at, told of each unit it was told of that `units` still holds,
    /// at the count and time it was, with what the unit holds now,
    /// which is what it was told but for a field that moved since
    /// that the sense takes no word of. It is told of no unit it
    /// wasn't told of before. None where `rested` is of another cell
    /// or sense, counts past the node, or says of a unit what no
    /// record is told: the sense is then newly taken.
    pub(super) fn taken_again(
        cell: &str,
        sense: &Sense,
        units: &BTreeMap<Unit, Kept>,
        rested: &Value,
        count: u64,
    ) -> Option<Self> {
        let seq = counted(rested, cell, &[sense.said()], count)?;
        let mut told = BTreeMap::new();
        for rested in rested.get("told")?.as_array()?.iter().take(MOST_TOLD + 1) {
            let unit = Unit::parse(rested.get("unit")?.as_str()?).ok()?;
            let at = rested.get("at")?.as_str()?;
            let stamped: jiff::Timestamp = at.parse().ok()?;
            let whole = stamped.subsec_nanosecond() == 0 && stamped.to_string() == at;
            let moved = rested.get("changed")?.as_array()?.iter();
            let changed: Option<BTreeSet<String>> = moved
                .map(|field| field.as_str().map(str::to_owned))
                .collect();
            let one = Told {
                seq: rested
                    .get("seq")?
                    .as_u64()
                    .filter(|at| (1..=seq).contains(at))?,
                at: at.to_owned(),
                changed: changed?,
                fields: Fields::new(),
            };
            if !whole || !sense.unit().holds(&unit) || told.len() >= MOST_TOLD {
                return None;
            }
            // One let go since is told no longer, as nothing says it.
            let Some(kept) = units.get(&unit) else {
                continue;
            };
            let fields = told_of(&unit, &kept.fields, sense);
            if !one.changed.iter().all(|field| fields.contains_key(field)) {
                return None;
            }
            told.insert(unit, Told { fields, ..one });
        }
        Some(Self {
            cell: cell.to_owned(),
            said: sense.said().to_owned(),
            stands: Stands::Taken(sense.clone()),
            ended: units.get(sense.unit()).is_some_and(|kept| kept.ended),
            seq,
            told,
        })
    }

    /// The record of a sense `refused` the cell at `cell`, taken up
    /// again at the count `rested` says it was refused at, where the
    /// node has counted to `count`; none where `rested` is of another
    /// cell or says another refusal.
    pub(super) fn refused_again(
        cell: &str,
        refused: &Refused,
        rested: &Value,
        count: u64,
    ) -> Option<Self> {
        let named = refused.named.as_deref().unwrap_or_default();
        let seq = counted(rested, cell, &[&refused.why, named], count)?;
        Some(Self::refused(cell, refused, seq))
    }
}

/// Whose a record is, as it rests: a digest of its cell's address and
/// each of `said`, the sense as said or why it was refused, each
/// counted so no two tell alike.
fn ours(cell: &str, said: &[&str]) -> String {
    let mut whose = blake3::Hasher::new();
    for part in std::iter::once(&cell).chain(said) {
        whose.update(&(part.len() as u64).to_le_bytes());
        whose.update(part.as_bytes());
    }
    whose.finalize().to_hex().to_string()
}

/// Whose a record of a sense `refused` the cell at `cell` is.
fn refusal(cell: &str, refused: &Refused) -> String {
    let named = refused.named.as_deref().unwrap_or_default();
    ours(cell, &[&refused.why, named])
}

/// The count `rested` says its record moved at, where it is the
/// record of `cell` and `said` and a count this node, at `count`,
/// has reached.
fn counted(rested: &Value, cell: &str, said: &[&str], count: u64) -> Option<u64> {
    let whose = rested.get("ours")?.as_str()?;
    let seq = rested.get("seq")?.as_u64()?;
    (whose == ours(cell, said) && (1..=count).contains(&seq)).then_some(seq)
}
