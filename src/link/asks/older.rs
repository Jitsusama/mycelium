//! What an end is too old to be asked, by what its hello said it
//! carries.

use crate::hold;
use crate::link::membership::Hello;
use crate::link::starts::Asked;
use crate::link::{stands, weigh};

/// What an end that never said it keeps a start as one nobody
/// attends ([`Hello::unattended`]) can't do, as the asker of such a
/// start is told after that end's name: what it would do with the
/// word, what mends it and whose that is, and where such a start is
/// kept so meanwhile, which [`too_old_for`] ends with the name of
/// the machine whose link refused and with who is told.
pub(in crate::link) const KEEPS_NONE_UNATTENDED: &str = "\
    keep a start as one nobody attends: its node would read the start without the word and \
    start a session that asks as an attended one does, so it was asked nothing. What mends it \
    is a build of mycelium there that keeps the word, this one or a later, which is for \
    whoever keeps that machine to bring about; until then such a start is kept so where it \
    names";

/// What the asker of something the end of `other` is too old for
/// ([`cannot_carry`], which says what it `cannot`) is told by the
/// link of the machine `here`. A start nobody attends is refused for
/// the far node's age, which no asker mends: its refusal goes on to
/// name `here`, where such a start is kept so, and ends on who is
/// told ([`crate::acts::TELLS`]).
pub(in crate::link) fn too_old_for(other: &str, here: &str, cannot: &str) -> String {
    let why = format!("{other}'s mycelium is too old to {cannot}");
    if cannot != KEEPS_NONE_UNATTENDED {
        return why;
    }
    let tells = crate::acts::TELLS;
    format!("{why} {here}, or another machine whose mycelium is such a build: {tells}")
}

/// What an end that said `said` in its hello is too old to do of what is
/// `asked`, if it is: it carries only what it said it carries, a take
/// of pi only where it says it takes one, since an older end would end
/// its link at one, a reopening only where its node judges one too, and
/// a run saying who
/// asked it (`asked_by`) only where its node runs that through a shell
/// reading no profile, since an older one drops who asked and runs it as
/// any agent's, through the login shell, and a start or a reopening
/// that says nobody attends its session only where it says its node
/// keeps that word, since an older one starts the session as one
/// somebody attends ([`KEEPS_NONE_UNATTENDED`]).
pub(in crate::link) fn cannot_carry(asked: &Asked, said: &Hello) -> Option<&'static str> {
    let (carries, cannot) = match asked {
        Asked::Start(_) if !said.starts => (false, "start sessions"),
        Asked::Reopen(_) if !(said.starts && said.reopens) => (false, "judge a reopening"),
        Asked::Start(start) | Asked::Reopen(start) => (
            start.unattended.unsaid() || said.unattended,
            KEEPS_NONE_UNATTENDED,
        ),
        Asked::Steer(_) => (said.steers, "carry steers"),
        Asked::Update => (said.updates, "be asked to update"),
        Asked::Stood => (said.stood, "say how its take went"),
        Asked::Stays { .. } => (said.stays, "be asked to stay on the build it runs"),
        Asked::Stops(_) => (said.stops, crate::stop_kept::AN_OLDER_END_CANNOT),
        Asked::StartsOf(_) => (said.starts_of, crate::starts_of::AN_OLDER_END_CANNOT),
        Asked::Unbegun { .. } => (
            said.unbegun,
            "say whether an arrival began no session there",
        ),
        Asked::Weigh { .. } => (said.weighs, weigh::CANNOT),
        Asked::Stands { .. } => (said.stands, stands::CANNOT),
        Asked::Take(take) | Asked::Passed(take) if take.kind == crate::take::Kind::Pi => {
            (said.takes && said.takes_pi, "be asked to take pi")
        }
        Asked::Take(_) | Asked::Passed(_) => (said.takes, "be asked to take a build"),
        Asked::Run(run, _) if run.asked_by.is_some() => (
            said.runs && said.plain_runs,
            "run the person's command without its home's profile and tools",
        ),
        Asked::Run(..) => (said.runs, "run commands"),
        Asked::Lend(..) => (said.lends, "lend model calls"),
        Asked::Entries(..) => (said.entries, "say a session's entries"),
        Asked::Carry { .. } => (said.carries, "carry sessions"),
        Asked::End {
            by: hold::end::Asker::Starter(_),
            ..
        } => (said.ends && said.ends_starts, "end a start for its starter"),
        Asked::End {
            by: hold::end::Asker::Orphaned(_),
            ..
        } => (
            said.ends && said.ends_starts && said.ends_orphans,
            "end a start for its ended starter's orchestrator",
        ),
        Asked::End { .. } => (said.ends, "end held sessions"),
        Asked::Hypha {
            document: Some(name),
            ..
        } if crate::wire::View::named(name).is_some() => {
            (said.hyphae && said.views, "answer a quest's view")
        }
        Asked::Hypha { .. } => (said.hyphae, "answer a quest asked of it"),
        Asked::Senses { .. } => (said.senses, "tell a room what it senses"),
    };
    (!carries).then_some(cannot)
}
