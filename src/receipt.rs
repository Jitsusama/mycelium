//! An ask's receipt: what became of the answers to one ask, read from the
//! messages the node keeps after it, a sentence a step, so whoever
//! answered sees an answer reach a cell, or sees that none has yet,
//! rather than hoping it did. The fields it reads are the omni ask
//! record's (omni.ask/1), which the node keeps as each sender wrote them.
//!
//! A message is in the ask's thread when it answers (`re`) the ask, or
//! answers an answer to it, as a cell's `heard` and `replies` do, or
//! replaces it (`supersedes`), which ends it. A watch after the ask holds
//! only what came later, so who asked isn't read: the receipt is whole
//! once any cell says it heard an answer, as the steward's own `heard`
//! closes an ask to the person. For the same reason a question put on the
//! ask, as its asker asking after it, is told by its intent rather than
//! its sender, and answers nothing.
//!
//! Long because its tests sit beside it: each case of a thread's order
//! and of how long a follow keeps an early message reads best next to the
//! fold it pins. The code itself is under 380 lines.

use jiff::tz::TimeZone;
use serde_json::Value;

use crate::forage::one_line;
use crate::record::{Intent, Message};
use crate::unanswered::short_id;

/// Where an ask's answers stand, each later one further along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stands {
    /// Nothing has answered it; a proposal alone answers nothing.
    Open,
    /// An answer is given that no cell has said it heard.
    Answered,
    /// A cell has said it heard an answer.
    Heard,
    /// It is settled, withdrawn, merged or replaced, so nothing more is
    /// wanted of it.
    Ended,
}

impl Stands {
    /// Whether a receipt followed has nothing more to wait for.
    #[must_use]
    pub fn done(self) -> bool {
        self >= Self::Heard
    }

    /// What a receipt read once says last, where something still waits.
    #[must_use]
    pub fn waiting(self) -> Option<&'static str> {
        match self {
            Self::Open => Some("Nothing has answered it yet."),
            Self::Answered => Some("No cell has said it heard an answer yet."),
            Self::Heard | Self::Ended => None,
        }
    }
}

/// An ask's receipt, as far as its thread goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// A sentence a step, oldest first.
    pub steps: Vec<String>,
    /// Where it stands after them.
    pub stands: Stands,
}

/// The messages of `ask`'s thread among `later`, oldest first.
#[must_use]
pub fn thread<'a>(ask: &str, later: &'a [Message]) -> Vec<&'a Message> {
    walked(ask, later)
        .into_iter()
        .map(|(message, _)| message)
        .collect()
}

/// How long after it came a followed receipt keeps a message that answers
/// something it hasn't seen. A heard or a reply crosses a link ahead of
/// its answer by seconds, so ten minutes waits that out many times over,
/// while a long follow holds only the realm's last minutes.
const LINGERS: jiff::SignedDuration = jiff::SignedDuration::from_secs(600);

/// What a followed receipt holds of what it has heard: the thread, and
/// what may yet join it, any message answering something that came no
/// more than [`LINGERS`] ago, since a heard or a plain reply can cross a
/// link ahead of the answer it names. How long ago is told by the
/// reader's clock, by when each message came, never by the date its
/// sender wrote, so no sender's clock, fast, slow or unreadable, lets one
/// go early or keeps one for good.
#[derive(Debug, Default)]
pub struct Follow {
    /// The messages kept, in the order heard.
    messages: Vec<Message>,
    /// When each of [`Self::messages`] came, beside it.
    came: Vec<jiff::Timestamp>,
}

impl Follow {
    /// Starts over from `messages`, the node's whole answer, heard at `now`.
    pub fn restart(&mut self, ask: &str, messages: Vec<Message>, now: jiff::Timestamp) {
        self.came = vec![now; messages.len()];
        self.messages = messages;
        self.keep(ask, now);
    }

    /// Takes `message`, heard at `now`.
    pub fn take(&mut self, ask: &str, message: Message, now: jiff::Timestamp) {
        self.messages.push(message);
        self.came.push(now);
        self.keep(ask, now);
    }

    /// The messages kept, in the order heard.
    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// Lets go of all but the thread and what may yet join it, at `now`.
    fn keep(&mut self, ask: &str, now: jiff::Timestamp) {
        let threaded: Vec<String> = thread(ask, &self.messages)
            .iter()
            .map(|message| message.id.clone())
            .collect();
        let (messages, came): (Vec<Message>, Vec<jiff::Timestamp>) =
            std::mem::take(&mut self.messages)
                .into_iter()
                .zip(std::mem::take(&mut self.came))
                .filter(|(message, came)| {
                    threaded.contains(&message.id)
                        || (message.re.is_some() && now.duration_since(*came) <= LINGERS)
                })
                .unzip();
        self.messages = messages;
        self.came = came;
    }
}

/// Whether `message` carries the omni ask record's `field`, as anything
/// but null or false.
fn marked(message: &Message, field: &str) -> bool {
    message
        .rest
        .get(field)
        .is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)))
}

/// The receipt of `ask` that `later`, the messages kept after it, give,
/// each time told in `zone`.
#[must_use]
pub fn receipt(ask: &str, later: &[Message], zone: &TimeZone) -> Receipt {
    let mut stands = Stands::Open;
    let mut steps = Vec::new();
    for (message, step) in walked(ask, later) {
        stands = stands.max(step.stands());
        steps.push(sentence(message, step, zone));
    }
    Receipt { steps, stands }
}

/// What a message of an ask's thread is to it, by the omni ask record's
/// fields: one to the ask itself (`re` it) is a proposal, an answer, or
/// what moves the ask along; one to an answer is a cell hearing it or
/// replying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// An answer proposed, which answers nothing until confirmed.
    Proposed,
    /// An answer, with `answers`, or a plain reply, as asks are answered
    /// on the mesh today.
    Answered,
    /// A question put on the ask, the asker's own asking after it
    /// included, which answers nothing.
    Asked,
    /// A cell took an answer into a turn.
    Heard,
    /// A cell's reply to an answer.
    Replied,
    /// Nothing more is wanted.
    Settled,
    /// It no longer applies.
    Withdrawn,
    /// Its date moved.
    Redated,
    /// The steward placed it in the person's list.
    Ranked,
    /// The steward merged it into another ask, which answers for it.
    Merged,
    /// Its sender replaced it with another message.
    Replaced,
}

impl Step {
    /// What `message` is to `ask`'s thread, where `answers` are the
    /// answers found before it, or nothing where it isn't in it. A
    /// `heard` or `replies` names an answer, never the ask.
    fn of(ask: &str, answers: &[&str], message: &Message) -> Option<Self> {
        // A message that replaces the ask answers something else, if
        // anything, so it is read before `re`.
        if message.supersedes.as_deref() == Some(ask) {
            return Some(Self::Replaced);
        }
        let re = message.re.as_deref()?;
        let set = |field: &str| marked(message, field);
        if answers.contains(&re) {
            return Some(if set("heard") {
                Self::Heard
            } else {
                Self::Replied
            });
        }
        if re != ask || set("heard") || set("replies") {
            return None;
        }
        Some(if set("proposes") {
            Self::Proposed
        } else if set("settles") {
            Self::Settled
        } else if set("withdraws") {
            Self::Withdrawn
        } else if set("redated") {
            Self::Redated
        } else if set("mergedInto") {
            Self::Merged
        } else if set("rank") {
            Self::Ranked
        } else if message.intent == Some(Intent::Question) {
            Self::Asked
        } else {
            Self::Answered
        })
    }

    /// Where it leaves the ask, at least.
    fn stands(self) -> Stands {
        match self {
            Self::Proposed | Self::Asked | Self::Replied | Self::Redated | Self::Ranked => {
                Stands::Open
            }
            Self::Answered => Stands::Answered,
            Self::Heard => Stands::Heard,
            Self::Settled | Self::Withdrawn | Self::Merged | Self::Replaced => Stands::Ended,
        }
    }
}

/// Each message of `ask`'s thread among `later`, in the order sent, with
/// what it is to it. A heard can cross a link ahead of the answer it
/// names, so every answer is found before anything is read against them,
/// and the steps go by when each was sent rather than when it came.
fn walked<'a>(ask: &str, later: &'a [Message]) -> Vec<(&'a Message, Step)> {
    let answers: Vec<&str> = later
        .iter()
        .filter(|message| Step::of(ask, &[], message) == Some(Step::Answered))
        .map(|message| message.id.as_str())
        .collect();
    let mut found: Vec<(&Message, Step)> = later
        .iter()
        .filter_map(|message| Step::of(ask, &answers, message).map(|step| (message, step)))
        .collect();
    found.sort_by_key(|(message, _)| message.at.parse::<jiff::Timestamp>().ok());
    found
}

/// `message`, which is `step` to its ask, as a sentence, its time told
/// in `zone`.
fn sentence(message: &Message, step: Step, zone: &TimeZone) -> String {
    let from = one_line(&message.from);
    let at = clock(&message.at, zone);
    let id = one_line(short_id(&message.id));
    let rest = &message.rest;
    // A field the message doesn't carry reads as null, as a JSON value's
    // own index gives, since the map's own would panic.
    let get = |name: &str| rest.get(name).unwrap_or(&Value::Null);
    match step {
        Step::Proposed => {
            let what = chosen(&Value::Object(rest.clone())).unwrap_or("an answer".to_owned());
            format!("{from} proposed {what} at {at} ({id}).")
        }
        Step::Answered => match rest.get("answers") {
            Some(answers) => {
                let what = chosen(answers)
                    .map(|what| format!(" {what}"))
                    .unwrap_or_default();
                let face = field(answers, "face").map(|face| format!(" from {face}"));
                let confirms = answers["confirms"]
                    .as_str()
                    .map(|proposal| format!(", confirming {}", one_line(short_id(proposal))));
                let (face, confirms) = (face.unwrap_or_default(), confirms.unwrap_or_default());
                format!("{from} answered{what} at {at}{face}{confirms} ({id}).")
            }
            None => ended(
                &format!("{from} answered at {at} ({id})"),
                &says(&message.text),
            ),
        },
        Step::Heard => {
            let answer = one_line(short_id(message.re.as_deref().unwrap_or_default()));
            format!("{from} heard {answer} at {at}.")
        }
        Step::Replied => ended(&format!("{from} replied at {at}"), &says(&message.text)),
        Step::Settled => format!("{from} settled it at {at}."),
        Step::Withdrawn => {
            let withdraws = get("withdraws");
            let taking = field(withdraws, "default").map(|taken| format!(", taking \"{taken}\""));
            let head = format!("{from} withdrew it at {at}{}", taking.unwrap_or_default());
            ended(&head, &field(withdraws, "why").unwrap_or_default())
        }
        Step::Redated => {
            let redated = get("redated");
            let was = field(redated, "was").unwrap_or("no date".to_owned());
            let now = field(redated, "now").unwrap_or("no date".to_owned());
            let head = format!("{from} moved its date from {was} to {now} at {at}");
            ended(&head, &field(redated, "why").unwrap_or_default())
        }
        Step::Asked => ended(
            &format!("{from} asked about it at {at}"),
            &says(&message.text),
        ),
        Step::Ranked => format!(
            "{from} ranked it {} at {at}.",
            one_line(&get("rank").to_string())
        ),
        Step::Merged => {
            let into = get("mergedInto").as_str().map_or("another ask", short_id);
            format!("{from} merged it into {} at {at}.", one_line(into))
        }
        Step::Replaced => format!("{from} replaced it with {id} at {at}."),
    }
}

/// `head` ending a sentence, with `said` after a colon where there is
/// any, and a full stop unless it already ends one.
fn ended(head: &str, said: &str) -> String {
    if said.is_empty() {
        return format!("{head}.");
    }
    let stop = if said.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!("{head}: {said}{stop}")
}

/// The choice or the words `record` gives, quoted, where it gives one.
fn chosen(record: &Value) -> Option<String> {
    field(record, "choice")
        .or_else(|| field(record, "words"))
        .filter(|what| !what.is_empty())
        .map(|what| format!("\"{what}\""))
}

/// `record`'s text field `name`, drawn on one line, where it has one.
fn field(record: &Value, name: &str) -> Option<String> {
    record.get(name).and_then(Value::as_str).map(says)
}

/// `text` drawn on one line and safe, each line it held trimmed and
/// joined by a space, blank ones dropped.
fn says(text: &str) -> String {
    // Drawn safe before it is trimmed, so a line of controls alone counts
    // as blank.
    let lines: Vec<String> = text
        .lines()
        .map(|line| one_line(line).trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    lines.join(" ")
}

/// When `at` was, its day and time in `zone`, or `at` as it is drawn
/// safe where it reads as no time.
fn clock(at: &str, zone: &TimeZone) -> String {
    at.parse::<jiff::Timestamp>().map_or_else(
        |_| one_line(at),
        |at| at.to_zoned(zone.clone()).strftime("%a %H:%M").to_string(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The ask every case reads the receipt of.
    const ASK: &str = "1796170000000-F0BKO3-1-2f95756a";

    /// A message `id` from `from` at `at` (19:00 plus that many minutes,
    /// on Tue 1 Dec), answering `re`, saying `text`, with the omni ask
    /// record's `fields`.
    fn said(id: &str, from: &str, at: u8, re: &str, text: &str, fields: &Value) -> Message {
        let mut message = json!({
            "id": id,
            "at": format!("2026-12-01T19:{at:02}:00Z"),
            "from": from,
            "groups": ["peer.f0bko3"],
            "text": text,
            "re": re,
        });
        if let (Some(message), Some(fields)) = (message.as_object_mut(), fields.as_object()) {
            message.extend(fields.clone());
        }
        serde_json::from_value(message).expect("a message")
    }

    /// When a follow keeps what it has heard, just after the last message
    /// a follow case here sends.
    const NOW: jiff::Timestamp = jiff::Timestamp::constant(1_796_154_360, 0);

    /// 19:00 plus `minutes` on Tue 1 Dec, as [`said`] dates a message.
    fn minute(minutes: i64) -> jiff::Timestamp {
        jiff::Timestamp::from_second(1_796_151_600 + minutes * 60).expect("a time")
    }

    /// What `follow` keeps, by id, in the order heard.
    fn ids(follow: &Follow) -> Vec<&str> {
        follow
            .messages()
            .iter()
            .map(|message| message.id.as_str())
            .collect()
    }

    /// The receipt of [`ASK`] that `later` gives, its times in UTC.
    fn read(later: &[Message]) -> Receipt {
        receipt(ASK, later, &TimeZone::UTC)
    }

    #[test]
    fn a_receipt_says_each_step_of_an_answer_a_sentence_each() {
        let later = [
            said(
                "1-WCJQSG-1-aaaa0001",
                "WCJQSG",
                40,
                ASK,
                "Keep it",
                &json!({"proposes": true, "choice": "Keep It"}),
            ),
            said(
                "1-KELP01-1-aaaa0002",
                "KELP01",
                41,
                "1-x-1-other",
                "elsewhere",
                &json!({}),
            ),
            said(
                "1-launcher-1-aaaa0003",
                "launcher",
                42,
                ASK,
                "Keep It",
                &json!({"answers": {"choice": "Keep It", "face": "For You",
                                     "confirms": "1-WCJQSG-1-aaaa0001"}}),
            ),
            said(
                "1-F0BKO3-1-aaaa0004",
                "F0BKO3",
                43,
                "1-launcher-1-aaaa0003",
                "heard",
                &json!({"heard": true}),
            ),
            said(
                "1-F0BKO3-1-aaaa0005",
                "F0BKO3",
                44,
                "1-launcher-1-aaaa0003",
                "Kept.\nIt stays as it is.",
                &json!({"replies": true}),
            ),
        ];
        assert_eq!(
            read(&later),
            Receipt {
                steps: vec![
                    "WCJQSG proposed \"Keep It\" at Tue 19:40 (aaaa0001).".to_owned(),
                    "launcher answered \"Keep It\" at Tue 19:42 from For You, confirming \
                     aaaa0001 (aaaa0003)."
                        .to_owned(),
                    "F0BKO3 heard aaaa0003 at Tue 19:43.".to_owned(),
                    "F0BKO3 replied at Tue 19:44: Kept. It stays as it is.".to_owned(),
                ],
                stands: Stands::Heard,
            },
            "each step of the thread is a sentence, and what isn't in it is left out"
        );
        let ids: Vec<&str> = thread(ASK, &later).iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "1-WCJQSG-1-aaaa0001",
                "1-launcher-1-aaaa0003",
                "1-F0BKO3-1-aaaa0004",
                "1-F0BKO3-1-aaaa0005"
            ],
            "the thread is what answers the ask or an answer to it"
        );
    }

    #[test]
    fn a_receipt_waits_until_a_cell_hears_an_answer() {
        let proposed = said(
            "1-WCJQSG-1-aaaa0001",
            "WCJQSG",
            40,
            ASK,
            "Keep it",
            &json!({"proposes": true, "words": "keep it\nas it is"}),
        );
        let alone = read(std::slice::from_ref(&proposed));
        assert_eq!(
            (alone.stands, alone.stands.waiting(), alone.stands.done()),
            (Stands::Open, Some("Nothing has answered it yet."), false),
            "a proposal alone answers nothing"
        );
        assert_eq!(
            alone.steps,
            ["WCJQSG proposed \"keep it as it is\" at Tue 19:40 (aaaa0001)."],
            "a proposal's words are drawn on one line"
        );
        let answered = [
            proposed,
            said(
                "1-WCJQSG-1-aaaa0002",
                "WCJQSG",
                45,
                ASK,
                "Joel: keep it",
                &json!({}),
            ),
            said(
                "1-KELP01-1-aaaa0003",
                "KELP01",
                46,
                "1-WCJQSG-1-aaaa0001",
                "heard",
                &json!({"heard": true}),
            ),
        ];
        let read = read(&answered);
        assert_eq!(
            read.steps[1], "WCJQSG answered at Tue 19:45 (aaaa0002): Joel: keep it.",
            "a plain reply to the ask answers it, as asks are answered today"
        );
        assert_eq!(
            (read.stands, read.stands.waiting(), read.stands.done()),
            (
                Stands::Answered,
                Some("No cell has said it heard an answer yet."),
                false
            ),
            "hearing a proposal isn't hearing an answer"
        );
    }

    #[test]
    fn a_settled_or_withdrawn_ask_ends_its_receipt() {
        let withdrawn = said(
            "1-F0BKO3-1-aaaa0001",
            "F0BKO3",
            50,
            ASK,
            "withdrawn",
            &json!({"withdraws": {"why": "due passed", "default": "Keep It"}}),
        );
        let read = read(&[withdrawn]);
        assert_eq!(
            read.steps,
            ["F0BKO3 withdrew it at Tue 19:50, taking \"Keep It\": due passed."],
            "a withdrawal says why and which choice it took"
        );
        assert_eq!(
            (read.stands, read.stands.waiting(), read.stands.done()),
            (Stands::Ended, None, true),
            "nothing more is waited for"
        );
        let settled = said(
            "1-F0BKO3-1-aaaa0002",
            "F0BKO3",
            51,
            ASK,
            "done",
            &json!({"settles": true}),
        );
        assert_eq!(
            receipt(ASK, &[settled], &TimeZone::UTC).steps,
            ["F0BKO3 settled it at Tue 19:51."],
            "a settling ends it too"
        );
    }

    #[test]
    fn an_ask_replaced_or_merged_ends_its_receipt() {
        let replaced = said(
            "1-F0BKO3-1-aaaa0005",
            "F0BKO3",
            52,
            "1-x-1-other",
            "asked afresh",
            &json!({"supersedes": ASK, "intent": "question"}),
        );
        let read = read(&[replaced]);
        assert_eq!(
            (read.steps.as_slice(), read.stands),
            (
                ["F0BKO3 replaced it with aaaa0005 at Tue 19:52.".to_owned()].as_slice(),
                Stands::Ended
            ),
            "an ask its sender replaced waits for nothing more"
        );
        let merged = said(
            "1-WCJQSG-1-aaaa0006",
            "WCJQSG",
            53,
            ASK,
            "merged",
            &json!({"mergedInto": "1-WCJQSG-1-aaaa0007"}),
        );
        let read = receipt(ASK, &[merged], &TimeZone::UTC);
        assert_eq!(
            (read.steps.as_slice(), read.stands),
            (
                ["WCJQSG merged it into aaaa0007 at Tue 19:53.".to_owned()].as_slice(),
                Stands::Ended
            ),
            "an ask merged into another is that one's to answer"
        );
    }

    #[test]
    fn a_question_on_the_ask_answers_nothing_nor_does_hearing_it() {
        let asked = said(
            "1-F0BKO3-1-aaaa0008",
            "F0BKO3",
            54,
            ASK,
            "any word?",
            &json!({"intent": "question"}),
        );
        let heard = said(
            "1-WCJQSG-1-aaaa0009",
            "WCJQSG",
            55,
            "1-F0BKO3-1-aaaa0008",
            "heard",
            &json!({"heard": true}),
        );
        let read = read(&[asked, heard]);
        assert_eq!(
            (read.steps.as_slice(), read.stands),
            (
                ["F0BKO3 asked about it at Tue 19:54: any word?".to_owned()].as_slice(),
                Stands::Open
            ),
            "a question asked on the ask, the asker's own included, is no answer"
        );
    }

    #[test]
    fn a_receipt_draws_what_a_cell_wrote_on_one_line_and_safe() {
        let reply = said(
            "1-x-1-aaaa0001",
            "KELP\u{1b}[2J01",
            40,
            ASK,
            "ok\u{7}\r\nfine",
            &json!({}),
        );
        let proposal = said(
            "1-x-1-\u{1b}[2Jaa",
            "KELP01",
            41,
            ASK,
            "",
            &json!({"proposes": true}),
        );
        let read = read(&[reply, proposal]);
        // A receipt that said nothing would pass the checks below.
        assert_eq!(read.steps.len(), 2, "each message is a step");
        for step in &read.steps {
            assert!(
                step.chars().all(|each| !each.is_control()),
                "no control character reaches the terminal, an id's included: {step:?}"
            );
            assert!(!step.contains('\n'), "a step is one line");
        }
    }

    #[test]
    fn a_heard_ahead_of_its_answer_is_in_its_thread_in_the_order_sent() {
        let heard = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            43,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        let answer = said(
            "1-launcher-1-aaaa0003",
            "launcher",
            42,
            ASK,
            "Keep It",
            &json!({}),
        );
        let read = read(&[heard, answer]);
        assert_eq!(
            (read.steps, read.stands),
            (
                vec![
                    "launcher answered at Tue 19:42 (aaaa0003): Keep It.".to_owned(),
                    "F0BKO3 heard aaaa0003 at Tue 19:43.".to_owned(),
                ],
                Stands::Heard
            ),
            "a heard that crossed a link ahead of its answer still hears it"
        );
    }

    #[test]
    fn a_follow_keeps_what_may_yet_join_the_thread_for_ten_minutes() {
        let stale = said(
            "1-x-1-aaaa0002",
            "KELP01",
            34,
            "1-x-1-older",
            "heard",
            &json!({"heard": true}),
        );
        let early = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            43,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        let unthreaded = said(
            "1-x-1-aaaa0005",
            "KELP01",
            44,
            "1-x-1-other",
            "no",
            &json!({}),
        );
        let mut elsewhere = said("1-x-1-aaaa0007", "KELP01", 45, "", "news", &json!({}));
        let answer = said(
            "1-launcher-1-aaaa0006",
            "launcher",
            45,
            ASK,
            "yes",
            &json!({}),
        );
        elsewhere.re = None;
        let mut follow = Follow::default();
        follow.take(ASK, stale, minute(34));
        for message in [early, unthreaded, elsewhere, answer] {
            follow.take(ASK, message, minute(45));
        }
        assert_eq!(
            ids(&follow),
            [
                "1-F0BKO3-1-aaaa0004",
                "1-x-1-aaaa0005",
                "1-launcher-1-aaaa0006"
            ],
            "an answer to something not yet come is kept for ten minutes past it, and one \
             older than that, or answering nothing, goes"
        );
    }

    #[test]
    fn a_message_dated_ahead_never_lets_an_early_heard_go() {
        let early = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            43,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        let mut ahead = said(
            "1-x-1-aaaa0008",
            "KELP01",
            44,
            "1-x-1-other",
            "no",
            &json!({}),
        );
        // A sender's clock a month fast, or a message held that long.
        ahead.at = "2027-01-01T00:00:00Z".to_owned();
        let mut follow = Follow::default();
        follow.take(ASK, early, NOW);
        follow.take(ASK, ahead, NOW);
        assert_eq!(
            ids(&follow),
            ["1-F0BKO3-1-aaaa0004", "1-x-1-aaaa0008"],
            "a sender's clock never ends the wait for an answer still to come"
        );
    }

    #[test]
    fn a_heard_from_a_slow_clock_waits_for_its_answer() {
        // A cell whose clock runs forty minutes slow.
        let heard = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            3,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        let between = said(
            "1-x-1-aaaa0005",
            "KELP01",
            44,
            "1-x-1-other",
            "no",
            &json!({}),
        );
        let answer = said(
            "1-launcher-1-aaaa0003",
            "launcher",
            45,
            ASK,
            "yes",
            &json!({}),
        );
        let mut follow = Follow::default();
        follow.take(ASK, heard, minute(43));
        follow.take(ASK, between, minute(44));
        follow.take(ASK, answer, minute(45));
        assert_eq!(
            read(follow.messages()).stands,
            Stands::Heard,
            "a heard waits for its answer by when it came, whatever its sender's clock said"
        );
    }

    #[test]
    fn a_heard_whose_date_reads_as_no_time_waits_for_its_answer() {
        let mut heard = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            43,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        heard.at = "soon".to_owned();
        let answer = said(
            "1-launcher-1-aaaa0003",
            "launcher",
            42,
            ASK,
            "yes",
            &json!({}),
        );
        let mut follow = Follow::default();
        follow.take(ASK, heard, NOW);
        follow.take(ASK, answer, NOW);
        assert_eq!(
            read(follow.messages()).stands,
            Stands::Heard,
            "a heard dated in words no clock reads still waits for its answer"
        );
    }

    #[test]
    fn a_message_dated_ahead_goes_ten_minutes_after_it_came() {
        let mut ahead = said(
            "1-x-1-aaaa0008",
            "KELP01",
            44,
            "1-x-1-other",
            "no",
            &json!({}),
        );
        ahead.at = "2027-01-01T00:00:00Z".to_owned();
        let early = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            56,
            "1-launcher-1-aaaa0003",
            "heard",
            &json!({"heard": true}),
        );
        let mut follow = Follow::default();
        follow.take(ASK, ahead, minute(45));
        follow.take(ASK, early, minute(56));
        assert_eq!(
            ids(&follow),
            ["1-F0BKO3-1-aaaa0004"],
            "a follow holds no more than its last ten minutes, whatever a sender's clock said"
        );
    }

    #[test]
    fn a_plain_reply_followed_ahead_of_its_answer_joins_the_thread_once_it_comes() {
        let reply = said(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            43,
            "1-launcher-1-aaaa0003",
            "Kept.",
            &json!({}),
        );
        let answer = said(
            "1-launcher-1-aaaa0003",
            "launcher",
            42,
            ASK,
            "yes",
            &json!({}),
        );
        let mut follow = Follow::default();
        follow.take(ASK, reply, NOW);
        follow.take(ASK, answer, NOW);
        assert_eq!(
            read(follow.messages()).steps,
            [
                "launcher answered at Tue 19:42 (aaaa0003): yes.",
                "F0BKO3 replied at Tue 19:43: Kept."
            ],
            "a plain reply that crossed ahead of its answer is a step once the answer comes"
        );
    }
}
