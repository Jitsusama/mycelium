//! Tests of holding a branch's tip to the signers a run is given, with
//! keys these make and commits git signs with them.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Remote, git};

/// Makes a key named `name` in `dir`, and says where.
fn key(dir: &Path, name: &str) -> PathBuf {
    let at = dir.join(name);
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&at)
        .output()
        .expect("ssh-keygen runs");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    at
}

/// A file in `dir` naming `key` as a signer, as ssh names one allowed.
fn signers(dir: &Path, key: &Path) -> PathBuf {
    let public = fs::read_to_string(key.with_extension("pub")).expect("its public half");
    let mut words = public.split_whitespace();
    let (kind, held) = (words.next().expect("a kind"), words.next().expect("a key"));
    let at = dir.join("signers");
    fs::write(&at, format!("builder {kind} {held}\n")).expect("written");
    fs::set_permissions(&at, fs::Permissions::from_mode(0o644)).expect("set");
    at
}

/// Publishes what the remote's folder holds now as the tip of
/// `records`, signed by `key`.
fn publishes_signed(remote: &Remote, key: &Path) {
    let key = format!("user.signingkey={}", key.display());
    let ssh = ["-c", "gpg.format=ssh", "-c", "gpg.ssh.program=ssh-keygen"];
    let commit = ["commit", "--quiet", "--gpg-sign", "--message", "published"];
    git(&remote.at(), &["add", "--all"]);
    git(
        &remote.at(),
        &[&ssh[..], &["-c", &key], &commit[..]].concat(),
    );
}

// HBZALA 28e1a0f7: the branch of records is any pusher's, and a line
// holds a record's commit, not who published it. A run given its
// builder's signers lays only what one of them signed.
#[test]
fn a_tip_is_held_to_the_signers_a_run_is_given() {
    let remote = Remote::new();
    let dir = remote.dir.path();
    let (builder, other) = (key(dir, "builder"), key(dir, "other"));
    let signers = signers(dir, &builder);
    fs::write(remote.at().join("harness.json"), b"{}").expect("written");
    publishes_signed(&remote, &builder);
    let branch = remote.fetched(None);
    assert_eq!(branch.signed_by(&signers), Ok(()), "its builder signed it");
    drop(branch);
    let named = signers.display().to_string();
    for (by, key) in [("another", Some(&other)), ("nobody", None)] {
        fs::write(remote.at().join("harness.json"), by).expect("written");
        match key {
            Some(key) => publishes_signed(&remote, key),
            None => drop(remote.publishes()),
        }
        let branch = remote.fetched(None);
        let said = branch.signed_by(&signers).expect_err("unsigned");
        assert!(
            said.contains("signed by no signer") && said.contains(&named),
            "signed by {by}: {said}"
        );
        drop(branch);
    }
}

// A file of signers a lane could write, or put another in place of,
// names whatever signer a lane likes. A link is followed where no
// other account could move it, since a system lays its own files so.
#[test]
fn signers_another_account_could_change_name_no_signer() {
    let remote = Remote::new();
    let dir = remote.dir.path();
    let builder = key(dir, "builder");
    fs::write(remote.at().join("harness.json"), b"{}").expect("written");
    publishes_signed(&remote, &builder);
    let branch = remote.fetched(None);
    let (kept, open) = (dir.join("kept"), dir.join("open"));
    fs::create_dir(&kept).expect("made");
    fs::create_dir(&open).expect("made");
    let signers = signers(&kept, &builder);
    let (linked, loose) = (kept.join("linked"), open.join("linked"));
    std::os::unix::fs::symlink(&signers, &linked).expect("linked");
    std::os::unix::fs::symlink(&signers, &loose).expect("linked");
    let mode = |at: &Path, mode| fs::set_permissions(at, fs::Permissions::from_mode(mode));
    mode(&kept, 0o700).expect("set");
    mode(&open, 0o700).expect("set");
    for kept_safely in [&signers, &linked] {
        assert_eq!(branch.signed_by(kept_safely), Ok(()), "{kept_safely:?}");
    }
    mode(&signers, 0o664).expect("set");
    let written = branch.signed_by(&signers).expect_err("a group writes it");
    mode(&signers, 0o644).expect("set");
    mode(&open, 0o777).expect("set");
    let moved = branch.signed_by(&loose).expect_err("anyone moves it");
    mode(&kept, 0o777).expect("set");
    let replaced = branch.signed_by(&signers).expect_err("anyone replaces it");
    mode(&kept, 0o700).expect("set");
    for (what, said) in [
        ("a file its group may write", written),
        ("a link in a folder open to all", moved),
        ("a file in a folder open to all", replaced),
        ("a folder", branch.signed_by(&kept).expect_err("a folder")),
        (
            "none",
            branch.signed_by(&kept.join("none")).expect_err("none"),
        ),
    ] {
        assert!(said.contains("is no file of signers"), "{what}: {said}");
    }
    assert_eq!(branch.signed_by(&signers), Ok(()), "kept from others again");
}
