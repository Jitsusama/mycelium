//! An ask's receipt: what became of the answers to one ask, read from the
//! messages the node keeps after it, a sentence a step, so whoever
//! answered sees an answer reach a cell, or sees that none has yet,
//! rather than hoping it did. The fields it reads are the omni ask
//! record's (omni.ask/1), which the node keeps as each sender wrote them.
//!
//! A message is in the ask's thread when it answers (`re`) the ask, or
//! answers an answer to it, as a cell's `heard` and `replies` do. A watch
//! after the ask holds only what came later, so who asked isn't read: the
//! receipt is whole once any cell says it heard an answer, as the
//! steward's own `heard` closes an ask to the person.

use jiff::tz::TimeZone;

use crate::record::Message;

/// Where an ask's answers stand, each later one further along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stands {
    /// Nothing has answered it; a proposal alone answers nothing.
    Open,
    /// An answer is given that no cell has said it heard.
    Answered,
    /// A cell has said it heard an answer.
    Heard,
    /// It is settled or withdrawn, so nothing more is wanted of it.
    Ended,
}

impl Stands {
    /// Whether a receipt followed has nothing more to wait for.
    #[must_use]
    pub fn done(self) -> bool {
        false
    }

    /// What a receipt read once says last, where something still waits.
    #[must_use]
    pub fn waiting(self) -> Option<&'static str> {
        None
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
pub fn thread<'a>(_ask: &str, _later: &'a [Message]) -> Vec<&'a Message> {
    Vec::new()
}

/// The receipt of `ask` that `later`, the messages kept after it, give,
/// each time told in `zone`.
#[must_use]
pub fn receipt(_ask: &str, _later: &[Message], _zone: &TimeZone) -> Receipt {
    Receipt {
        steps: Vec::new(),
        stands: Stands::Open,
    }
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
            super::receipt(ASK, &[settled], &TimeZone::UTC).steps,
            ["F0BKO3 settled it at Tue 19:51."],
            "a settling ends it too"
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
        let read = read(&[reply]);
        assert!(
            read.steps[0].chars().all(|each| !each.is_control()),
            "no control character reaches the terminal: {:?}",
            read.steps
        );
        assert!(!read.steps[0].contains('\n'), "a step is one line");
    }
}
