//! The networks a node guards: a machine that reaches one of them is
//! held to a worker's rules, whatever else it says of itself.
//!
//! A machine says what it reaches and never which networks are
//! guarded: that is the word of the node of whoever judges it. A node
//! is started with the networks ([`Guarded::started_with`]) and says
//! them to whoever asks at its own socket
//! ([`crate::wire::Request::Guarded`]); a process that judges apart
//! from its node, as the end of a link and a command do, asks once
//! and keeps what it read, an answer or none, for its life
//! ([`Guarded::asked`]). One no node stands behind holds that none
//! answered ([`Guarded::of_no_node`]). A build that runs has those
//! three makers; a source test holds where each is named, how often
//! the value is built here and which functions this file gives it.
//!
//! A network is guarded where the node said it. One name is guarded
//! besides, whatever a node said or didn't, until every node is
//! started with it ([`Guarded::holds`]): a judge whose node gave no
//! answer holds that name alone, as every judge did before a node
//! could be started with a network.

use crate::wire::{Request, Response};

/// The one network that is guarded whatever a node says, until every
/// node is started with it.
const ALWAYS: &str = "aquifer";

/// Why a node isn't started to guard `networks`, where one of them is
/// named by no letters: no machine reaches a network with no name, so
/// the word would guard nothing and read as though it guarded.
///
/// # Errors
///
/// When one of `networks` is empty, in words that end by the start
/// words that work.
pub fn each_named(networks: &[String]) -> Result<(), String> {
    if networks.iter().all(|network| !network.is_empty()) {
        return Ok(());
    }
    Err(
        "--guards names a network by no letters, and no machine reaches a network with no \
         name, so that word would guard nothing: start the node with a name after each, as \
         `mycelium node --guards NETWORK` does for one, or with no --guards to guard none \
         by its start"
            .to_owned(),
    )
}

/// The networks a node guards, as it was started with them or as it
/// answered an ask for them; or that its node answered none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarded(Said);

/// What a judge has of its node's word.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    /// The networks the node was started with, in the order given.
    Networks(Vec<String>),
    /// The node gave no answer to the ask: it is from before the ask,
    /// refused it, answered something else or answered nothing.
    Nothing,
}

impl Guarded {
    /// What a node guards, started with `networks` in that order, one
    /// it was given again kept once, where it was first given.
    #[must_use]
    pub fn started_with(networks: Vec<String>) -> Self {
        let mut said: Vec<String> = Vec::with_capacity(networks.len());
        for network in networks {
            if !said.contains(&network) {
                said.push(network);
            }
        }
        Self(Said::Networks(said))
    }

    /// What a node guards, by its own answer to the one ask `ask`
    /// puts to it; where it gives none, that it gave none, of which
    /// nothing is said.
    pub fn asked(ask: impl FnOnce(&Request) -> Option<Response>) -> Self {
        match ask(&Request::Guarded {}) {
            Some(Response::Guarded(networks)) => Self(Said::Networks(networks)),
            _ => Self(Said::Nothing),
        }
    }

    /// What a judge that no node stands behind has of one: that none
    /// answered it, as a link run with nothing of a node's is.
    #[must_use]
    pub const fn of_no_node() -> Self {
        Self(Said::Nothing)
    }

    /// The networks the node said, in its order; none where it said
    /// none or gave no answer.
    #[must_use]
    pub fn said(&self) -> &[String] {
        match &self.0 {
            Said::Networks(networks) => networks,
            Said::Nothing => &[],
        }
    }

    /// Whether a machine that reaches `network` is held to a worker's
    /// rules: where the node said that network, and for the one name
    /// whatever the node said or didn't.
    #[must_use]
    pub fn holds(&self, network: &str) -> bool {
        network == ALWAYS
            || match &self.0 {
                Said::Networks(said) => said.iter().any(|one| one == network),
                Said::Nothing => false,
            }
    }

    /// What a node that was started with `networks` guards, for a
    /// test that judges.
    #[cfg(test)]
    pub(crate) fn of(networks: &[&str]) -> Self {
        Self(Said::Networks(
            networks.iter().map(|&one| one.to_owned()).collect(),
        ))
    }
}
