//! How fast this machine's links send quests' files while the person is
//! at the machine, so a share leaves room on the line they work over.
//!
//! Long because the pace, the person's presence it asks and the tests
//! that drive both by hand are one concern, and split they would each
//! need the others' fakes.
//!
//! A share sends a file a piece to a frame as the other end asks, as fast
//! as the link takes them. From a person's machine at home that is the
//! line their calls and their own work go over: on 4 December 2026 a
//! quest's 67 MB handover went up to a cloud machine unpaced, 106 MB in
//! three minutes, on a line carrying about 11 Mbit/s up. So where the node
//! is given a pace (`mycelium node --pace-shares`), every link it keeps
//! sends a file's bytes only as one allowance across all of them earns
//! them: `bytesPerMinute` while the person is there, and while they are
//! away `awayBytesPerMinute`, so agents' own sends keep room overnight,
//! or as fast as the line takes them where it names none.
//!
//! The person is there while a mark file is, as an idle watcher keeps one
//! while someone is at the machine; while the last minute a record of
//! their minutes names is within `afterSeconds`; and while a call program
//! says a call is on by exiting 0. One that won't start, answers anything
//! else or takes past [`CALL_ANSWERS_WITHIN`] counts as a call, so a probe
//! that can't tell keeps the line theirs. So does a mark that can't be
//! looked at, and a record whose last line isn't a minute. A call on is
//! taken as on for half a minute after the program said so, and a no is
//! asked again seconds after it came, so a call begun since is soon seen
//! and a program slow to answer isn't run back to back. And where a link
//! asking after the person hasn't come back, as one reading a record on
//! a disk that hangs wouldn't, the last answer holds only until that ask
//! has been out [`ANSWER_HOLDS_FOR`]: past it the person is taken as
//! there until an answer comes.
//!
//! A send is counted as it goes and never waits on its own bytes, only on
//! what was sent before it, so the first after a quiet second or a change
//! of rate goes at once, a frame of at most a piece's 64 KiB.
//!
//! Only what carries a file's bytes is counted: a [`Say::Piece`], or a
//! [`Say::File`] with a body, by that body's length as it crosses. What
//! waits is kept in its link's outbox (`link::outbox`) and sent by the
//! link's loop once the pace lets it go, so the link's other words, its
//! messages, its answers and its machine each keep, go meanwhile. A
//! share that carries no file goes at once, but for one said after a
//! file still waiting, which keeps its place behind it, as does a start
//! or a carry this end asks of the other: a carried session's start
//! must find the shares said before it written. Any other ask goes
//! ahead of the shares that wait.
//!
//! A paced link reads one file's bytes at a time. Until 4 December 2026
//! it read each file as it was asked for and kept the body until its
//! turn, so a link asked for a thousand pieces held 64 MiB of them, and
//! sent each as it stood when asked, however long ago. Now the outbox
//! keeps the ask, and the file is read once all said before it has
//! gone: as it stands then, and only if this end still shares it. Where
//! a link's ask after the person hasn't come back [`ANSWER_HOLDS_FOR`]
//! and a second more, the piece waiting on it is counted without
//! asking after them ([`Pace::owed_unasked`]) and goes as that lets
//! it, so a pace that can't answer never holds a link's shares for
//! good, nor lets them go uncounted.
//!
//! A file crosses a piece to a frame because the other end asks for it
//! by place. Which way is the asker's choice: an end that asks for a
//! file with no place, as one from before pieces does, is sent it whole
//! in one frame, whatever its size. The frame is counted, so what
//! follows waits out its bytes, but it isn't split, so it goes as fast
//! as the link takes it. So the pace holds against an end that asks as
//! every end since pieces does, and the ends a node links are trusted
//! to: they are the person's own machines, which could as well ask for
//! every file at once.
//!
//! The allowance is the node process's, since its links are tasks of
//! that one process and the line is one line. A link another machine
//! dialled runs in a process SSH starts, which is given no pace, so it
//! sends unpaced: only the links this node keeps are paced.
//!
//! The node reads its settings again every [`READ_AGAIN_EVERY`] as it
//! runs ([`read_again`]), and what they change to is told to the one
//! pace its links already hold ([`Pace::retold`]). Until 5 December
//! 2026 it read them once, so a pace lowered because the line hurt
//! reached it only as it was restarted, which ends every lend and run
//! its links carry. Read again, the file is held to what a links file
//! is, since it names a program the node runs: one another user owns,
//! or its group or anyone may write, is not taken. Only the file's
//! own owner and mode are judged, not the folders on the way to it.
//! Nor is one taken that isn't a plain file or isn't these settings,
//! and each leaves the pace last read, said once two reads running
//! refuse it, so a file caught half written says nothing and one
//! written over and over is still said. It is said again once it is
//! refused for something else, written again or its link pointed at
//! another file, and no oftener than every fifth read, so a file a
//! script keeps writing fills no journal. A node given a pace keeps
//! one: taking the file away as it runs leaves it paced as it last
//! read.
//!
//! The start reads the file as it did before any was read again, held
//! to nothing but being these settings, so no node that started
//! yesterday is refused today. So the rule keeps a running node from
//! being pointed at another program, and no more: a file others may
//! write is still taken, program and all, by the next start, which a
//! refusal says beside its reason, as it says where the file is one
//! no node would start with.

use std::fmt;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustix::process::{Pid, Signal};
use serde::Deserialize;

use crate::share::exchange::Say;

/// How often the pace asks whether the person is at the machine.
pub const ASKED_EVERY: Duration = Duration::from_secs(1);

/// How long after the call program said a call is on it is asked again,
/// while nothing cheaper says the person is there.
const CALL_ASKED_EVERY: Duration = Duration::from_secs(30);

/// How long after it said no call is on it is asked again: sooner, since
/// a call begun since meets sends at the away rate until it is. Counted
/// from its answer, so one that takes this long to say no still leaves
/// this long between its runs.
const NO_CALL_ASKED_EVERY: Duration = Duration::from_secs(5);

/// How long an ask after the person may be out before the last answer
/// no longer holds: past the ten seconds the call program is given, an
/// ask still out can't tell, so the line is kept the person's.
pub const ANSWER_HOLDS_FOR: Duration = Duration::from_secs(15);

/// How long the call program may take before it counts as a call and is
/// stopped.
pub const CALL_ANSWERS_WITHIN: Duration = Duration::from_secs(10);

/// How often a call program still running is looked at.
const CALL_LOOKED_AT_EVERY: Duration = Duration::from_millis(50);

/// The most an allowance holds unspent: what a second earns, so a link
/// quiet for an hour can't send a minute's worth at once.
const MOST_HELD: Duration = Duration::from_secs(1);

/// How long after the record of the person's minutes last saw them they
/// still count as there, where the settings name none.
const AFTER: u64 = 600;

/// A minute, in milliseconds, which rates are said per.
const MINUTE_MS: u128 = 60_000;

/// How often a node reads its settings again as it runs: soon, since a
/// pace is lowered because the line hurts now, and the read is of one
/// small file.
pub const READ_AGAIN_EVERY: Duration = Duration::from_secs(2);

/// How the node's settings say shares are paced, as `--pace-shares`
/// names them in JSON.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    /// The most every link together sends of files in a minute while the
    /// person is at the machine.
    pub bytes_per_minute: u64,
    /// The most they send in a minute while the person is away; none
    /// sends them unpaced then.
    #[serde(default)]
    pub away_bytes_per_minute: Option<u64>,
    /// How long after the record of their minutes last saw them they
    /// still count as there, in seconds.
    #[serde(default = "after")]
    pub after_seconds: u64,
    /// A file there while someone is at the machine.
    #[serde(default)]
    pub mark: Option<PathBuf>,
    /// The record of the person's minutes at the machine: a line a
    /// minute, the last the latest, in seconds since 1970.
    #[serde(default)]
    pub seen: Option<PathBuf>,
    /// A program and its words, exiting 0 while a call is on and 1 while
    /// none is. Empty asks about no call.
    #[serde(default)]
    pub call: Vec<String>,
}

/// [`AFTER`], as serde asks for a default.
const fn after() -> u64 {
    AFTER
}

impl Settings {
    /// The settings `file` holds.
    ///
    /// # Errors
    ///
    /// When it can't be read, isn't the JSON these settings are, or names
    /// no rate, since a pace of nothing would send nothing at all.
    pub fn read(file: &Path) -> io::Result<Self> {
        let invalid = |why: String| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} paces no share: {why}", file.display()),
            )
        };
        let text = fs::read_to_string(file).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("{} paces no share: {error}", file.display()),
            )
        })?;
        Self::of(&text).map_err(invalid)
    }

    /// The settings `text` is, or why it isn't any: it isn't the JSON
    /// these settings are, or it names no rate.
    fn of(text: &str) -> Result<Self, String> {
        let settings: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if settings.bytes_per_minute == 0 {
            return Err("bytesPerMinute is 0".to_owned());
        }
        if settings.away_bytes_per_minute == Some(0) {
            return Err("awayBytesPerMinute is 0".to_owned());
        }
        Ok(settings)
    }

    /// The rates these settings pace at.
    #[must_use]
    pub fn rates(&self) -> Rates {
        Rates {
            here: self.bytes_per_minute,
            away: self.away_bytes_per_minute,
        }
    }

    /// Whether the person is at the machine, as these settings tell.
    #[must_use]
    pub fn presence(&self) -> AtTheMachine {
        AtTheMachine {
            settings: self.clone(),
            call_answered: None,
            call_on: false,
        }
    }
}

/// Whether the person is at the machine now.
pub trait Presence: Send {
    /// Whether they are.
    fn here(&mut self) -> bool;
}

/// The person at the machine, by the mark, the record of their minutes
/// and the calls.
pub struct AtTheMachine {
    settings: Settings,
    /// When the call program last answered.
    call_answered: Option<Instant>,
    call_on: bool,
}

impl Presence for AtTheMachine {
    fn here(&mut self) -> bool {
        self.here_by(Instant::now)
    }
}

impl AtTheMachine {
    /// Whether the person is at the machine, by the time `clock` reads.
    fn here_by(&mut self, clock: impl Fn() -> Instant) -> bool {
        // A mark that can't be looked at can't say the person is away.
        if self
            .settings
            .mark
            .as_ref()
            .is_some_and(|mark| mark.try_exists().unwrap_or(true))
            || self.seen_lately()
        {
            return true;
        }
        if self.settings.call.is_empty() {
            return false;
        }
        let every = if self.call_on {
            CALL_ASKED_EVERY
        } else {
            NO_CALL_ASKED_EVERY
        };
        let now = clock();
        if self
            .call_answered
            .is_none_or(|answered| now.saturating_duration_since(answered) >= every)
        {
            self.call_on = call_on(&self.settings.call, |waited| waited >= CALL_ANSWERS_WITHIN);
            // Read again, since the program may have taken seconds.
            self.call_answered = Some(clock());
        }
        self.call_on
    }

    /// Whether the last minute the record names is within `after`, or the
    /// record is there and can't say.
    fn seen_lately(&self) -> bool {
        let Some(seen) = &self.settings.seen else {
            return false;
        };
        let text = match fs::read_to_string(seen) {
            Ok(text) => text,
            // A record not kept yet says nothing of the person, and the
            // mark and the calls still do.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return false,
            // One there but unreadable can't tell, so the line stays the
            // person's.
            Err(_) => return true,
        };
        // A last line half written, or none, can't tell, so the line stays
        // the person's.
        let Some(last) = text
            .lines()
            .last()
            .and_then(|line| line.trim().parse::<u64>().ok())
        else {
            return true;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        now.saturating_sub(last) <= self.settings.after_seconds
    }
}

/// Whether the call program says a call is on: anything but a plain no
/// counts as one, as does one still running once `given_up` says it was
/// waited on long enough, told how long that is so far.
fn call_on(call: &[String], given_up: impl Fn(Duration) -> bool) -> bool {
    let Some((program, words)) = call.split_first() else {
        return false;
    };
    let Ok(mut child) = Command::new(program)
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
    else {
        return true;
    };
    // A process id past an i32 can't be a group to stop, and the child is
    // still stopped alone.
    let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    let asked = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // What it started and left behind goes with it; a group
                // already empty has nothing to stop.
                if let Some(group) = group {
                    let _ = rustix::process::kill_process_group(group, Signal::KILL);
                }
                return status.code() != Some(1);
            }
            Ok(None) if !given_up(asked.elapsed()) => {
                thread::sleep(CALL_LOOKED_AT_EVERY);
            }
            _ => {
                // A call program that hangs is stopped, with all it
                // started, and counts as a call; one gone by the kill has
                // nothing left to stop, and its wait then reaps it.
                if let Some(group) = group {
                    let _ = rustix::process::kill_process_group(group, Signal::KILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return true;
            }
        }
    }
}

/// What every link may send of files: earned at a rate, held up to what a
/// second earns, and spent as each send is counted, owing what it spends
/// past it, so the send after waits until the debt is paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowance {
    per_minute: u64,
    held: i128,
    filled_at: Duration,
}

impl Allowance {
    /// An allowance of `per_minute`, empty at `now`.
    #[must_use]
    pub fn new(per_minute: u64, now: Duration) -> Self {
        Self {
            per_minute: per_minute.max(1),
            held: 0,
            filled_at: now,
        }
    }

    /// How long a send of `bytes` at `now` waits before it goes. It is
    /// counted at once, so a send asked after it waits behind it.
    pub fn take(&mut self, bytes: u64, now: Duration) -> Duration {
        self.fill(now);
        let owed = if self.held >= 0 {
            Duration::ZERO
        } else {
            self.time_for(self.held.unsigned_abs())
        };
        self.held -= i128::from(bytes);
        owed
    }

    /// Earns at `per_minute` from `now` on. What it owes stands and is
    /// paid off at the new rate, so a rate lowered lets go of nothing
    /// sent at the one before, and one put right is waited on no
    /// longer than its bytes take at it.
    fn repaced(&mut self, per_minute: u64, now: Duration) {
        self.fill(now);
        // Time that earned nothing at the rate before earns nothing at
        // this one either: a fill leaves its mark where it earned none.
        self.filled_at = self.filled_at.max(now);
        self.per_minute = per_minute.max(1);
        self.held = self.held.min(self.most());
    }

    /// The most it holds unspent: what [`MOST_HELD`] earns, a byte at
    /// least.
    fn most(&self) -> i128 {
        let most = u128::from(self.per_minute) * MOST_HELD.as_millis() / MINUTE_MS;
        i128::try_from(most).unwrap_or(i128::MAX).max(1)
    }

    /// Grows what it holds by what the time since it last grew earned.
    fn fill(&mut self, now: Duration) {
        let elapsed = now.saturating_sub(self.filled_at).as_millis();
        let earned = u128::from(self.per_minute) * elapsed / MINUTE_MS;
        if earned > 0 {
            let earned = i128::try_from(earned).unwrap_or(i128::MAX);
            self.held = self.held.saturating_add(earned).min(self.most());
            self.filled_at = now;
        }
    }

    /// How long the rate takes to earn `bytes`, to the millisecond above.
    fn time_for(&self, bytes: u128) -> Duration {
        let ms = bytes
            .saturating_mul(MINUTE_MS)
            .div_ceil(u128::from(self.per_minute));
        Duration::from_millis(u64::try_from(ms).unwrap_or(u64::MAX))
    }
}

/// The most every link together sends of files in a minute: while the
/// person is at the machine, and while they are away, where `away` is
/// none when nothing paces them then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    /// While the person is there.
    pub here: u64,
    /// While they are away.
    pub away: Option<u64>,
}

impl Rates {
    /// The rate while the person is there or not, as `here` says.
    fn of(self, here: bool) -> Option<u64> {
        if here { Some(self.here) } else { self.away }
    }
}

/// The rates as a node says them of its links' shares, after "go".
impl fmt::Display for Rates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "at most {} bytes a minute while the person is at the machine and ",
            self.here
        )?;
        match self.away {
            Some(away) => write!(f, "{away} bytes a minute while away"),
            None => f.write_str("unpaced while away"),
        }
    }
}

/// The pace every link of this process sends files at: one allowance at a
/// time, the person's while they are there and the one for while they are
/// away otherwise, each begun afresh as they come or go.
pub struct Pace {
    began: Instant,
    /// The way the person is asked after, behind a lock of its own,
    /// which a link due to ask only tries: while a call program takes
    /// its time, only the link asking it waits, and every other goes on
    /// the last answer. Which way that is sits behind a lock held only
    /// to take or change it, so a way that never answers holds up no
    /// change of it.
    presence: Mutex<Way>,
    state: Mutex<State>,
}

/// A way the person is asked after, held by the pace and by each link
/// asking it.
type Way = Arc<Mutex<Box<dyn Presence>>>;

/// A pace's state, behind its lock.
struct State {
    /// The rates sends go at, until the node's settings change them.
    rates: Rates,
    allowance: Option<Allowance>,
    asked_at: Option<Duration>,
    /// When the ask after the person now out began, while one is.
    asking_since: Option<Duration>,
    here: bool,
    /// How many times the settings were told again. An ask begun
    /// before a telling answers nothing after it: it asked the way
    /// before.
    told: u64,
}

impl Pace {
    /// Sends paced to `rates` as `presence` says the person is at the
    /// machine or away.
    #[must_use]
    pub fn new(rates: Rates, presence: Box<dyn Presence>) -> Self {
        Self {
            began: Instant::now(),
            presence: Mutex::new(Arc::new(Mutex::new(presence))),
            // The person is taken as there until first told, so the line
            // stays theirs while a call program can't yet say.
            state: Mutex::new(State {
                rates,
                allowance: Some(Allowance::new(rates.here, Duration::ZERO)),
                asked_at: None,
                asking_since: None,
                here: true,
                told: 0,
            }),
        }
    }

    /// The way the person is asked after now, as a link that panicked
    /// holding it left it: it is only ever whole.
    fn way(&self) -> std::sync::MutexGuard<'_, Way> {
        self.presence
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The state, as a link that panicked holding it left it: a count, not
    /// a lie, so the next takes it as it stands.
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Paces every send from here on to `rates`, as `presence` says the
    /// person is at the machine or away: what the links holding this
    /// pace are told once the node's settings change. It waits on no
    /// link: one still asking after the person the old way, as one
    /// reading a record on a disk that hangs may be for good, is left
    /// to it, and what it comes to answer is taken for nothing, since
    /// the next send asks the new way, however lately the old was
    /// asked. What the sends before it owe stands and is paid off at
    /// the rate that applies now, so a rate lowered lets go of
    /// nothing; only between paced and unpaced is it let go or begun
    /// afresh. A wait a link was already told stands too: that link
    /// sends when it was told to, whatever the rate has become. And
    /// whether the person is there stands as the way before last
    /// said, until the new way answers: taken as there meanwhile, a
    /// person away would seem to come and go, and each lets go of
    /// what is owed.
    pub fn retold(&self, rates: Rates, presence: Box<dyn Presence>) {
        self.retold_at(rates, presence, self.began.elapsed());
    }

    /// Paces every send from `now`, since the pace began, to `rates`,
    /// as `presence` says the person is there.
    fn retold_at(&self, rates: Rates, presence: Box<dyn Presence>, now: Duration) {
        let mut state = self.state();
        *self.way() = Arc::new(Mutex::new(presence));
        let applies = rates.of(state.here);
        match (state.allowance.as_mut(), applies) {
            (Some(allowance), Some(per_minute)) => allowance.repaced(per_minute, now),
            (_, per_minute) => {
                state.allowance = per_minute.map(|per_minute| Allowance::new(per_minute, now));
            }
        }
        state.rates = rates;
        state.asked_at = None;
        // The ask out the old way is no longer waited on.
        state.asking_since = None;
        state.told = state.told.wrapping_add(1);
    }

    /// How long a link waits before it sends `bytes` of a file now. It may
    /// run the call program, so a link asks it away from its own work.
    pub fn owed(&self, bytes: u64) -> Duration {
        self.owed_at(bytes, self.began.elapsed())
    }

    /// How long a link waits before it sends `bytes` of a file now, going
    /// on what the pace last learned of the person and asking after
    /// nobody, so it waits on nothing but the state's own lock: for a
    /// link whose ask of [`Self::owed`] never came back, whose bytes are
    /// counted all the same. While any ask after the person is out they
    /// are taken as there, however long it has been out: the link gave
    /// up by its own clock, begun before the ask was. Should that ask
    /// come back after all it counts them again, which errs toward the
    /// person; where it comes back saying they are away, what was
    /// counted at their rate is let go, as at any change of rate.
    pub fn owed_unasked(&self, bytes: u64) -> Duration {
        self.owed_unasked_at(bytes, self.began.elapsed())
    }

    /// How long a send of `bytes` at `now` waits, asking after nobody.
    fn owed_unasked_at(&self, bytes: u64, now: Duration) -> Duration {
        self.counted(bytes, now, None, Some(Duration::ZERO))
    }

    /// How long a send of `bytes` at `now`, since the pace began, waits.
    fn owed_at(&self, bytes: u64, now: Duration) -> Duration {
        // The link that finds the person due to be asked asks with the
        // state let go, so the others send meanwhile on the last answer
        // rather than wait on a call program.
        let (due, told) = {
            let mut state = self.state();
            let due = state
                .asked_at
                .is_none_or(|asked| now.saturating_sub(asked) >= ASKED_EVERY);
            if due {
                state.asked_at = Some(now);
            }
            (due, state.told)
        };
        let answer = if due {
            let way = Arc::clone(&self.way());
            match way.try_lock() {
                Ok(mut presence) => self.ask(&mut **presence, now, told),
                // A link that panicked while asking left the presence as it
                // was, so this one asks it as it stands.
                Err(std::sync::TryLockError::Poisoned(poisoned)) => {
                    self.ask(&mut **poisoned.into_inner(), now, told)
                }
                // Another link is still asking, so this one goes on the
                // last answer rather than wait on it.
                Err(std::sync::TryLockError::WouldBlock) => None,
            }
        } else {
            None
        };
        self.counted(bytes, now, answer, due.then_some(ANSWER_HOLDS_FOR))
    }

    /// Counts a send of `bytes` at `now` and says how long it waits, the
    /// person being there as `answer` says where one just came, and
    /// otherwise as last learned. `out_for` is how long an ask may have
    /// been out before they are taken as there: [`ANSWER_HOLDS_FOR`] to
    /// a link due to ask, no time to one that gave up on its own ask,
    /// and to the others no ask is ever out too long.
    fn counted(
        &self,
        bytes: u64,
        now: Duration,
        answer: Option<bool>,
        out_for: Option<Duration>,
    ) -> Duration {
        let mut state = self.state();
        // The link asking has been out past any answer a probe is given,
        // so it can't tell, and the line is kept the person's until an
        // answer comes. How long that ask has been out, not how old the
        // last answer is: after a quiet spell every answer is old.
        let unanswered = out_for.is_some_and(|most| {
            state
                .asking_since
                .is_some_and(|since| now.saturating_sub(since) >= most)
        });
        if let Some(here) = answer.or_else(|| unanswered.then_some(true)) {
            // What one rate owed is let go as the other begins, so the
            // person coming back waits on nothing sent while away.
            if here != state.here {
                state.here = here;
                state.allowance = state
                    .rates
                    .of(here)
                    .map(|per_minute| Allowance::new(per_minute, now));
            }
        }
        state
            .allowance
            .as_mut()
            .map_or(Duration::ZERO, |allowance| allowance.take(bytes, now))
    }

    /// Asks `presence` whether the person is there, at `now`, keeping
    /// when the ask began for as long as it is out. One that panics
    /// leaves it kept, so the person is taken as there until the next
    /// ask answers. `told` is how many times the settings had been
    /// told again when the link found the ask due: once they are told
    /// again ([`Self::retold`]) the way asked is no longer the pace's,
    /// so it is not asked, or what it answers says nothing.
    fn ask(&self, presence: &mut dyn Presence, now: Duration, told: u64) -> Option<bool> {
        {
            let mut state = self.state();
            if state.told != told {
                return None;
            }
            state.asking_since = Some(now);
        }
        let here = presence.here();
        let mut state = self.state();
        if state.told != told {
            return None;
        }
        state.asking_since = None;
        Some(here)
    }
}

/// The pace this process's links send files at, once given.
static GIVEN: OnceLock<Arc<Pace>> = OnceLock::new();

/// Gives this process's links `pace`, as the node does as it starts.
/// Whether it took: a pace is given once.
pub fn give(pace: Pace) -> bool {
    GIVEN.set(Arc::new(pace)).is_ok()
}

/// The pace this process's links send files at, if one was given.
#[must_use]
pub fn given() -> Option<Arc<Pace>> {
    GIVEN.get().cloned()
}

/// Has the pace this process's links were given follow `file` from here
/// on: read again every [`READ_AGAIN_EVERY`], on a thread of its own,
/// and told what it changes to from `taken`, the settings the pace was
/// made of. With no pace given, nothing is read.
///
/// # Errors
///
/// When the thread can't be started.
pub fn read_again(file: &Path, taken: Settings) -> io::Result<()> {
    let Some(pace) = given() else {
        return Ok(());
    };
    let mut followed = Followed {
        // From the root, so it is the same file wherever the node comes
        // to stand.
        file: std::path::absolute(file).unwrap_or_else(|_| file.to_owned()),
        taken,
        refused: 0,
        said: None,
    };
    thread::Builder::new()
        .name("pace read again".to_owned())
        .spawn(move || {
            loop {
                thread::sleep(READ_AGAIN_EVERY);
                followed.read(&pace);
            }
        })
        .map(drop)
}

/// A node's settings file, followed as the node runs.
struct Followed {
    file: PathBuf,
    /// The settings its pace last took.
    taken: Settings,
    /// How many reads running couldn't take the file.
    refused: u32,
    /// The refusal last said, kept until a file is taken, so the read
    /// that takes one says so whatever was refused between.
    said: Option<Said>,
}

/// A refusal said: why, of which file where that can be told, and how
/// many reads have refused the file since.
struct Said {
    why: String,
    of: Option<Written>,
    reads: u32,
}

/// Which file a path named and when it was written: its device, its
/// number there and its time to the nanosecond. The time alone tells
/// too little: where settings are built every file carries one time,
/// and a link is pointed from one to the next.
type Written = (u64, u64, i64, i64);

/// How many reads refuse a file before a refusal that differs from the
/// one last said is said: ten seconds, so a file written over and over
/// fills no journal.
const SAID_AGAIN_AFTER: u32 = 5;

impl Followed {
    /// Reads the file again and tells `pace` what it changed to. One
    /// that can't be taken leaves the pace last read, which is said.
    /// Nothing here waits on the file: it is opened once, without
    /// waiting, and what a refusal means for the next start is told
    /// from why it was refused, not by reading it as a start would,
    /// which waits on a pipe for good.
    fn read(&mut self, pace: &Pace) {
        use crate::link::discovery::{OTHERS_MAY_WRITE, OTHERS_OWN, read};
        match read(&self.file).map(|text| Settings::of(&text)) {
            Ok(Ok(settings)) => self.took(settings, pace),
            // The start reads the file as it always has, held to less.
            Err(why) if [OTHERS_OWN, OTHERS_MAY_WRITE].contains(&why.as_str()) => {
                self.refused(
                    why,
                    "though a node starting is held to less and may take it",
                );
            }
            Ok(Err(why)) | Err(why) => self.refused(why, "and a node would not start with it"),
        }
    }

    /// Tells `pace` what `settings`, just read, changed to; and where
    /// a refusal was said since a file was last taken, says this one
    /// is.
    fn took(&mut self, settings: Settings, pace: &Pace) {
        let file = self.file.display();
        self.refused = 0;
        let was_said = self.said.take().is_some();
        if settings == self.taken {
            if was_said {
                said!("{file} is taken as this node's pace again");
            }
            return;
        }
        pace.retold(settings.rates(), Box::new(settings.presence()));
        let rates = settings.rates();
        if rates == self.taken.rates() {
            said!(
                "shares over this node's links still go {rates}, the person now \
                 asked after as {file} says"
            );
        } else {
            said!("shares over this node's links now go {rates}, as {file} says");
        }
        self.taken = settings;
    }

    /// Counts a read that couldn't take the file for `why`, and says
    /// so, with what it means for the `next` start, the second time
    /// running one is refused, whatever was written between; and
    /// after that only once [`SAID_AGAIN_AFTER`] reads have refused
    /// it since, where the reason or the file is no longer the one
    /// said.
    fn refused(&mut self, why: String, next: &str) {
        self.refused = self.refused.saturating_add(1);
        if self.refused < 2 {
            return;
        }
        let of = written(&self.file);
        let again = self.said.as_mut().is_none_or(|said| {
            said.reads = said.reads.saturating_add(1);
            said.reads >= SAID_AGAIN_AFTER && (said.why != why || said.of != of)
        });
        if again {
            said!(
                "{} can't be taken as this node's pace, so shares keep the pace last \
                 read, {next}: {why}",
                self.file.display()
            );
            self.said = Some(Said { why, of, reads: 0 });
        }
    }
}

/// Which file `file` names now and when it was written, where that can
/// be told. It asks about the file and opens nothing, so it waits on
/// none.
fn written(file: &Path) -> Option<Written> {
    use std::os::unix::fs::MetadataExt as _;
    let about = fs::metadata(file).ok()?;
    Some((about.dev(), about.ino(), about.mtime(), about.mtime_nsec()))
}

/// How many bytes of a file `say` carries, as they cross: its body's
/// length, or none for what carries no file.
#[must_use]
pub fn carried(say: &Say) -> u64 {
    let (Say::Piece { body, .. }
    | Say::File {
        body: Some(body), ..
    }) = say
    else {
        return 0;
    };
    u64::try_from(body.len()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::{BufRead as _, BufReader, Read as _};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    /// Six thousand bytes a minute: a hundred a second.
    const RATE: u64 = 6_000;

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// A person there while `here` says, counting each time they are
    /// asked.
    struct Told {
        here: Arc<AtomicBool>,
        asked: Arc<AtomicUsize>,
    }

    impl Presence for Told {
        fn here(&mut self) -> bool {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.here.load(Ordering::SeqCst)
        }
    }

    /// A pace at [`RATE`] while the person is there and `away` while not,
    /// with a person there as long as the flag it hands back says.
    fn told(here: bool, away: Option<u64>) -> (Pace, Arc<AtomicBool>, Arc<AtomicUsize>) {
        let (flag, asked) = (
            Arc::new(AtomicBool::new(here)),
            Arc::new(AtomicUsize::new(0)),
        );
        let presence = Told {
            here: Arc::clone(&flag),
            asked: Arc::clone(&asked),
        };
        let rates = Rates { here: RATE, away };
        (Pace::new(rates, Box::new(presence)), flag, asked)
    }

    #[test]
    fn a_send_within_what_is_held_goes_at_once() {
        let mut allowance = Allowance::new(RATE, at(0));
        assert_eq!(allowance.take(100, at(1)), Duration::ZERO);
    }

    #[test]
    fn a_send_past_what_is_held_waits_out_the_debt_before_it() {
        let mut allowance = Allowance::new(RATE, at(0));
        // A second earns 100; two of 100 spend it and owe 100 more.
        assert_eq!(allowance.take(100, at(1)), Duration::ZERO);
        assert_eq!(allowance.take(100, at(1)), Duration::ZERO);
        assert_eq!(allowance.take(1, at(1)), at(1));
    }

    #[test]
    fn a_debt_is_paid_as_time_goes() {
        let mut allowance = Allowance::new(RATE, at(0));
        assert_eq!(allowance.take(500, at(0)), Duration::ZERO);
        assert_eq!(allowance.take(1, at(0)), at(5));
        assert_eq!(allowance.take(1, at(6)), Duration::ZERO);
    }

    #[test]
    fn a_quiet_hour_earns_a_second_and_no_more() {
        let mut allowance = Allowance::new(RATE, at(0));
        let waits: Vec<Duration> = (0..7).map(|_| allowance.take(100, at(3_600))).collect();
        // A second's 100 sends the first, the next goes on it, and the
        // seventh waits for five sends' worth, as a link never quiet
        // would.
        assert_eq!(waits[0], Duration::ZERO);
        assert_eq!(waits[1], Duration::ZERO);
        assert_eq!(waits[6], at(5));
    }

    #[test]
    fn nothing_waits_while_the_person_is_away_and_nothing_is_owed_after() {
        let (pace, flag, _) = told(false, None);
        assert_eq!(pace.owed_at(10_000_000, at(0)), Duration::ZERO);
        assert_eq!(pace.owed_at(10_000_000, at(0)), Duration::ZERO);
        flag.store(true, Ordering::SeqCst);
        // What went while away is owed for nothing once they're back: the
        // person's allowance begins empty as they come, and the send past
        // their first waits for that first's 200 alone.
        assert_eq!(pace.owed_at(200, at(1)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(1)), at(2));
    }

    #[test]
    fn sends_wait_on_the_away_rate_while_the_person_is_away() {
        let (pace, flag, _) = told(false, Some(12 * RATE));
        assert_eq!(pace.owed_at(12 * RATE, at(0)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(0)), at(60));
        flag.store(true, Ordering::SeqCst);
        // Coming back, the away rate's debt is let go for the person's.
        assert_eq!(pace.owed_at(RATE, at(1)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(1)), at(60));
    }

    #[test]
    fn sends_wait_while_the_person_is_there() {
        let (pace, _, _) = told(true, Some(12 * RATE));
        assert_eq!(pace.owed_at(6_000, at(0)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(0)), at(60));
    }

    #[test]
    fn the_person_is_asked_no_oftener_than_a_second() {
        let (pace, _, asked) = told(true, None);
        for millis in [0, 200, 400, 999] {
            pace.owed_at(1, Duration::from_millis(millis));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        pace.owed_at(1, Duration::from_millis(1_000));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn only_what_carries_a_files_bytes_counts() {
        let state = crate::share::settle::State::default();
        let piece = Say::Piece {
            quest: "q".to_owned(),
            file: "f".to_owned(),
            state: state.clone(),
            at: 0,
            len: 9,
            body: "abcd".to_owned(),
            mode: None,
        };
        let file = Say::File {
            quest: "q".to_owned(),
            file: "f".to_owned(),
            state: state.clone(),
            body: Some("abcdef".to_owned()),
            mode: None,
        };
        let deleted = Say::File {
            quest: "q".to_owned(),
            file: "f".to_owned(),
            state,
            body: None,
            mode: None,
        };
        let want = Say::Want {
            quest: "q".to_owned(),
            file: "f".to_owned(),
            at: Some(0),
        };
        let holds = Say::Holds {
            quest: "q".to_owned(),
            files: BTreeMap::new(),
        };
        assert_eq!(
            [&piece, &file, &deleted, &want, &holds].map(carried),
            [4, 6, 0, 0, 0]
        );
    }

    fn settings(text: &str) -> io::Result<Settings> {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("pace.json");
        fs::write(&file, text).expect("written");
        Settings::read(&file)
    }

    #[test]
    fn settings_are_read_as_the_flag_names_them() {
        let read = settings(
            r#"{"bytesPerMinute": 6000000, "awayBytesPerMinute": 40000000, "mark": "/run/mark",
                "seen": "/s", "call": ["c", "--x"]}"#,
        )
        .expect("settings");
        assert_eq!(
            read.rates(),
            Rates {
                here: 6_000_000,
                away: Some(40_000_000)
            }
        );
        assert_eq!(
            read,
            Settings {
                bytes_per_minute: 6_000_000,
                away_bytes_per_minute: Some(40_000_000),
                after_seconds: AFTER,
                mark: Some(PathBuf::from("/run/mark")),
                seen: Some(PathBuf::from("/s")),
                call: vec!["c".to_owned(), "--x".to_owned()],
            }
        );
    }

    #[test]
    fn settings_of_no_rate_or_an_unknown_word_are_refused() {
        for text in [
            r#"{"bytesPerMinute": 0}"#,
            r#"{"bytesPerMinute": 6000, "awayBytesPerMinute": 0}"#,
            r#"{"bytesPerMinute": 6000, "pace": 1}"#,
            "{}",
        ] {
            let refused = settings(text).expect_err(text);
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput, "{text}");
        }
    }

    /// Settings naming no mark, no record and the call `words`.
    fn calling(words: &[&str]) -> AtTheMachine {
        Settings {
            bytes_per_minute: RATE,
            away_bytes_per_minute: None,
            after_seconds: AFTER,
            mark: None,
            seen: None,
            call: words.iter().map(|word| (*word).to_owned()).collect(),
        }
        .presence()
    }

    fn shell() -> String {
        std::env::var("BASH").unwrap_or_else(|_| "/bin/sh".to_owned())
    }

    #[test]
    fn a_call_program_saying_no_leaves_the_person_away() {
        let shell = shell();
        assert!(!calling(&[shell.as_str(), "-c", "exit 1"]).here());
    }

    #[test]
    fn a_call_on_or_a_program_that_cannot_tell_keeps_the_person_there() {
        let shell = shell();
        assert!(calling(&[shell.as_str(), "-c", "exit 0"]).here());
        assert!(calling(&[shell.as_str(), "-c", "exit 3"]).here());
        assert!(calling(&["/nonexistent/call-program"]).here());
    }

    #[test]
    fn the_mark_or_a_recent_minute_says_the_person_is_there() {
        let dir = tempfile::tempdir().expect("a folder");
        let (mark, seen) = (dir.path().join("mark"), dir.path().join("seen"));
        let mut presence = Settings {
            bytes_per_minute: RATE,
            away_bytes_per_minute: None,
            after_seconds: AFTER,
            mark: Some(mark.clone()),
            seen: Some(seen.clone()),
            call: Vec::new(),
        }
        .presence();
        assert!(!presence.here(), "with neither there");
        fs::write(&mark, "").expect("marked");
        assert!(presence.here(), "with the mark there");
        fs::remove_file(&mark).expect("unmarked");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("after 1970")
            .as_secs();
        fs::write(&seen, format!("{}\n{}\n", now - 7_200, now - 60)).expect("seen");
        assert!(presence.here(), "seen a minute ago");
        fs::write(&seen, format!("{}\n", now - 7_200)).expect("seen");
        assert!(!presence.here(), "seen two hours ago");
        fs::write(&seen, format!("{}\n17", now - 7_200)).expect("seen");
        assert!(!presence.here(), "its last minute long ago");
        fs::write(&seen, format!("{}\nhalf", now - 7_200)).expect("seen");
        assert!(
            presence.here(),
            "a last line that isn't a minute can't tell"
        );
        fs::write(&seen, "").expect("seen");
        assert!(presence.here(), "a record of no minutes can't tell");
    }

    #[test]
    fn sends_wait_on_the_away_rate_once_the_person_leaves() {
        let (pace, flag, _) = told(true, Some(12 * RATE));
        assert_eq!(pace.owed_at(RATE, at(0)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(0)), at(60));
        flag.store(false, Ordering::SeqCst);
        // Leaving, the person's debt is let go for the away rate's.
        assert_eq!(pace.owed_at(12 * RATE, at(1)), Duration::ZERO);
        assert_eq!(pace.owed_at(1, at(1)), at(60));
    }

    /// A person asked who answers only once let to, saying first that
    /// they were asked.
    struct Slow {
        asked: std::sync::mpsc::Sender<()>,
        answer: std::sync::mpsc::Receiver<bool>,
    }

    impl Presence for Slow {
        fn here(&mut self) -> bool {
            self.asked.send(()).expect("the test waits on the asking");
            // A test gone before it answers has nothing left to judge.
            self.answer.recv().unwrap_or(true)
        }
    }

    #[test]
    fn a_link_sends_on_the_last_answer_while_another_asks_the_person() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: None,
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        let first = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(1, at(0))
        });
        asking.recv().expect("the first link asks");
        // While the first is still asking, and past the second it would
        // be asked again, a second link goes on the answer before it: the
        // person there until told, so at their rate. It earned a second's
        // 100 by then, so a minute's worth goes and the next waits out
        // the rest of that minute. The bound is a guard against a hang,
        // not a time judged.
        let (said, saying) = mpsc::channel();
        thread::spawn({
            let pace = Arc::clone(&pace);
            move || said.send((pace.owed_at(RATE, at(2)), pace.owed_at(1, at(2))))
        });
        let second = saying.recv_timeout(Duration::from_secs(60));
        answer
            .send(false)
            .expect("the first link waits on its answer");
        // Told the person is away, with no away rate, the first goes
        // unpaced.
        assert_eq!(first.join().expect("the first link"), Duration::ZERO);
        assert_eq!(second, Ok((Duration::ZERO, at(59))));
    }

    // Round council-20261204T164050278-000001: an ask that never came
    // back left every link on its last answer for good, away among them,
    // though a probe that can't tell keeps the line the person's. Its
    // first half is that round's too: a link going on the last answer
    // was only ever shown going on the pace's first, the person there.
    #[test]
    fn an_answer_gone_stale_while_a_link_still_asks_takes_the_person_as_there() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: Some(12 * RATE),
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        answer.send(false).expect("the pace holds the person asked");
        assert_eq!(pace.owed_at(1, at(0)), Duration::ZERO);
        asking.recv().expect("the first send asks");
        let stuck = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(1, at(1))
        });
        asking.recv().expect("a link asks again");
        // While that link asks, another goes on the last answer: away, so
        // a minute's worth at the away rate goes, on the second's worth it
        // earned, and the next waits out the rest of that minute.
        assert_eq!(
            (pace.owed_at(12 * RATE, at(2)), pace.owed_at(1, at(2))),
            (Duration::ZERO, at(59)),
            "told away, links go at the away rate while one asks again"
        );
        // Twenty seconds on the link still asks, past any answer a call
        // program is given: the person is taken as there, at their rate,
        // whose allowance begins empty as the rates change.
        assert_eq!(
            (pace.owed_at(RATE, at(20)), pace.owed_at(1, at(20))),
            (Duration::ZERO, at(60)),
            "an answer that old says nothing of the person now"
        );
        answer.send(true).expect("the link waits on its answer");
        stuck.join().expect("the link that asked");
    }

    // Round judge-20261204T190917618-000012: a link whose own ask never
    // came back sent its file's bytes uncounted. Counted on what the pace
    // last learned, they ask after nobody, so the link can count them
    // without waiting on anything.
    #[test]
    fn bytes_counted_unasked_are_owed_by_the_next_and_ask_after_nobody() {
        let (pace, _here, asked) = told(true, None);
        assert_eq!(
            (
                pace.owed_unasked_at(RATE, at(0)),
                pace.owed_unasked_at(1, at(0))
            ),
            (Duration::ZERO, at(60)),
            "bytes counted unasked are waited out by the send after them"
        );
        assert_eq!(asked.load(Ordering::SeqCst), 0, "and nobody is asked after");
    }

    // Round council-20261204T200358558-000013: both tests of bytes
    // counted unasked had the person there, as a pace begins, so a count
    // that always took them as there would have passed.
    #[test]
    fn bytes_counted_unasked_go_at_the_away_rate_where_the_person_was_last_away() {
        let (pace, _here, asked) = told(false, Some(12 * RATE));
        assert_eq!(pace.owed_at(1, at(0)), Duration::ZERO);
        // A minute's worth at the away rate goes on the second's worth
        // two seconds earned, and the next waits out the rest of it.
        assert_eq!(
            (
                pace.owed_unasked_at(12 * RATE, at(2)),
                pace.owed_unasked_at(1, at(2))
            ),
            (Duration::ZERO, at(59)),
            "bytes counted unasked go on the last answer, which was away"
        );
        assert_eq!(asked.load(Ordering::SeqCst), 1, "only the first send asked");
    }

    // The same round: nothing held the pace to what its notes say of an
    // ask that comes back after its link counted the bytes unasked.
    #[test]
    fn bytes_counted_unasked_are_counted_again_should_their_ask_come_back() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: None,
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        let stuck = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(RATE, at(0))
        });
        asking.recv().expect("the send asks");
        // Sixteen seconds on its link counts the minute's worth unasked,
        // on the second's worth the pace holds at most.
        assert_eq!(pace.owed_unasked_at(RATE, at(16)), Duration::ZERO);
        answer.send(true).expect("the link waits on its answer");
        assert_eq!(
            stuck.join().expect("the link that asked"),
            at(59),
            "the ask come back counts the bytes again, behind their first count"
        );
        assert_eq!(
            pace.owed_unasked_at(1, at(16)),
            at(119),
            "and the send after waits both counts out"
        );
    }

    // The same round as the first: the link counting them is one whose ask
    // is out, so the line is kept the person's, and what the away rate
    // held is left for their rate's allowance.
    #[test]
    fn bytes_counted_unasked_leave_the_away_rate_for_the_persons_while_an_ask_is_out() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: Some(12 * RATE),
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        answer.send(false).expect("the pace holds the person asked");
        assert_eq!(pace.owed_at(1, at(0)), Duration::ZERO);
        asking.recv().expect("the first send asks");
        let slow = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(1, at(30))
        });
        asking.recv().expect("a link asks again");
        // Sixteen seconds into that ask the person is taken as there, at
        // their rate, whose allowance begins empty.
        assert_eq!(
            (
                pace.owed_unasked_at(RATE, at(46)),
                pace.owed_unasked_at(1, at(46))
            ),
            (Duration::ZERO, at(60)),
            "bytes counted unasked leave the away rate for the person's while an ask is out"
        );
        answer.send(true).expect("the link waits on its answer");
        slow.join().expect("the link that asked");
    }

    // Round judge-20261204T201458807-000014: a link gives up on its ask
    // by its own clock, begun as it handed the ask to a thread, so an ask
    // that thread began a moment late was not yet out too long by the
    // pace's reckoning, and the bytes went on the last answer: uncounted
    // where that was away and away has no pace.
    #[test]
    fn bytes_counted_unasked_take_the_person_as_there_whenever_an_ask_is_out() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: None,
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        answer.send(false).expect("the pace holds the person asked");
        assert_eq!(pace.owed_at(1, at(0)), Duration::ZERO);
        asking.recv().expect("the first send asks");
        let slow = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(1, at(30))
        });
        asking.recv().expect("a link asks again");
        // Ten seconds into that ask, short of the time an answer holds
        // for, its link has given up on it all the same.
        assert_eq!(
            (
                pace.owed_unasked_at(RATE, at(40)),
                pace.owed_unasked_at(1, at(40))
            ),
            (Duration::ZERO, at(60)),
            "bytes counted unasked go at the person's rate while any ask is out"
        );
        answer.send(true).expect("the link waits on its answer");
        slow.join().expect("the link that asked");
    }

    // Round judge-20261204T173654299-000004: the rule went by how old the
    // last answer was, not by how long the ask now out had been out, so
    // an ask a second old was taken as stale after any quiet spell, and
    // sends at the away rate met the person's rate while a call program
    // took its seconds to say no.
    #[test]
    fn an_ask_begun_after_a_quiet_spell_is_stale_only_once_it_has_been_out_too_long() {
        use std::sync::mpsc;
        let (asked, asking) = mpsc::channel();
        let (answer, answering) = mpsc::channel();
        let presence = Slow {
            asked,
            answer: answering,
        };
        let rates = Rates {
            here: RATE,
            away: Some(12 * RATE),
        };
        let pace = Arc::new(Pace::new(rates, Box::new(presence)));
        answer.send(false).expect("the pace holds the person asked");
        assert_eq!(pace.owed_at(1, at(0)), Duration::ZERO);
        asking.recv().expect("the first send asks");
        // Half a minute with nothing to send, then a link asks and its
        // answer is slow to come.
        let slow = thread::spawn({
            let pace = Arc::clone(&pace);
            move || pace.owed_at(1, at(30))
        });
        asking.recv().expect("a link asks again");
        // A second into that ask the last answer still holds: away, so a
        // minute's worth at the away rate goes on the second's worth the
        // quiet earned, and the next waits out the rest of that minute.
        assert_eq!(
            (pace.owed_at(12 * RATE, at(31)), pace.owed_at(1, at(31))),
            (Duration::ZERO, at(59)),
            "an ask a second old says nothing against the last answer"
        );
        // Sixteen seconds into it, it can't tell: the person is taken as
        // there, at their rate, whose allowance begins empty.
        assert_eq!(
            (pace.owed_at(RATE, at(46)), pace.owed_at(1, at(46))),
            (Duration::ZERO, at(60)),
            "an ask out that long leaves the line the person's"
        );
        answer.send(true).expect("the link waits on its answer");
        slow.join().expect("the link that asked");
    }

    // Round council-20261204T160207924-000019: a no was trusted as long as
    // a yes, so a call begun just after one met half a minute of sends at
    // the away rate.
    #[test]
    fn a_call_program_saying_no_is_asked_again_sooner_than_one_saying_a_call_is_on() {
        let dir = tempfile::tempdir().expect("a folder");
        let asked = dir.path().join("asked");
        let (shell, record) = (shell(), asked.display().to_string());
        let counted = || fs::read_to_string(&asked).map_or(0, |text| text.lines().count());
        let began = Instant::now();
        let later = |seconds| began + Duration::from_secs(seconds);

        let no = r#"echo asked >> "$1"; exit 1"#;
        let mut none_on = calling(&[shell.as_str(), "-c", no, "call", record.as_str()]);
        assert!(!none_on.here_by(|| began));
        assert!(!none_on.here_by(|| later(4)));
        assert_eq!(counted(), 1, "a no holds four seconds on");
        assert!(!none_on.here_by(|| later(6)));
        assert_eq!(counted(), 2, "a no is asked again six seconds on");

        fs::remove_file(&asked).expect("the count begun again");
        let yes = r#"echo asked >> "$1"; exit 0"#;
        let mut one_on = calling(&[shell.as_str(), "-c", yes, "call", record.as_str()]);
        assert!(one_on.here_by(|| began));
        assert!(one_on.here_by(|| later(6)));
        assert_eq!(counted(), 1, "a call on is taken as on for half a minute");
        assert!(one_on.here_by(|| later(31)));
        assert_eq!(counted(), 2, "and asked again past it");
    }

    // Round judge-20261204T173654299-000004: the seconds to a no's next
    // ask ran from when the ask began, so a call program that took that
    // long to say no was run again as soon as it answered, each run
    // holding the asking link's files.
    #[test]
    fn a_call_program_slow_to_say_no_is_asked_again_only_after_its_answer_has_held() {
        let dir = tempfile::tempdir().expect("a folder");
        let asked = dir.path().join("asked");
        let (shell, record) = (shell(), asked.display().to_string());
        let counted = || fs::read_to_string(&asked).map_or(0, |text| text.lines().count());
        let began = Instant::now();
        let later = |seconds| began + Duration::from_secs(seconds);
        let no = r#"echo asked >> "$1"; exit 1"#;
        let mut none_on = calling(&[shell.as_str(), "-c", no, "call", record.as_str()]);

        // A clock that reads six seconds on once the ask has begun, as
        // one would whose call program took six seconds to answer.
        let read = std::cell::Cell::new(false);
        let slow = || if read.replace(true) { later(6) } else { began };
        assert!(!none_on.here_by(slow));
        assert!(!none_on.here_by(|| later(10)));
        assert_eq!(counted(), 1, "its no holds four seconds after it came");
        assert!(!none_on.here_by(|| later(11)));
        assert_eq!(counted(), 2, "and is asked again five seconds after");
    }

    /// How long a test waits on what should come at once before it fails
    /// rather than hang.
    const GUARD: Duration = Duration::from_secs(30);

    /// A pipe made in `folder` for a call program to write to. Its name
    /// comes with whether the program has begun, set once it writes a
    /// line, and with all it wrote, sent once every hand that held the
    /// pipe open has let go: a process left running holds it, so nothing
    /// comes while one is.
    fn pipe_in(folder: &Path) -> (String, Arc<AtomicBool>, std::sync::mpsc::Receiver<String>) {
        let pipe = folder.join("pipe");
        let made = Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "the pipe is made");
        let began = Arc::new(AtomicBool::new(false));
        let (writing, written) = std::sync::mpsc::channel();
        let (reading, wrote) = (pipe.clone(), Arc::clone(&began));
        thread::spawn(move || {
            let mut pipe = BufReader::new(fs::File::open(reading).expect("the pipe opens"));
            let mut all = String::new();
            let _ = pipe.read_line(&mut all);
            wrote.store(true, Ordering::SeqCst);
            let _ = pipe.read_to_string(&mut all);
            let _ = writing.send(all);
        });
        (pipe.display().to_string(), began, written)
    }

    /// A call program that starts a long sleep holding the pipe named as
    /// its first word, says it began, then does `last`.
    fn leaving_a_sleep(pipe: &str, last: &str) -> Vec<String> {
        let script = format!("exec 3>\"$1\"; sleep 600 >&3 3>&- & echo began >&3; {last}");
        [shell().as_str(), "-c", script.as_str(), "call", pipe]
            .map(str::to_owned)
            .to_vec()
    }

    #[test]
    fn what_a_call_program_left_running_is_stopped_once_it_answers() {
        let dir = tempfile::tempdir().expect("a folder");
        let (pipe, _, written) = pipe_in(dir.path());
        let call = leaving_a_sleep(&pipe, "exit 1");
        assert!(!call_on(&call, |_| false), "its no is still its answer");
        assert_eq!(
            written.recv_timeout(GUARD).as_deref(),
            Ok("began\n"),
            "the sleep it left still holds the pipe"
        );
    }

    #[test]
    fn a_call_program_that_hangs_is_stopped_with_all_it_started_and_counts_as_a_call() {
        let dir = tempfile::tempdir().expect("a folder");
        let (pipe, began, written) = pipe_in(dir.path());
        let call = leaving_a_sleep(&pipe, "wait");
        // Given up on once it has begun, whatever time that took.
        assert!(
            call_on(&call, |_| began.load(Ordering::SeqCst)),
            "a program given up on counts as a call"
        );
        assert_eq!(
            written.recv_timeout(GUARD).as_deref(),
            Ok("began\n"),
            "the sleep it started still holds the pipe"
        );
    }

    #[test]
    fn a_pace_file_not_there_is_refused_by_its_name() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("pace.json");
        let refused = Settings::read(&file).expect_err("no file");
        assert_eq!(refused.kind(), io::ErrorKind::NotFound);
        assert!(
            refused.to_string().contains(&file.display().to_string()),
            "it names the file: {refused}"
        );
    }
}
