//! A lane begun below its asker's hold on this machine, answered once
//! a session of it is present: the cell that sprouted it is told the
//! address it began, as one that sprouts beside is, and waits no
//! longer than the person's own sprout does. The wait ends nothing
//! and refuses nothing.

use std::time::Duration;

use super::super::super::{SPROUT_PRESENT_WITHIN, Shared, shown_by};
use crate::store::Store;
use crate::wire::Started;

/// How often a lane begun here is looked at for whether its hold
/// still stands, while its asker waits for a session of it
/// ([`present`]).
const STANDS_LOOKED_EVERY: Duration = Duration::from_millis(250);

/// How long a lane begun below its asker's hold is waited on for a
/// session of it to be present ([`present`]): as long as the
/// person's own sprout waits. Under test it is five seconds, since
/// cases that keep a lane's hold standing and say no session of it
/// run on the real clock, and each waits this out.
const PRESENT_WITHIN: Duration = if cfg!(test) {
    Duration::from_secs(5)
} else {
    SPROUT_PRESENT_WITHIN
};

/// `started`, the lane begun below its asker's hold on this machine
/// for the cell at `address`, with the address a session of it is
/// present as, once one is, within the patience the person's own
/// sprout has ([`PRESENT_WITHIN`]): the cell that sprouted it
/// is told whom it began, as one that sprouts beside is
/// ([`super::beside::present`]), and only where the sessions listed show one
/// alone in its hold ([`Shared::its_own`]). Where none is present by
/// then the lane is answered as it began, saying no address, and the
/// log says so: it is never refused for it and nothing is ended,
/// since a lane slow to say itself may live, and whatever read the
/// answer before the address reads it still. A lane nothing of whose
/// hold lies here, or whose program has ended, is answered so at
/// once, since no session of it will be present.
pub(super) async fn present<S: Store>(
    shared: &Shared<S>,
    address: &str,
    mut started: Started,
) -> Started {
    let stands = || {
        let (dir, id) = (shared.held.clone(), started.held.clone());
        // What can't be looked for is taken to stand: the wait is
        // bounded either way.
        tokio::task::spawn_blocking(move || {
            crate::hold::lies(&dir, &id).unwrap_or(true)
                && !crate::hold::outcome::path(&dir, &id).exists()
        })
    };
    let gone = async {
        while stands().await.unwrap_or(false) {
            tokio::time::sleep(STANDS_LOOKED_EVERY).await;
        }
    };
    // A session present is looked at first, so one present as its
    // hold goes is told the same way each time.
    let shown = {
        let of_it = shown_by(&started);
        tokio::select! {
            biased;
            shown = shared.present_within(&of_it, PRESENT_WITHIN) => Ok(shown),
            () = gone => Err(()),
        }
    };
    match shown {
        Ok(Some(shown)) => started.address = shared.its_own(&started, shown),
        Ok(None) => said!(
            "{address} sprouted {} here, and no session of it was present within {} \
             seconds, so it is answered no address: it may yet be",
            started.held,
            PRESENT_WITHIN.as_secs()
        ),
        Err(()) => {}
    }
    started
}
