//! What holders that died left in a folder of held sessions, and the copy
//! of its records a node keeps where a reboot, which empties the folder,
//! leaves it, so the node can bring those sessions back as it starts.

use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use super::{Held, runs, socket};

/// Every record in `dir` whose holder no longer runs, oldest first: what
/// a holder that died left, since one that ends takes its record with it.
/// A node brings these back as it starts (A Held Session, PROTOCOL.md).
#[must_use]
pub fn left(dir: &Path) -> Vec<Held> {
    let mut all = records(dir);
    all.retain(|one| !runs(one.holder));
    all
}

/// Every record in `dir`, its holder running or not, oldest first.
fn records(dir: &Path) -> Vec<Held> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all: Vec<Held> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| serde_json::from_slice::<Held>(&fs::read(entry.path()).ok()?).ok())
        .collect();
    all.sort_by(|a, b| a.since.cmp(&b.since));
    all
}

/// What marks a folder of held sessions as one [`keep`] has kept since
/// the machine started: a reboot empties the folder, taking it.
const KEPT: &str = ".kept";

/// Keeps a copy of every record in `dir` in `file`, written whole, so
/// what a machine held outlives a reboot, which empties `dir`. A `dir`
/// that isn't there keeps nothing, leaving what `file` kept, and a copy
/// that already says the same isn't written again.
///
/// # Errors
///
/// Where `file` or the folder's mark can't be written.
pub fn keep(dir: &Path, file: &Path) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let kept = dir.join(KEPT);
    if !kept.exists() {
        fs::write(kept, b"")?;
    }
    let all = serde_json::to_vec(&records(dir)).map_err(io::Error::other)?;
    if fs::read(file).is_ok_and(|kept| kept == all) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let written = file.with_extension("json.new");
    fs::write(&written, all)?;
    fs::rename(written, file)
}

/// Puts back in `dir` each record `file` kept, where `dir` holds no mark
/// of being kept, as a reboot leaves it: each as one whose holder no
/// longer runs, since its process number may now be another's. A `dir`
/// marked, as after the node alone restarts, is left as it is, since a
/// record gone from it went with a holder that ended. Answers how many
/// it put back.
///
/// # Errors
///
/// Where `file` can't be read as records, or `dir` or a record written.
pub fn restore(dir: &Path, file: &Path) -> io::Result<usize> {
    if dir.join(KEPT).exists() {
        return Ok(0);
    }
    let kept = match fs::read(file) {
        Ok(kept) => kept,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let kept: Vec<Held> = serde_json::from_slice(&kept).map_err(io::Error::other)?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mut put = 0;
    for mut one in kept {
        let named = !one.id.is_empty()
            && one
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !named {
            continue;
        }
        one.holder = 0;
        let record = serde_json::to_vec(&one).map_err(io::Error::other)?;
        let record_file = dir.join(format!("{}.json", one.id));
        if !record_file.exists() {
            fs::write(record_file, record)?;
            put += 1;
        }
    }
    fs::write(dir.join(KEPT), b"")?;
    Ok(put)
}

/// Takes away the record and socket a holder that no longer runs left as
/// `id` in `dir`, so nothing brings its session back again.
///
/// # Errors
///
/// Where the record can't be taken away; a socket already gone is none.
pub fn forget(dir: &Path, id: &str) -> io::Result<()> {
    fs::remove_file(dir.join(format!("{id}.json")))?;
    match fs::remove_file(socket(dir, id)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left_as(id: &str, holder: u32) -> Held {
        Held {
            id: id.to_owned(),
            command: ["pi", "--session", "s-wren"].map(str::to_owned).to_vec(),
            folder: "/nowhere/quest".into(),
            holder,
            pid: 41,
            parked: false,
            since: "2026-11-27T09:00:00Z".to_owned(),
            windows: Vec::new(),
        }
    }

    // KP0L6A, Sat 28 Nov: what a machine held outlives a reboot, which
    // empties the folder of held sessions, but a record a holder took away
    // as it ended stays away when the node alone restarts.
    #[test]
    fn a_reboot_puts_back_what_was_kept_and_a_node_restart_puts_back_nothing() {
        let root = tempfile::tempdir().expect("a temporary folder");
        let dir = root.path().join("work.held");
        let kept = root.path().join("state").join("work.held.json");
        fs::create_dir(&dir).expect("its folder is made");
        let record = dir.join("wren1.json");
        let held = left_as("wren1", std::process::id());
        fs::write(&record, serde_json::to_vec(&held).expect("JSON")).expect("held");
        keep(&dir, &kept).expect("it is kept");
        fs::remove_file(&record).expect("its holder ends");
        assert_eq!(restore(&dir, &kept).expect("it reads"), 0);
        assert!(!record.exists(), "a node restart puts back nothing ended");
        fs::write(&record, serde_json::to_vec(&held).expect("JSON")).expect("held");
        keep(&dir, &kept).expect("it is kept");
        fs::remove_dir_all(&dir).expect("the machine reboots");
        assert_eq!(restore(&dir, &kept).expect("it reads"), 1);
        assert_eq!(
            left(&dir),
            vec![left_as("wren1", 0)],
            "put back as one whose holder no longer runs"
        );
        assert_eq!(restore(&dir, &kept).expect("it reads"), 0, "and once");
        fs::remove_dir_all(&dir).expect("the machine reboots");
        fs::create_dir(&dir).expect("a watch makes its folder first");
        assert_eq!(
            restore(&dir, &kept).expect("it reads"),
            1,
            "unmarked, it is put back"
        );
    }
}
