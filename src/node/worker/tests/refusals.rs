//! The worker socket's refusals that end by what works, whole, as
//! the tests of each ask hold them. They are written out here and
//! never read from the code, so a word changed there fails a test.

/// What a process that no hold of the node runs is refused with,
/// where what it asked needs its hold.
pub(in crate::node::worker) const IN_NO_HOLD: &str = "this process runs in no hold here: what it asked is answered only to a program a hold of \
     this node runs, so no call for it works from where this process stands; nothing here is \
     the person's to do by hand: tell your orchestrator, as a finding, naming what was asked";

/// How the refusal of the realm to a hold in the strict fence ends,
/// on a node of the realm `work`, which every node these cases ask
/// serves.
pub(super) const READS_ITS_CELLS: &str = "`mycelium --realm work cells --all` reads those cells, \
                                          every one, and the fence is why no ask reads more: \
                                          none lifts it";

/// How the refusal of a quest the node's index doesn't hold ends, on
/// such a node.
pub(super) const LISTS_ITS_QUESTS: &str =
    "`mycelium --realm work hyphae list` lists those it holds, a page at a time";

/// What a quest the node's index doesn't hold is refused with.
pub(super) const NO_QUEST: &str = "this node's index holds no such quest: `mycelium --realm work \
                                   hyphae list` lists those it holds, a page at a time";
