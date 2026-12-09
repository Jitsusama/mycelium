//! A node told which of its SSH destinations is the machine that
//! keeps copies of the quests it shares: that one dial is held to the
//! one file of keys the word names, in words said before any other
//! option the node was given, and a node whose word names none of its
//! destinations, or a file it can't read, doesn't start.

use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use process::{made, mycelium};

mod process;

/// How long the node has to start, and then to dial, or to say why it
/// doesn't.
const PATIENCE: Duration = Duration::from_secs(30);

/// A node that is stopped once the test is done with it, however it ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The folders a node in `home` serves from, and one of programs.
fn folders(home: &Path) -> PathBuf {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(home.join("r").join("mycelium"))
        .expect("its runtime folder is made");
    let bin = home.join("bin");
    fs::create_dir_all(&bin).expect("a folder of programs");
    bin
}

/// A node serving in `home` as kestrel, started with `words`, its log
/// kept in `home`'s `log`. First on its search path, in the folder
/// given back, is a stand-in for SSH that reaches nothing: the first
/// time it is asked to go somewhere it keeps each word it was run
/// with before the destination, a line each, in `asked-DESTINATION`
/// there, and then makes `went-DESTINATION`.
fn dialling(home: &Path, words: &[&str]) -> (Running, PathBuf) {
    let bin = folders(home);
    let ssh = bin.join("ssh");
    let says = "#!/bin/sh\nsaid=\nwhile [ \"$1\" != -- ]; do said=\"$said$1\n\"; shift; done\n\
                [ -e \"${0%/*}/went-$2\" ] && exit 1\n\
                printf %s \"$said\" > \"${0%/*}/asked-$2\"\n: > \"${0%/*}/went-$2\"\nexit 1\n";
    fs::write(&ssh, says).expect("the stand-in is written");
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).expect("it may run");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path =
        std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(&path)))
            .expect("a search path");
    let log = fs::File::create(home.join("log")).expect("its log is kept");
    let node = mycelium(home, &["node"])
        .args(["--machine", "kestrel"])
        .args(words)
        .env("PATH", path)
        .current_dir(home)
        .stderr(log)
        .spawn()
        .expect("the node starts");
    (Running(node), bin)
}

/// The words SSH was run with to reach `destination`, before it.
fn asked(home: &Path, bin: &Path, destination: &str) -> Vec<String> {
    made(home, &bin.join(format!("went-{destination}")), PATIENCE);
    let said = fs::read_to_string(bin.join(format!("asked-{destination}")))
        .expect("what SSH was asked is kept");
    said.lines().map(str::to_owned).collect()
}

/// How a node in `home` started with `words` ends, where it does
/// within [`PATIENCE`]: one that runs on is stopped, and the test
/// fails.
fn ends(home: &Path, words: &[&str]) -> Output {
    folders(home);
    let node = mycelium(home, &["node"])
        .args(["--machine", "kestrel"])
        .args(words)
        .current_dir(home)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the node starts");
    let pid = rustix::process::Pid::from_child(&node);
    let (telling, told) = mpsc::channel();
    std::thread::spawn(move || telling.send(node.wait_with_output()));
    let Ok(ended) = told.recv_timeout(PATIENCE) else {
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        panic!("a node started with {words:?} runs on");
    };
    ended.expect("how it ended is read")
}

/// Every dial of a node's says these of itself, before all else.
const OWN: [&str; 6] = [
    "-o",
    "BatchMode=yes",
    "-o",
    "ServerAliveInterval=15",
    "-o",
    "ServerAliveCountMax=3",
];

// The security seat's terms for home's half of a quest read that needs
// no machine of the person's awake (8 December 2026): the one dial of
// the machine that keeps copies trusts no key but one in the file its
// word names, said on the command line before anything else the node
// was given could say otherwise, and no other dial changes.
#[test]
fn the_dial_of_the_machine_that_keeps_copies_is_held_to_the_file_its_word_names() {
    let home = tempfile::tempdir().expect("the node's home");
    let home = home.path();
    let known = home.join("known");
    fs::write(&known, "").expect("a file of keys");
    let word = format!("mycelium@192.0.2.7={}", known.display());
    let given = [
        "-o",
        "UserKnownHostsFile=/dev/null",
        "-o",
        "StrictHostKeyChecking=no",
    ];

    let (_node, bin) = dialling(
        home,
        &[
            "--ssh",
            "mycelium@192.0.2.7",
            "--ssh",
            "mycelium@192.0.2.8",
            "--ssh-option",
            given[1],
            "--ssh-option",
            given[3],
            "--ssh-keeps-copies",
            &word,
        ],
    );

    let file = format!("UserKnownHostsFile={}", known.display());
    let held = [
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "VerifyHostKeyDNS=no",
        "-o",
        "KnownHostsCommand=none",
        "-o",
        file.as_str(),
        "-o",
        "GlobalKnownHostsFile=/dev/null",
    ];
    assert_eq!(
        asked(home, &bin, "mycelium@192.0.2.7"),
        [OWN.as_slice(), &held, &given].concat(),
        "the dial of the machine that keeps copies says what holds it to the file \
         before any option the node was given, which SSH then reads past"
    );
    assert_eq!(
        asked(home, &bin, "mycelium@192.0.2.8"),
        [OWN.as_slice(), &given].concat(),
        "and the dial of any other machine says what it always did"
    );
}

// A word the node can't keep lets nothing in by being ignored, but
// whoever wrote it would read a node that runs as one that keeps it.
#[test]
fn a_node_whose_word_of_copies_it_cannot_keep_does_not_start() {
    let home = tempfile::tempdir().expect("the node's home");
    let home = home.path();
    let known = home.join("known");
    fs::write(&known, "").expect("a file of keys");
    let (there, missing) = (
        format!("mycelium@192.0.2.9={}", known.display()),
        format!("mycelium@192.0.2.7={}", home.join("none").display()),
    );
    let dials = ["--ssh", "mycelium@192.0.2.7"];
    for (word, why) in [
        (
            there.as_str(),
            "--ssh-keeps-copies names mycelium@192.0.2.9, which is none of this node's --ssh \
             destinations (mycelium@192.0.2.7)",
        ),
        (
            missing.as_str(),
            "as the one file mycelium@192.0.2.7's key is read from, and it can't be read",
        ),
    ] {
        let ended = ends(
            home,
            &[dials.as_slice(), &["--ssh-keeps-copies", word]].concat(),
        );
        let said = String::from_utf8_lossy(&ended.stderr);
        assert_eq!(
            ended.status.code(),
            Some(1),
            "it ends as a run that failed: {said}"
        );
        assert!(
            said.contains(why),
            "it doesn't say why it won't start: {said}"
        );
    }
    for (word, why) in [
        ("mycelium@192.0.2.7", "it says no `=`"),
        ("mycelium@192.0.2.7=known", "is not whole from the root"),
        ("mycelium@192.0.2.7=/keys/known %h", "holds a space"),
        ("=/keys/known", "names no destination, or no file"),
    ] {
        let ended = ends(
            home,
            &[dials.as_slice(), &["--ssh-keeps-copies", word]].concat(),
        );
        let said = String::from_utf8_lossy(&ended.stderr);
        assert_eq!(
            ended.status.code(),
            Some(64),
            "it ends as a wrong ask: {said}"
        );
        assert!(
            said.contains(why),
            "it doesn't say what is wrong with it: {said}"
        );
    }
}

// A node given no such word dials as it always did.
#[test]
fn a_node_given_no_word_of_copies_holds_no_dial_to_a_file() {
    let home = tempfile::tempdir().expect("the node's home");
    let home = home.path();

    let (_node, bin) = dialling(
        home,
        &[
            "--ssh",
            "mycelium@192.0.2.7",
            "--ssh-option",
            "IdentitiesOnly=yes",
        ],
    );

    assert_eq!(
        asked(home, &bin, "mycelium@192.0.2.7"),
        [OWN.as_slice(), &["-o", "IdentitiesOnly=yes"]].concat(),
        "its own three words, then the options it was given"
    );
}
