//! The cordon file `--cordon` names: the one machine a packer would
//! empty, which new work goes to only where no other machine takes it.
//! It is the packer's own file and never the person's taints file
//! (`taints.rs`), which it doesn't read, write or change.

use std::path::PathBuf;

use crate::facts;

/// The key of the taint a cordon gives its machine, which work names to
/// go there all the same.
pub const CORDONED: &str = "cordoned";

/// How far from now a cordon file may say it was written and still
/// stand, either way.
pub const STANDS_FOR: jiff::SignedDuration = jiff::SignedDuration::from_mins(5);

/// The machine the cordon file names now, if it names one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cordoned(Option<String>);

impl Cordoned {
    /// Stands in till the reader is written: gives `machine` nothing.
    pub fn give(&self, machine: &mut facts::Machine) {
        let _ = (&self.0, machine);
    }
}

/// The file `--cordon` names, if any.
pub(super) struct Cordon {
    file: Option<PathBuf>,
}

impl Cordon {
    /// What is held of `file`, before any read of it.
    pub(super) fn at(file: Option<PathBuf>) -> Self {
        Self { file }
    }

    /// Stands in till the reader is written: names no machine.
    pub(super) fn read(&self, now: jiff::Timestamp) -> Cordoned {
        let _ = (&self.file, now);
        Cordoned::default()
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use serde_json::json;

    use super::super::{Demand, Given, said_nothing, taint, taints_said};
    use super::*;
    use crate::declared::{Effect, Taint};

    /// The moment the tests take as now, so none hangs on the clock.
    fn pinned_now() -> jiff::Timestamp {
        jiff::Timestamp::from_second(1_800_000_000).expect("a time")
    }

    fn heard(name: &str) -> facts::Machine {
        facts::Machine {
            state: facts::Readiness::Ready,
            ..facts::measure(name, &facts::Sources::nowhere())
        }
    }

    /// `name`, heard saying something of itself, if only that it
    /// declares nothing in particular.
    fn declaring(name: &str) -> facts::Machine {
        facts::Machine {
            declared: Some(said_nothing()),
            ..heard(name)
        }
    }

    /// Writes `file` whole as a packer does, saying it was written `at`
    /// and naming `machines`, with no write bit but its owner's.
    fn written(file: &Path, at: jiff::Timestamp, machines: &[&str]) {
        let said = json!({"v": 1, "at": at.to_string(), "cordoned": machines});
        std::fs::write(file, said.to_string()).expect("written");
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).expect("set");
    }

    /// The taints `machine` carries by the cordon's key.
    fn cordons(machine: &facts::Machine) -> Vec<Taint> {
        let taints = machine.declared.iter().flat_map(|said| said.taints.iter());
        taints
            .filter(|taint| taint.key == CORDONED)
            .cloned()
            .collect()
    }

    /// Whether `cordon`, read at `now`, gives a machine named `name`
    /// that says something of itself its taint.
    fn cordoned(cordon: &Cordon, now: jiff::Timestamp, name: &str) -> bool {
        let mut machine = declaring(name);
        cordon.read(now).give(&mut machine);
        !cordons(&machine).is_empty()
    }

    /// Each line said on this thread of a cordon file.
    fn said_of_it() -> Vec<String> {
        let said = crate::lines::said().into_iter();
        said.filter(|line| line.contains("the cordon file"))
            .collect()
    }

    // KP0L6A's first bound (2026-12-06): what a cordon gives only prefers
    // not, so work that only its machine fits still goes there.
    #[test]
    fn a_cordon_gives_its_one_machine_a_taint_that_only_prefers_not() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("cordon.json");
        let now = pinned_now();
        written(&file, now, &["osprey"]);
        let cordon = Cordon::at(Some(file.clone()));

        let (mut osprey, mut wren) = (declaring("osprey"), declaring("wren"));
        for _ in 0..2 {
            cordon.read(now).give(&mut osprey);
            cordon.read(now).give(&mut wren);
        }
        let effects: Vec<_> = cordons(&osprey)
            .into_iter()
            .map(|taint| (taint.effect, taint.why))
            .collect();
        assert_eq!(
            effects,
            [(Effect::PreferNot, "the cordon file names it".to_owned())],
            "the machine named would rather not, said once however often it is read"
        );
        assert!(
            cordons(&wren).is_empty(),
            "one not named is left as it said"
        );
        assert_eq!(
            said_of_it(),
            [""; 0],
            "a file read from the first says nothing"
        );

        written(&file, now, &[]);
        assert!(
            !cordoned(&cordon, now, "osprey"),
            "a file naming none lifts it"
        );
        assert_eq!(said_of_it(), [""; 0], "which is no refusal to say");
        let none = Cordon::at(None);
        assert!(
            !cordoned(&none, now, "osprey"),
            "a node given no file cordons none"
        );
    }

    // KP0L6A's third bound: a file naming more than one machine gives
    // nothing, so a packer gone wrong can't turn work from a realm.
    #[test]
    fn a_cordon_naming_two_machines_gives_nothing_and_says_so_once() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("cordon.json");
        let now = pinned_now();
        written(&file, now, &["osprey"]);
        let cordon = Cordon::at(Some(file.clone()));
        assert!(
            cordoned(&cordon, now, "osprey"),
            "one machine named is cordoned"
        );

        written(&file, now, &["osprey", "wren"]);
        for _ in 0..3 {
            assert!(
                !cordoned(&cordon, now, "osprey") && !cordoned(&cordon, now, "wren"),
                "two named, neither is cordoned"
            );
        }
        let said = said_of_it();
        assert_eq!(said.len(), 1, "said once, read as often: {said:?}");
        assert!(
            said[0].contains("names 2 machines") && said[0].contains("cordon.json"),
            "saying which file and why: {said:?}"
        );

        written(&file, now, &["wren"]);
        assert!(
            cordoned(&cordon, now, "wren"),
            "one named again is cordoned"
        );
        assert!(cordoned(&cordon, now, "wren"));
        let said = said_of_it();
        assert_eq!(
            said.len(),
            2,
            "and that it is read again is said once: {said:?}"
        );
        assert!(said[1].ends_with("is read"), "{said:?}");
    }

    // KP0L6A's fourth bound: the file carries the moment it was written
    // and gives nothing once that is far from now, so a packer that
    // stopped leaves no machine cordoned behind it.
    #[test]
    fn a_cordon_past_its_time_gives_nothing_and_says_so_once() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("cordon.json");
        let now = pinned_now();
        written(&file, now, &["osprey"]);
        let cordon = Cordon::at(Some(file.clone()));
        let later = now + STANDS_FOR;
        assert!(cordoned(&cordon, later, "osprey"), "it stands to the bound");

        let past = later + jiff::SignedDuration::from_secs(1);
        for _ in 0..3 {
            assert!(
                !cordoned(&cordon, past, "osprey"),
                "past it, none is cordoned"
            );
        }
        let said = said_of_it();
        assert_eq!(said.len(), 1, "said once, read as often: {said:?}");
        assert!(
            said[0].contains("five minutes"),
            "saying how old is too old: {said:?}"
        );

        let before = now - STANDS_FOR - jiff::SignedDuration::from_secs(1);
        assert!(
            !cordoned(&cordon, before, "osprey"),
            "one written that far ahead of the node's clock gives nothing either"
        );
        assert_eq!(
            said_of_it().len(),
            1,
            "for the same reason, so said no more"
        );
    }

    // Refused as the taints file is, since a file others may write would
    // let them say where new work goes last.
    #[test]
    fn a_cordon_file_others_may_write_gives_nothing_and_says_so_once() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("cordon.json");
        let now = pinned_now();
        written(&file, now, &["osprey"]);
        let cordon = Cordon::at(Some(file.clone()));
        assert!(
            cordoned(&cordon, now, "osprey"),
            "kept to its owner, it cordons"
        );

        for mode in [0o664, 0o646, 0o664] {
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).expect("set");
            assert!(
                !cordoned(&cordon, now, "osprey"),
                "a file of mode {mode:o} is refused, so none is cordoned"
            );
        }
        let said = said_of_it();
        assert_eq!(said.len(), 1, "said once, read as often: {said:?}");
        assert!(said[0].contains("may write it"), "saying why: {said:?}");

        std::fs::remove_file(&file).expect("removed");
        assert!(
            !cordoned(&cordon, now, "osprey"),
            "a file gone cordons none"
        );
        assert!(!cordoned(&cordon, now, "osprey"));
        let said = said_of_it();
        assert_eq!(said.len(), 2, "and that it is gone is said once: {said:?}");
        assert!(said[1].contains("isn't there"), "{said:?}");

        std::fs::write(&file, "{\"v\": 1, \"at\"").expect("written");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("set");
        assert!(
            !cordoned(&cordon, now, "osprey"),
            "one caught part-written reads as no cordon"
        );
        assert_eq!(said_of_it().len(), 3, "said as any other refusal");
    }

    // The taints file holds a machine that said nothing of itself out of
    // reach, since a taint needs a word to ride on. A cordon mustn't:
    // KP0L6A ruled it passes such a machine over. The mutant
    // `cordon-holds-the-silent-out-of-reach`, giving it through
    // [`taint`], fails the second half.
    #[test]
    fn a_cordon_passes_over_a_machine_that_said_nothing_of_itself() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let file = dir.path().join("cordon.json");
        let now = pinned_now();
        written(&file, now, &["osprey"]);
        let cordon = Cordon::at(Some(file));
        assert!(
            cordoned(&cordon, now, "osprey"),
            "saying something of itself, osprey is cordoned"
        );

        let mut silent = heard("osprey");
        cordon.read(now).give(&mut silent);
        assert!(
            silent.declared.is_none(),
            "it is given no word it didn't say"
        );
        assert_eq!(
            silent.state,
            facts::Readiness::Ready,
            "and it stays in reach, taking work as before"
        );
    }

    // The person's taints file is theirs alone. The mutants this pins:
    // `cordon-in-the-taints-map`, where what the cordon names joins what
    // [`Demand::tainted`] gives, and `cordon-as-never`, where it refuses
    // as a line of that file does.
    #[test]
    fn the_taints_file_and_its_taints_stand_untouched_beside_a_cordon() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (taints, cordon) = (
            dir.path().join("vias-taints"),
            dir.path().join("cordon.json"),
        );
        let lines = "osprey unshown not yet shown\nwren unshown\n";
        std::fs::write(&taints, lines).expect("written");
        std::fs::set_permissions(&taints, std::fs::Permissions::from_mode(0o644)).expect("set");
        let now = pinned_now();
        written(&cordon, now, &["osprey"]);
        let given = Given {
            taints: Some(taints.clone()),
            cordon: Some(cordon),
            ..Given::default()
        };
        let demand = Demand::of(given, "work");

        let mut osprey = declaring("osprey");
        let mut silent = heard("wren");
        for _ in 0..2 {
            let tainted = demand.tainted();
            assert_eq!(
                tainted,
                taints_said(lines),
                "what the taints file gives is its own lines' and nothing more"
            );
            taint(&mut osprey, &tainted);
            taint(&mut silent, &tainted);
            demand.cordoned(now).give(&mut osprey);
            demand.cordoned(now).give(&mut silent);
        }
        let carried: Vec<_> = osprey
            .declared
            .iter()
            .flat_map(|said| said.taints.iter())
            .map(|taint| (taint.key.as_str(), taint.effect))
            .collect();
        assert_eq!(
            carried,
            [("unshown", Effect::Never), (CORDONED, Effect::PreferNot)],
            "the file's taint refuses as ever, and the cordon's beside it only prefers not"
        );
        assert_eq!(
            silent.state,
            facts::Readiness::Unreachable,
            "a silent machine the taints file names is held out of reach as ever"
        );
        assert_eq!(
            std::fs::read_to_string(&taints).expect("read"),
            lines,
            "and the file itself is as the person wrote it"
        );
    }
}
