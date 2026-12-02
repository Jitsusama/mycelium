//! The taints file `--vias-taints` names: the machines it keeps work
//! off, read by the node's one reader of it apart from every look at the
//! machines, and what is held of it between its reads, so a write caught
//! part-way, a slip of its mode or a file taken away sends no work where
//! it said not to.
//!
//! Long because its cases, two thirds of it, each walk one file through
//! the reads a lift counts, and a case split from the reading they prove
//! would reach into what is held from elsewhere.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use notify::EventKindMask;

use crate::declared::{Effect, Taint};
use crate::facts;

/// Each machine the taints file names, by the name it says hello with,
/// and the taints the file gives it; under [`EVERY_MACHINE`], those
/// given every machine.
pub type Tainted = BTreeMap<String, Vec<Taint>>;

/// What [`Tainted`] names every machine by: no name, which no line of
/// the file can give a machine.
const EVERY_MACHINE: &str = "";

/// The taint every machine is given while the taints file has never been
/// read, so a node can't tell which machines it keeps work off.
const UNREAD: &str = "taints-unread";

/// The file `--vias-taints` names, if any, and what is held of it.
pub(super) struct Taints {
    file: Option<PathBuf>,
    /// The accounts besides root and the node's own that may own a
    /// folder above it (`kept_above`).
    owners: Vec<u32>,
    /// Held across each read and its fold, so reads fold in the order
    /// they were made whoever takes them, while every look takes what is
    /// held without waiting on one.
    reading: Mutex<()>,
    held: Mutex<Held>,
    /// How many reads were folded into what is held, told as each is.
    reads: tokio::sync::watch::Sender<u64>,
}

/// What is held of the taints file between its reads.
#[derive(Default)]
struct Held {
    /// What the journal was last told of the file not being read, or not
    /// being there, if it was.
    unread: Option<String>,
    /// The taints held now, from the file's reads that could be taken.
    last: Tainted,
    /// Each taint held, by machine and key, that the last read taken
    /// didn't give.
    lacked: BTreeSet<(String, String)>,
    /// Whether a read of the file was ever taken.
    taken: bool,
}

/// What the taints file says, `said`, as each machine it names and its
/// taints: a line `MACHINE KEY WHY` each, WHY optional, which keeps work
/// off MACHINE unless it tolerates KEY. Each refuses outright (`never`),
/// since the file only narrows where work goes; it can't widen it. Blank
/// lines and lines starting `#` are passed over, as is a line naming a
/// machine alone.
#[must_use]
pub fn taints_said(said: &str) -> Tainted {
    let mut tainted = Tainted::new();
    let lines = said.lines().map(str::trim);
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let Some((machine, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let rest = rest.trim_start();
        let (key, why) = rest
            .split_once(char::is_whitespace)
            .map_or((rest, ""), |(key, why)| (key, why.trim()));
        let why = if why.is_empty() {
            "the taints file names it"
        } else {
            why
        };
        tainted.entry(machine.to_owned()).or_default().push(Taint {
            key: key.to_owned(),
            effect: Effect::Never,
            why: why.to_owned(),
        });
    }
    tainted
}

/// The most links followed from a taints file to what it names, as the
/// kernel follows no more.
const LINKS_FOLLOWED: usize = 40;

/// Refuses a taints file below a folder a user other than the node's,
/// root or one of `owners` owns, or one its group or anyone may write
/// but for a sticky one, each folder judged as the file is given and as
/// its folder resolves: whoever could write such a folder could swap
/// what is below it for a file of their own, as SSH holds the folders
/// above its keys. A file that is a link is held, link by link, to the
/// same for every folder it passes through, and each link to having been
/// made by one of those users, as anyone may make one in a sticky folder.
fn kept_above(file: &Path, owners: &[u32]) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt as _;
    let mut at = std::path::absolute(file).map_err(|error| format!("its path: {error}"))?;
    let me = rustix::process::getuid().as_raw();
    let trusted = |uid: u32| [0, me].contains(&uid) || owners.contains(&uid);
    for _ in 0..LINKS_FOLLOWED {
        kept_above_one(&at, &trusted)?;
        let Ok(about) = std::fs::symlink_metadata(&at) else {
            return Ok(());
        };
        if !about.file_type().is_symlink() {
            return Ok(());
        }
        if !trusted(about.uid()) {
            return Err(format!("another user made {}, a link to it", at.display()));
        }
        let to = std::fs::read_link(&at)
            .map_err(|error| format!("its link {}: {error}", at.display()))?;
        // A relative link names a path from its own folder.
        at = match at.parent() {
            Some(folder) => folder.join(to),
            None => to,
        };
    }
    Err(format!(
        "it passes through more than {LINKS_FOLLOWED} links"
    ))
}

/// Refuses `at` below a folder no `trusted` user owns, or one its group
/// or anyone may write but for a sticky one, as [`kept_above`] says.
fn kept_above_one(at: &Path, trusted: &impl Fn(u32) -> bool) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt as _;
    let resolved = at
        .parent()
        .map(std::fs::canonicalize)
        .transpose()
        .map_err(|error| format!("its folder: {error}"))?;
    let folders = at.ancestors().skip(1);
    for folder in folders.chain(resolved.iter().flat_map(|folder| folder.ancestors())) {
        let about = std::fs::metadata(folder)
            .map_err(|error| format!("its folder {}: {error}", folder.display()))?;
        if !trusted(about.uid()) {
            return Err(format!(
                "another user owns {}, a folder above it",
                folder.display()
            ));
        }
        if about.mode() & 0o022 != 0 && about.mode() & 0o1000 == 0 {
            return Err(format!(
                "its group or anyone may write {}, a folder above it",
                folder.display()
            ));
        }
    }
    Ok(())
}

/// What is held once a read of the taints file gives `said`: each taint
/// it gives, and each `held` it doesn't but the read before did, since
/// one read may catch a write part-way. `lacked` comes in as the taints
/// the read before didn't give, and leaves as those this one didn't and
/// still holds. The hold kept while the file was never read isn't kept,
/// as this read is taken.
fn lifted(held: Tainted, said: Tainted, lacked: &mut BTreeSet<(String, String)>) -> Tainted {
    let lacked_before = std::mem::take(lacked);
    let mut holding = said;
    for (machine, taints) in held {
        if machine == EVERY_MACHINE {
            continue;
        }
        for taint in taints {
            let given = holding
                .get(&machine)
                .is_some_and(|given| given.iter().any(|one| one.key == taint.key));
            let which = (machine.clone(), taint.key.clone());
            if given || lacked_before.contains(&which) {
                continue;
            }
            lacked.insert(which);
            holding.entry(machine.clone()).or_default().push(taint);
        }
    }
    holding
}

/// Gives `machine` each taint `tainted` names it with, beside its own,
/// but for one it already refuses outright by the same key. One that
/// said nothing of itself is held out of reach instead, kept from all
/// work while the file names it: a carry reads a room that says
/// something as the person's own, so a word given it would widen where
/// sessions go.
pub fn taint(machine: &mut facts::Machine, tainted: &Tainted) {
    let (named, every) = (tainted.get(&machine.name), tainted.get(EVERY_MACHINE));
    if named.is_none() && every.is_none() {
        return;
    }
    let Some(declared) = machine.declared.as_mut() else {
        machine.state = facts::Readiness::Unreachable;
        return;
    };
    for taint in named.into_iter().chain(every).flatten() {
        let refused = |one: &Taint| one.key == taint.key && one.effect == Effect::Never;
        if !declared.taints.iter().any(refused) {
            declared.taints.push(taint.clone());
        }
    }
}

impl Taints {
    /// What is held of `file`, before any read of it: where one is named,
    /// work kept off every other machine till a read is taken.
    /// A file named by a relative path is named from where the node
    /// starts, so its folder can be watched.
    pub(super) fn at(file: Option<PathBuf>, owners: Vec<u32>) -> Self {
        let mut held = Held::default();
        if file.is_some() {
            held.last = unread_hold("hasn't been read yet");
        }
        let file = file.map(|file| std::path::absolute(&file).unwrap_or(file));
        Self {
            file,
            owners,
            reading: Mutex::new(()),
            held: Mutex::new(held),
            reads: tokio::sync::watch::Sender::new(0),
        }
    }

    /// How many reads were folded into what is held, as each is.
    #[cfg(test)]
    pub(super) fn reads(&self) -> tokio::sync::watch::Receiver<u64> {
        self.reads.subscribe()
    }

    /// Why no machine may be made now, where the file has never been read
    /// ([`Taints::held`]), so asking moves no taint nearer its lift.
    pub(super) fn makes_nothing(&self) -> Option<String> {
        let tainted = self.held();
        let every = tainted.get(EVERY_MACHINE)?;
        let unread = every.iter().find(|taint| taint.key == UNREAD)?;
        Some(format!("no machine is made while {}", unread.why))
    }

    /// The file named, if any, for its reader to watch.
    pub(super) fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// What is held of the file now, as the last read folded left it,
    /// for every look at the machines, so none of them waits on the file
    /// or takes a read that lifts a taint. Before the first read, that is
    /// every other machine held.
    pub(super) fn held(&self) -> Tainted {
        if self.file.is_none() {
            return Tainted::new();
        }
        self.lock().last.clone()
    }

    /// What the file says now ([`taints_said`]), for the node's one
    /// reader of it alone, so no look at the machines waits on the file
    /// and reads are folded one at a time, in the order they were made;
    /// nothing where none is given. What a read adds holds at once, but a
    /// taint lifts only once two reads running don't give it, whatever
    /// else changed, as the links file's lines go, since a read may catch
    /// a write part-way (`lifted`). Writing the file empty is how its
    /// taints are lifted: a file not there is never read as saying
    /// nothing, so taking it away, or a path given wrong, lifts nothing.
    /// One not there, that can't be read, or that is refused as the links
    /// file is or below a folder others may write (`kept_above`), keeps
    /// what was held, so a slip sends no work where it said not to;
    /// before any read could be taken, it keeps work off every other
    /// machine, a hold the first read taken ends. Each change in that is
    /// said in the node's journal once. A file only narrows where work
    /// goes, but one others may write could keep work off every machine,
    /// so it is held to the same owners.
    pub(super) fn read(&self) -> Tainted {
        let Some(file) = &self.file else {
            return Tainted::new();
        };
        // A read that panicked folded nothing, so the next may begin.
        let reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        let read = found(file, &self.owners);
        let mut held = self.lock();
        let unread = match &read {
            Err(why) if held.taken => {
                Some(format!("can't be read, so what it said last stands: {why}"))
            }
            Err(why) => Some(format!(
                "can't be read, so no work goes to another machine, and none is made, \
                 till it can: {why}"
            )),
            Ok(_) => None,
        };
        if held.unread != unread {
            match &unread {
                Some(why) => said!("the taints file {} {why}", file.display()),
                None => said!("the taints file {} is read", file.display()),
            }
            held.unread = unread;
        }
        match read {
            Ok(said) => {
                let last = std::mem::take(&mut held.last);
                let mut lacked = std::mem::take(&mut held.lacked);
                held.last = lifted(last, taints_said(&said), &mut lacked);
                held.lacked = lacked;
                held.taken = true;
            }
            Err(why) if !held.taken => {
                held.last = unread_hold(&format!("can't be read: {why}"));
            }
            Err(_) => {}
        }
        let last = held.last.clone();
        drop(held);
        drop(reading);
        self.reads.send_modify(|reads| *reads += 1);
        last
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        // A panic while holding the lock leaves what was held as it was
        // before the read that panicked, so carrying on with it is sound.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What one read of `file` says, or why it can't be taken: below a
/// folder others may write (`kept_above`), not there, or refused as the
/// links file is. A link pointing nowhere is read, and refused as a file
/// that can't be.
fn found(file: &Path, owners: &[u32]) -> Result<String, String> {
    kept_above(file, owners)?;
    if matches!(
        std::fs::symlink_metadata(file),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    ) {
        return Err("it isn't there: write it, empty to keep work off no machine".to_owned());
    }
    crate::link::discovery::read(file)
}

/// What the taints file's reader hears in its folder: the file made,
/// removed, renamed, its mode changed or, on Linux, a writer closing it.
/// Linux hears no write part-way, so a file written in place line by line
/// is read once its writer is done, not twice running before; elsewhere,
/// with no close to hear, each write is.
pub const HEARD: EventKindMask = EventKindMask::CREATE
    .union(EventKindMask::REMOVE)
    .union(EventKindMask::MODIFY_NAME)
    .union(EventKindMask::MODIFY_META)
    .union(if cfg!(target_os = "linux") {
        EventKindMask::ACCESS_CLOSE
    } else {
        EventKindMask::MODIFY_DATA
    });

/// Whether `event`, heard in the folder of the taints file `file`, is
/// one its reader reads the file again for: one naming the file or the
/// folder itself, whose mode a fix may change, but for a write part-way
/// on Linux ([`HEARD`]), or one saying what was missed. A path is matched
/// as given and by its folder's real place, since a Mac's events name the
/// real one, /private/var for /var.
#[must_use]
pub fn names_it(event: &notify::Result<notify::Event>, file: &Path) -> bool {
    use notify::event::{EventKind, ModifyKind};
    let Ok(event) = event else {
        return true;
    };
    if event.need_rescan() {
        return true;
    }
    let part_way = matches!(event.kind, EventKind::Modify(ModifyKind::Data(_)));
    if part_way && cfg!(target_os = "linux") {
        return false;
    }
    let folder = file.parent();
    if event
        .paths
        .iter()
        .any(|path| path == file || Some(path.as_path()) == folder)
    {
        return true;
    }
    // The file may be gone, so only its folder is resolved.
    let Some(real) = folder.and_then(|folder| std::fs::canonicalize(folder).ok()) else {
        return false;
    };
    event.paths.iter().any(|path| {
        *path == real
            || (path.file_name() == file.file_name()
                && path
                    .parent()
                    .is_some_and(|its| std::fs::canonicalize(its).ok().as_ref() == Some(&real)))
    })
}

/// The hold kept on every machine while no read of the taints file has
/// been taken, saying `why`.
fn unread_hold(why: &str) -> Tainted {
    let unread = Taint {
        key: UNREAD.to_owned(),
        effect: Effect::Never,
        why: format!("the taints file {why}"),
    };
    Tainted::from([(EVERY_MACHINE.to_owned(), vec![unread])])
}

#[cfg(test)]
mod tests {
    use super::super::{Demand, Given, said_nothing};
    use super::*;
    use crate::declared::Declared;

    /// The account a build's sandbox shows root as, which owns the
    /// folders above a test's own there.
    const SANDBOX: [u32; 1] = [65534];

    fn heard(name: &str) -> facts::Machine {
        facts::measure(name, &facts::Sources::nowhere())
    }

    /// `name`, heard saying something of itself, if only that it
    /// declares nothing in particular.
    fn declaring(name: &str) -> facts::Machine {
        facts::Machine {
            declared: Some(said_nothing()),
            ..heard(name)
        }
    }

    #[test]
    fn the_taints_file_keeps_work_off_each_machine_it_names() {
        let tainted = taints_said(
            "# shown list\n\nwren unshown not yet on the shown list\n\
             osprey  unshown\nosprey proof\nkestrel\n",
        );
        let mut wren = declaring("wren");
        taint(&mut wren, &tainted);
        let mut skiff = heard("skiff");
        taint(&mut skiff, &tainted);
        let mut osprey = declaring("osprey");
        taint(&mut osprey, &tainted);
        taint(&mut osprey, &tainted);

        let taints = |machine: &facts::Machine| {
            machine
                .declared
                .as_ref()
                .map(|declared| declared.taints.clone())
        };
        assert_eq!(
            taints(&wren),
            Some(vec![Taint {
                key: "unshown".to_owned(),
                effect: Effect::Never,
                why: "not yet on the shown list".to_owned(),
            }]),
            "a machine named refuses work that doesn't tolerate the key, for the reason given"
        );
        assert_eq!(taints(&skiff), None, "one not named is left as it said");
        let keys: Vec<_> = taints(&osprey)
            .unwrap_or_default()
            .into_iter()
            .map(|taint| (taint.key, taint.effect, taint.why))
            .collect();
        let named = |key: &str| {
            (
                key.to_owned(),
                Effect::Never,
                "the taints file names it".to_owned(),
            )
        };
        assert_eq!(
            keys,
            [named("unshown"), named("proof")],
            "each line its own taint, given once however often it is marked"
        );
        assert!(
            !tainted.contains_key("kestrel"),
            "a machine named alone gives nothing"
        );
    }

    #[test]
    fn a_taint_the_machine_only_prefers_not_is_narrowed_to_never() {
        let tainted = taints_said("wren unshown\n");
        let mut wren = heard("wren");
        wren.declared = Some(Declared {
            taints: vec![Taint {
                key: "unshown".to_owned(),
                effect: Effect::PreferNot,
                why: "its own".to_owned(),
            }],
            ..said_nothing()
        });
        taint(&mut wren, &tainted);

        let effects: Vec<_> = wren
            .declared
            .iter()
            .flat_map(|declared| declared.taints.iter().map(|taint| taint.effect))
            .collect();
        assert_eq!(effects, [Effect::PreferNot, Effect::Never]);
    }

    // A taint rides on what a machine says of itself, and a carry reads a
    // room that says something as the person's own, so giving one that
    // said nothing a word to carry it widened where sessions went.
    #[test]
    fn a_machine_that_said_nothing_and_is_tainted_is_kept_from_all_work() {
        let tainted = taints_said("wren unshown\n");
        let mut wren = heard("wren");
        wren.state = facts::Readiness::Ready;
        taint(&mut wren, &tainted);

        assert!(wren.declared.is_none(), "it is given no word it didn't say");
        assert_eq!(
            wren.state,
            facts::Readiness::Unreachable,
            "so it takes no work at all while the file names it"
        );
    }

    /// The one taint `tainted` holds on every machine, as it does while
    /// the file has never been read, if it holds it.
    fn every_machine(tainted: &Tainted) -> Option<String> {
        let every = tainted.get(EVERY_MACHINE)?;
        every
            .iter()
            .find(|taint| taint.key == UNREAD)
            .map(|taint| taint.why.clone())
    }

    // A file not there at the first read was read as saying nothing, so a
    // node started before the file was written, or with a path given
    // wrong, kept no machine from work and lifted nothing it could see.
    #[test]
    fn a_node_reads_its_taints_file_at_each_read_and_refuses_one_others_may_write() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("vias-taints");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        let why = every_machine(&demand.tainted()).expect("every machine is held");
        assert!(
            why.contains("isn't there") && why.contains("write it"),
            "a file not there is never read as saying nothing, and says how to lift: {why}"
        );
        assert!(
            demand.makes_nothing().is_some(),
            "so no machine is made till it is written"
        );

        std::fs::write(&file, "wren unshown\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        assert_eq!(
            demand.tainted().keys().collect::<Vec<_>>(),
            ["wren"],
            "what it says once written"
        );

        // Refused, as anyone may write it, and emptied meanwhile: what
        // it said last stands, so a slip of its mode or a write under way
        // sends no work to the machines it keeps work off.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666)).expect("set");
        std::fs::write(&file, "").expect("emptied");
        for _ in 0..2 {
            assert_eq!(
                demand.tainted().keys().collect::<Vec<_>>(),
                ["wren"],
                "a file anyone may write is refused, keeping what is held, read as often"
            );
        }
        // Read again, it says nothing, which may be a write caught
        // part-way: what it lacks holds until a second read lacks it too.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        assert_eq!(
            demand.tainted().keys().collect::<Vec<_>>(),
            ["wren"],
            "lacking it at one read, what it lifts waits"
        );
        assert!(
            demand.tainted().is_empty(),
            "lacking it two reads running, it says nothing"
        );
        std::fs::write(&file, "wren unshown\n").expect("written");
        assert!(!demand.tainted().is_empty(), "what it adds holds at once");
        std::fs::remove_file(&file).expect("removed");
        for _ in 0..2 {
            assert!(
                !demand.tainted().is_empty(),
                "taken away once read, it keeps what it gave, read as often"
            );
        }
        assert!(
            Demand::of(Given::default(), "work").tainted().is_empty(),
            "and a node given none has none"
        );
    }

    // What a refused file said last is nothing at a node's first read, so
    // a slip of its mode as the node starts sent work everywhere it said
    // not to.
    #[test]
    fn a_taints_file_refused_at_its_first_read_keeps_work_off_every_machine() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("vias-taints");
        std::fs::write(&file, "wren unshown\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666)).expect("set");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        let refused = |demand: &Demand| {
            let mut osprey = heard("osprey");
            osprey.declared = Some(said_nothing());
            taint(&mut osprey, &demand.tainted());
            osprey
                .declared
                .iter()
                .flat_map(|declared| declared.taints.iter())
                .any(|taint| taint.effect == Effect::Never)
        };

        assert!(
            refused(&demand),
            "no machine takes work while it can't be read"
        );
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        assert!(
            !refused(&demand),
            "read at last, only what it names is held, as it said nothing to lift"
        );
        assert_eq!(
            demand.tainted().keys().collect::<Vec<_>>(),
            ["wren"],
            "and what it names is"
        );
    }

    // A taints file a tool writes afresh at each read, as with a header
    // saying when, was never read the same twice, so no taint ever lifted.
    #[test]
    fn a_taint_lifts_once_two_reads_running_lack_it_whatever_else_changed() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("vias-taints");
        std::fs::write(&file, "# at 1\nwren unshown\nskiff unshown\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        let held = || demand.tainted().into_keys().collect::<Vec<_>>();
        assert_eq!(held(), ["skiff", "wren"]);

        std::fs::write(&file, "# at 2\nskiff unshown\n").expect("written");
        assert_eq!(
            held(),
            ["skiff", "wren"],
            "lacking it at one read only, it may be a write caught part-way"
        );
        std::fs::write(&file, "# at 3\nwren unshown\nskiff unshown\n").expect("written");
        assert_eq!(held(), ["skiff", "wren"]);
        std::fs::write(&file, "# at 4\nskiff unshown\n").expect("written");
        assert_eq!(
            held(),
            ["skiff", "wren"],
            "given again between, it starts over"
        );
        std::fs::write(&file, "# at 5\nskiff unshown\n").expect("written");
        assert_eq!(
            held(),
            ["skiff"],
            "lacking it two reads running, it lifts, though the rest changed"
        );
    }

    // A machine kept by two taints, read as the file was cut between
    // them, lost the second at once had a taint been judged by machine.
    #[test]
    fn a_taint_lifts_by_its_machine_and_key() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("vias-taints");
        std::fs::write(&file, "osprey unshown\nosprey proof\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        let keys = || {
            let mut keys: Vec<String> = demand
                .tainted()
                .remove("osprey")
                .unwrap_or_default()
                .into_iter()
                .map(|taint| taint.key)
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(keys(), ["proof", "unshown"]);

        std::fs::write(&file, "osprey proof\n").expect("written");
        assert_eq!(keys(), ["proof", "unshown"], "one read lacks unshown");
        std::fs::write(&file, "osprey unshown\n").expect("written");
        assert_eq!(
            keys(),
            ["proof", "unshown"],
            "the next lacks proof, not unshown, so neither has lacked two"
        );
        assert_eq!(
            keys(),
            ["unshown"],
            "proof lacking two reads running lifts, and unshown stays"
        );
    }

    // Every placement read the file on the ask's own thread, so one on a
    // stalled disk stalled the node, and each ask took one of the two
    // reads a lift counts, so asking lifted taints.
    #[test]
    fn no_look_at_what_is_held_reads_the_taints_file() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("vias-taints");
        std::fs::write(&file, "wren unshown\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        let mut reads = demand.taints.reads();
        assert!(
            every_machine(&demand.held_taints()).is_some(),
            "before the first read, a look holds every machine, reading nothing"
        );
        assert!(demand.makes_nothing().is_some(), "and no machine is made");
        assert_eq!(*reads.borrow_and_update(), 0, "nothing was read");
        assert_eq!(demand.tainted().into_keys().collect::<Vec<_>>(), ["wren"]);
        assert_eq!(*reads.borrow_and_update(), 1, "each read is told");

        std::fs::write(&file, "").expect("emptied");
        for _ in 0..3 {
            assert_eq!(demand.makes_nothing(), None, "read, it makes as before");
            assert_eq!(
                demand.held_taints().into_keys().collect::<Vec<_>>(),
                ["wren"],
                "a look takes what is held, however often"
            );
        }
        assert!(!reads.has_changed().expect("held"), "and reads nothing");
        assert_eq!(
            demand.tainted().into_keys().collect::<Vec<_>>(),
            ["wren"],
            "so the next read is the first to lack wren, and wren holds"
        );
        assert!(demand.tainted().is_empty(), "and the one after lifts it");
    }

    // A file was judged by its own folder alone, so whoever could write a
    // folder above it could swap that folder for one holding a file of
    // their own, and lift every taint.
    #[test]
    fn a_taints_file_below_a_folder_others_may_write_is_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        let shared = tempfile::tempdir().expect("a temporary folder");
        let kept = shared.path().join("kept");
        std::fs::create_dir(&kept).expect("made");
        std::fs::set_permissions(&kept, std::fs::Permissions::from_mode(0o755)).expect("set");
        let file = kept.join("vias-taints");
        std::fs::write(&file, "wren unshown\n").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        let demand = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        assert_eq!(demand.tainted().into_keys().collect::<Vec<_>>(), ["wren"]);

        std::fs::set_permissions(shared.path(), std::fs::Permissions::from_mode(0o777))
            .expect("set");
        std::fs::write(&file, "").expect("emptied");
        for _ in 0..3 {
            assert_eq!(
                demand.tainted().into_keys().collect::<Vec<_>>(),
                ["wren"],
                "below a folder anyone may write, it is refused, so what it said stands"
            );
        }
        std::fs::set_permissions(shared.path(), std::fs::Permissions::from_mode(0o1777))
            .expect("set");
        assert_eq!(
            demand.tainted().into_keys().collect::<Vec<_>>(),
            ["wren"],
            "below a sticky one, which keeps each user's files their own, it lacks wren once"
        );
        assert!(
            demand.tainted().is_empty(),
            "and lifts at the second, which is how its taints are lifted"
        );
    }

    // A folder was judged as given, so one reached through a link was
    // held to the folder the link sits in, not the one it points at.
    #[test]
    fn a_taints_file_reached_through_a_folder_others_may_write_is_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().expect("a temporary folder");
        let open = root.path().join("open");
        let real = open.join("real");
        std::fs::create_dir_all(&real).expect("made");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).expect("set");
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).expect("set");
        std::fs::write(real.join("vias-taints"), "wren unshown\n").expect("written");
        std::fs::set_permissions(
            real.join("vias-taints"),
            std::fs::Permissions::from_mode(0o644),
        )
        .expect("set");
        let kept = root.path().join("kept");
        std::fs::create_dir(&kept).expect("made");
        std::fs::set_permissions(&kept, std::fs::Permissions::from_mode(0o755)).expect("set");
        std::os::unix::fs::symlink(&real, kept.join("taints")).expect("linked");
        let demand = Demand::of(
            Given {
                taints: Some(kept.join("taints").join("vias-taints")),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );

        let why = every_machine(&demand.tainted()).expect("every machine is held");
        assert!(
            why.contains("anyone may write"),
            "the folder the link points into is held as the one it sits in: {why}"
        );
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).expect("set");
        assert_eq!(
            demand.tainted().into_keys().collect::<Vec<_>>(),
            ["wren"],
            "kept as it resolves too, it is read"
        );
    }

    // Round 2 of #693: only the file's folder was resolved, so a taints
    // file that is itself a link was never held to the folder it points
    // into, which whoever could write could swap.
    #[test]
    fn a_taints_file_that_is_a_link_is_held_to_the_folder_it_points_into() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().expect("a temporary folder");
        let open = root.path().join("open");
        std::fs::create_dir(&open).expect("made");
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).expect("set");
        std::fs::write(open.join("vias-taints"), "wren unshown\n").expect("written");
        std::fs::set_permissions(
            open.join("vias-taints"),
            std::fs::Permissions::from_mode(0o644),
        )
        .expect("set");
        let kept = root.path().join("kept");
        std::fs::create_dir(&kept).expect("made");
        std::fs::set_permissions(&kept, std::fs::Permissions::from_mode(0o755)).expect("set");
        // Relative, as a link a tool makes beside its target often is.
        std::os::unix::fs::symlink("../open/vias-taints", kept.join("vias-taints"))
            .expect("linked");
        let demand = Demand::of(
            Given {
                taints: Some(kept.join("vias-taints")),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );

        let why = every_machine(&demand.tainted()).expect("every machine is held");
        assert!(
            why.contains("anyone may write"),
            "the folder the file links into is held as its own: {why}"
        );
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).expect("set");
        assert_eq!(
            demand.tainted().into_keys().collect::<Vec<_>>(),
            ["wren"],
            "kept where it points too, it is read"
        );
    }

    // Round 2 of #693: a taints file given by a bare name had no folder to
    // watch, so its changes waited on the clock.
    #[test]
    fn a_taints_file_given_by_a_bare_name_is_watched_where_it_is() {
        let demand = Demand::of(
            Given {
                taints: Some(PathBuf::from("vias-taints")),
                ..Given::default()
            },
            "work",
        );
        let here = std::env::current_dir().expect("where the tests run");
        assert_eq!(
            demand.taints_file(),
            Some(here.join("vias-taints").as_path()),
            "it is named by where it is, so its folder is watched"
        );
    }

    // Round 2 of #693: each write heard was read, so a file written in place
    // line by line was read part-way twice running, and lifted what its
    // later lines gave.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_write_heard_part_way_is_not_read_but_its_close_is() {
        use notify::event::{AccessKind, AccessMode, DataChange, EventKind, ModifyKind};
        let file = PathBuf::from("/kept/vias-taints");
        let heard = |kind| Ok(notify::Event::new(kind).add_path(file.clone()));
        assert!(
            !names_it(
                &heard(EventKind::Modify(ModifyKind::Data(DataChange::Any))),
                &file
            ),
            "a write part-way isn't read"
        );
        assert!(
            names_it(
                &heard(EventKind::Access(AccessKind::Close(AccessMode::Write))),
                &file
            ),
            "the writer closing it is"
        );
    }

    // Round 2 of #693: a mode fixed on the file's folder was never heard, so
    // a file refused for it waited on the clock.
    #[test]
    fn a_mode_changed_on_the_file_s_folder_is_heard() {
        use notify::event::{EventKind, MetadataKind, ModifyKind};
        let file = PathBuf::from("/kept/vias-taints");
        let moded = |path: &str| {
            Ok(notify::Event::new(EventKind::Modify(ModifyKind::Metadata(
                MetadataKind::Permissions,
            )))
            .add_path(PathBuf::from(path)))
        };
        assert!(
            names_it(&moded("/kept"), &file),
            "its folder's mode is heard"
        );
        assert!(
            names_it(&moded("/kept/vias-taints"), &file),
            "as is its own"
        );
        assert!(
            !names_it(&moded("/kept/another"), &file),
            "but not another file's"
        );
    }

    // Light round council-20261202T174111933-000019: a Mac's events name
    // a file by its real path, /private/var for /var, so a taints file
    // named through a link was never heard and waited on the clock.
    #[test]
    fn a_file_named_through_a_linked_folder_is_heard_by_its_real_path() {
        use notify::event::{CreateKind, EventKind};
        let dir = tempfile::tempdir().expect("a folder");
        let real = dir.path().join("real");
        std::fs::create_dir(&real).expect("made");
        std::os::unix::fs::symlink(&real, dir.path().join("linked")).expect("linked");
        let file = dir.path().join("linked").join("vias-taints");
        let made = |path: PathBuf| {
            Ok(notify::Event::new(EventKind::Create(CreateKind::File)).add_path(path))
        };
        assert!(
            names_it(&made(real.join("vias-taints")), &file),
            "the file, by its real path"
        );
        assert!(
            names_it(&made(real.clone()), &file),
            "its folder, by its real path"
        );
        assert!(
            !names_it(&made(real.join("another")), &file),
            "but not another file there"
        );
    }

    // Taking the file away lifted its taints, so a folder others may
    // write let them lift every one, and a link left pointing nowhere
    // lifted them though nobody took the file away; a file never there
    // was read as saying nothing.
    #[test]
    fn a_taints_file_not_there_lifts_nothing_and_holds_every_machine_till_written() {
        use std::os::unix::fs::PermissionsExt as _;
        let tainted_by = |file: &Path| {
            std::fs::write(file, "wren unshown\n").expect("written");
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).expect("set");
            let demand = Demand::of(
                Given {
                    taints: Some(file.to_owned()),
                    taint_owners: SANDBOX.to_vec(),
                    ..Given::default()
                },
                "work",
            );
            assert!(!demand.tainted().is_empty(), "read, it holds wren");
            demand
        };

        let kept_once = tempfile::tempdir().expect("a temporary folder");
        let file = kept_once.path().join("vias-taints");
        let demand = tainted_by(&file);
        std::fs::remove_file(&file).expect("removed");
        for _ in 0..3 {
            assert_eq!(
                demand.tainted().into_keys().collect::<Vec<_>>(),
                ["wren"],
                "taken away once read, it lifts nothing, however kept its folder"
            );
        }

        let kept = tempfile::tempdir().expect("a temporary folder");
        let held = kept.path().join("held");
        let file = kept.path().join("vias-taints");
        std::os::unix::fs::symlink(&held, &file).expect("linked");
        // Written through the link, which makes what it points at.
        let demand = tainted_by(&file);
        std::fs::remove_file(&held).expect("removed");
        for _ in 0..3 {
            assert_eq!(
                demand.tainted().into_keys().collect::<Vec<_>>(),
                ["wren"],
                "a link pointing nowhere is no file taken away"
            );
        }

        // Not there at the first read, it is never read as saying
        // nothing, however kept its folder: a path given wrong, or a
        // file not yet written, keeps work off every machine.
        let unshared = tempfile::tempdir().expect("a temporary folder");
        let file = unshared.path().join("vias-taints");
        let unwritten = Demand::of(
            Given {
                taints: Some(file.clone()),
                taint_owners: SANDBOX.to_vec(),
                ..Given::default()
            },
            "work",
        );
        for _ in 0..2 {
            assert!(
                every_machine(&unwritten.tainted()).is_some(),
                "never written, it holds every machine, read as often"
            );
        }
        assert!(unwritten.makes_nothing().is_some(), "so none is made");
        std::fs::write(&file, "").expect("written empty");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        assert!(
            unwritten.tainted().is_empty(),
            "written empty, it keeps no machine from work"
        );
        assert_eq!(unwritten.makes_nothing(), None, "and machines are made");
    }
}
