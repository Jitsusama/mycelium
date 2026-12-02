//! Where a start asked of the cloud in the agent fence may go while no
//! room says which fence it keeps: only to a room `fence-rooms` names
//! ([`crate::made::Book::fence_rooms`]). A room built before rooms kept
//! a new pi's agent fence starts it strict, where it can't commit, and
//! nothing a room says today tells the two builds apart, so whoever proves
//! a room's image names the room there. It is a stand-in for a room's own
//! link saying what it keeps.

use std::collections::BTreeSet;

use crate::declared::{Effect, Taint};
use crate::facts::Machine;
use crate::placement::{Because, FenceKind, KEEPS_NO_FENCE, Miss, Need, Work};

/// Each of `machines` past the first, this one, that `work` may not go to
/// as `named` says: where it is a start of the cloud declaring the agent
/// fence that names no machine, every machine `named` leaves out. None
/// where `named` is unknown, as it is with no file, so placement goes on
/// as it did before the file.
#[must_use]
pub(super) fn refused(
    work: &Work,
    named: Option<&BTreeSet<String>>,
    machines: &[Machine],
) -> Vec<Miss> {
    let Some(named) = named else {
        return Vec::new();
    };
    let fenced = work
        .fence
        .is_some_and(|fence| fence.kind == FenceKind::Fence);
    let pinned =
        (work.needs.iter().chain(&work.prefers)).any(|need| matches!(need, Need::Machine(_)));
    if !fenced || pinned || !work.needs.contains(&Need::Cloud) {
        return Vec::new();
    }
    machines
        .iter()
        .skip(1)
        .filter(|machine| !named.contains(&machine.name))
        .map(|machine| Miss {
            machine: machine.name.clone(),
            because: vec![Because::Refuses(Taint {
                key: KEEPS_NO_FENCE.to_owned(),
                effect: Effect::Never,
                why: format!(
                    "{} isn't named in fence-rooms as a room that keeps the agent fence",
                    machine.name
                ),
            })],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::{DeclaredFence, FenceFrom};

    fn fenced_for_the_cloud() -> Work {
        Work {
            needs: vec![Need::Cloud],
            prefers: Vec::new(),
            tolerates: Vec::new(),
            may_wait: false,
            lasts: None,
            fence: Some(DeclaredFence {
                kind: FenceKind::Fence,
                from: FenceFrom::Spawn,
            }),
        }
    }

    fn realm() -> Vec<Machine> {
        ["harbour", "skiff", "tern"]
            .map(|name| crate::placement::tests::machine(name, "linux", 32, &[]))
            .into()
    }

    fn names(misses: &[Miss]) -> Vec<&str> {
        misses.iter().map(|miss| miss.machine.as_str()).collect()
    }

    #[test]
    fn a_fenced_start_of_the_cloud_goes_only_to_a_room_named() {
        let named = BTreeSet::from(["tern".to_owned()]);
        let refused = refused(&fenced_for_the_cloud(), Some(&named), &realm());
        assert_eq!(names(&refused), ["skiff"], "the room not named is refused");
        let Because::Refuses(taint) = &refused[0].because[0] else {
            panic!("refused by a taint: {refused:?}");
        };
        assert_eq!(taint.key, KEEPS_NO_FENCE, "by its own key");
        assert_eq!(taint.effect, Effect::Never, "outright");
    }

    #[test]
    fn no_file_places_as_before() {
        assert!(
            refused(&fenced_for_the_cloud(), None, &realm()).is_empty(),
            "with no file nothing is refused"
        );
    }

    #[test]
    fn an_empty_file_refuses_every_other_machine() {
        let refused = refused(&fenced_for_the_cloud(), Some(&BTreeSet::new()), &realm());
        assert_eq!(
            names(&refused),
            ["skiff", "tern"],
            "this machine is never refused"
        );
    }

    #[test]
    fn a_pinned_strict_or_home_start_is_placed_as_before() {
        let named = BTreeSet::new();
        let mut pinned = fenced_for_the_cloud();
        pinned.needs.push(Need::Machine("skiff".to_owned()));
        let mut preferring = fenced_for_the_cloud();
        preferring.prefers.push(Need::Machine("skiff".to_owned()));
        let mut strict = fenced_for_the_cloud();
        strict.fence = Some(DeclaredFence {
            kind: FenceKind::Strict,
            from: FenceFrom::Spawn,
        });
        let mut home = fenced_for_the_cloud();
        home.needs.clear();
        for work in [pinned, preferring, strict, home] {
            assert!(
                refused(&work, Some(&named), &realm()).is_empty(),
                "{work:?} is placed as before"
            );
        }
    }
}
