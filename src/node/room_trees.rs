//! A start a room takes in a repository's own checkout there, seated in a
//! work tree of it cut first. A strict session on a room commits only in
//! a tree made before it started, never in the checkout nor in a tree it
//! cuts itself (ACZWX5's two lanes on room 16, 2 December), so the node
//! that places the start cuts the tree there, as the worker, and seats the
//! start in it (85PKB2 and WCJQSG, 2 December). One road serves every
//! start placed on a room, a launcher's sprout and a quest's spawn alike.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::sync::mpsc;

use super::Shared;
use crate::placement::{Need, Work};
use crate::store::Store;
use crate::wire::{By, Ran, Run, Start};

/// Where a room keeps its checkouts, one for each repository, by its name.
const CHECKOUTS: &str = "/world/src";

/// Where a room keeps its work trees.
const TREES: &str = "/world/trees";

/// The longest name a tree takes from its start, in characters.
const NAME_LONGEST: usize = 60;

/// How long a cut may take before the start goes on in the checkout: a
/// worktree of a checkout already there is written in a second or two.
const CUT_WITHIN: Duration = Duration::from_secs(120);

/// What the cut runs there, with the checkout, the tree and the branch as
/// its arguments: nothing where the tree is already there, as a start
/// asked again under its name finds its own; a tree of the branch where
/// the branch outlived its tree; else a new branch from the checkout's
/// `origin/main`, tracking nothing, since a room's checkout config can't
/// be written.
const CUT: &str = r#"[ -d "$2" ] && exit 0
if git -C "$1" rev-parse -q --verify "refs/heads/$3" >/dev/null; then
  exec git -C "$1" worktree add "$2" "$3"
fi
exec git -C "$1" worktree add --no-track -b "$3" "$2" origin/main"#;

/// A work tree to cut on a room for one start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cut {
    /// The repository's checkout there.
    pub(super) checkout: PathBuf,
    /// The tree the start is seated in.
    pub(super) tree: PathBuf,
    /// The branch the tree holds.
    pub(super) branch: String,
}

impl Cut {
    /// The tree for a start seated in `folder` and asked under `name`,
    /// `minted` naming it where the start has none: only where the folder
    /// is exactly a repository's checkout, `/world/src/REPO`. A start in
    /// any other folder, one in `/world/trees` among them, is seated as it
    /// asked.
    pub(super) fn of(
        folder: Option<&Path>,
        name: Option<&str>,
        minted: impl FnOnce() -> String,
    ) -> Option<Self> {
        let repo = folder?.strip_prefix(CHECKOUTS).ok()?.to_str()?;
        if !plain(repo) {
            return None;
        }
        let name = name.map(cleaned).filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| cleaned(&minted()));
        Some(Self {
            checkout: Path::new(CHECKOUTS).join(repo),
            tree: Path::new(TREES).join(format!("{repo}-{name}")),
            branch: format!("room/{name}"),
        })
    }

    /// The command that cuts it.
    pub(super) fn command(&self) -> Vec<String> {
        let path = |path: &Path| path.to_string_lossy().into_owned();
        vec![
            "sh".to_owned(),
            "-c".to_owned(),
            CUT.to_owned(),
            "cut".to_owned(),
            path(&self.checkout),
            path(&self.tree),
            self.branch.clone(),
        ]
    }
}

/// Whether `repo` is one checkout's name: a single plain step, never one
/// opening with `.` or `-`, so it can't climb out of the checkouts or
/// read as a flag.
fn plain(repo: &str) -> bool {
    !repo.is_empty()
        && !repo.starts_with(['.', '-'])
        && repo
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// `name` as a tree's and a branch's: lower case, each run of anything
/// but a letter or a digit one `-`, none at either end, and at most
/// [`NAME_LONGEST`] characters.
fn cleaned(name: &str) -> String {
    let mut cleaned = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_alphanumeric() {
            cleaned.push(c);
        } else if !cleaned.is_empty() && !cleaned.ends_with('-') {
            cleaned.push('-');
        }
    }
    cleaned.truncate(NAME_LONGEST);
    cleaned.trim_end_matches('-').to_owned()
}

impl<S: Store> Shared<S> {
    /// Seats `asked`, bound for `machine`, in a tree cut there first,
    /// where `machine` is a room and `asked` starts in a repository's own
    /// checkout ([`Cut::of`]). A reopening or a carry is seated as it
    /// asked, since its session's records are kept by its folder. Where
    /// the cut fails, the start goes on in the checkout as before, the
    /// node's log saying why.
    pub(super) async fn seated_on_room(&self, machine: &str, asked: &mut Start) {
        let reopens = !crate::hold::turn::sessions_named(&asked.command).is_empty();
        if reopens || asked.carries || !self.store.is_worker(machine) {
            return;
        }
        let minted = || format!("{:x}", jiff::Timestamp::now().as_millisecond());
        let Some(cut) = Cut::of(asked.folder.as_deref(), asked.once.as_deref(), minted) else {
            return;
        };
        match self.cut_on(machine, &cut).await {
            Ok(()) => {
                said!(
                    "a start on {machine} in {} is seated in its tree {}",
                    cut.checkout.display(),
                    cut.tree.display()
                );
                asked.folder = Some(cut.tree);
            }
            Err(why) => said!(
                "a start on {machine} stays in {}, as its tree couldn't be cut: {}",
                cut.checkout.display(),
                why.escape_debug()
            ),
        }
    }

    /// Cuts `cut` on `machine` as the worker, as the person's run sent to
    /// a room is run there, answering once it ends.
    async fn cut_on(&self, machine: &str, cut: &Cut) -> Result<(), String> {
        let run = Run {
            work: Work {
                needs: vec![Need::Machine(machine.to_owned())],
                prefers: Vec::new(),
                tolerates: Vec::new(),
                may_wait: false,
                lasts: None,
                fence: None,
            },
            folder: Some(PathBuf::from(CHECKOUTS)),
            command: cut.command(),
            by: Some(By::Agent(crate::declared::Kind::Fence)),
            from: None,
            asked_by: Some(By::Person),
            quest: None,
        };
        let mut said = self.asks.run(machine, run).await?;
        tokio::time::timeout(CUT_WITHIN, ended(&mut said))
            .await
            .unwrap_or_else(|_| Err(format!("it took over {}s", CUT_WITHIN.as_secs())))
    }
}

/// How a run that `said` ended: well only where it exited 0, else with
/// the last line it wrote to its standard error.
async fn ended(said: &mut mpsc::Receiver<Ran>) -> Result<(), String> {
    let mut last = String::new();
    while let Some(ran) = said.recv().await {
        match ran {
            Ran::Out(_) => {}
            Ran::Err(piece) => {
                let bytes = crate::run::bytes(&piece).unwrap_or_default();
                let text = String::from_utf8_lossy(&bytes);
                if let Some(line) = text.lines().rev().find(|line| !line.trim().is_empty()) {
                    line.clone_into(&mut last);
                }
            }
            Ran::Exited(0) => return Ok(()),
            Ran::Exited(code) => return Err(format!("it exited {code}: {last}")),
            Ran::Failed(why) => return Err(why),
        }
    }
    Err("its machine said nothing more".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(folder: &str, name: Option<&str>) -> Option<Cut> {
        Cut::of(Some(Path::new(folder)), name, || "minted1".to_owned())
    }

    #[test]
    fn a_start_in_a_checkout_is_seated_in_a_tree_named_for_it() {
        assert_eq!(
            cut("/world/src/core.nix", Some("QEST-20261202-ABC123")),
            Some(Cut {
                checkout: PathBuf::from("/world/src/core.nix"),
                tree: PathBuf::from("/world/trees/core.nix-qest-20261202-abc123"),
                branch: "room/qest-20261202-abc123".to_owned(),
            })
        );
    }

    #[test]
    fn a_start_named_nothing_takes_the_name_minted() {
        let named = cut("/world/src/mycelium/", None).expect("a checkout");
        assert_eq!(named.tree, PathBuf::from("/world/trees/mycelium-minted1"));
        let blank = cut("/world/src/mycelium", Some("--")).expect("a checkout");
        assert_eq!(blank.branch, "room/minted1", "a name with nothing to keep");
    }

    #[test]
    fn a_start_anywhere_else_is_seated_as_it_asked() {
        for folder in [
            "/world/src",
            "/world/src/core.nix/modules",
            "/world/trees/core.nix-a",
            "/world/src/..",
            "/world/src/.hidden",
            "/home/worker/src/core.nix",
            "core.nix",
        ] {
            assert_eq!(cut(folder, Some("a")), None, "{folder}");
        }
        assert_eq!(Cut::of(None, Some("a"), String::new), None, "no folder");
    }

    #[test]
    fn a_name_is_cleaned_and_kept_short() {
        assert_eq!(cleaned("  Fix: the Thing!  "), "fix-the-thing");
        assert_eq!(cleaned(&"a".repeat(80)).len(), NAME_LONGEST);
        assert_eq!(cleaned(&format!("{}-b", "a".repeat(59))), "a".repeat(59));
    }

    #[test]
    fn the_cut_names_its_checkout_tree_and_branch_as_arguments() {
        let command = cut("/world/src/core.nix", Some("x"))
            .expect("a cut")
            .command();
        assert_eq!(command[..2], ["sh", "-c"]);
        assert_eq!(
            command[3..],
            [
                "cut",
                "/world/src/core.nix",
                "/world/trees/core.nix-x",
                "room/x"
            ]
        );
    }
}
