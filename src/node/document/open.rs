//! What a quest's documents say is open, read from a document's text
//! for the quest's open view ([`super::Documents`]): its stage, the
//! first line of each item it leaves unticked, and of a README the
//! first paragraph of its Summary. Each is the document's own writing
//! and is said to any cell of the realm, so each is one line, cut
//! short, and none shaped like a token is said: an item or a Summary
//! holding such a shape is dropped whole and before any cut, so no cut
//! leaves part of one.

use std::fs;

use serde_json::Value;

use super::{Missing, Sent, Text, marked_home, shape_of, text_of};
use crate::forage;
use crate::record::{Session, State};
use crate::wire::{Holder, Kept, Open, OpenItem, Opened};

/// The most bytes of items an open view says, each counted with the
/// heading over it: little enough that the view written out, each of
/// its letters escaped, is within what a link answers in one line.
const OPEN_MOST: usize = 96 * 1024;

/// What one item of an open view counts toward [`OPEN_MOST`] past its
/// own letters and its heading's: the words the wire says it in.
const ITEM_COSTS: usize = 64;

/// The most letters said of one item, and of the heading over it.
pub(super) const LINE_MOST: usize = 160;

/// The most letters said of a README's Summary.
pub(super) const SUMMARY_MOST: usize = 600;

/// The most sessions an open view names as working on its quest.
pub(super) const HOLDERS_MOST: usize = 64;

/// The most letters said of a holder's address, and of its machine.
const NAME_MOST: usize = 64;

/// The sessions `sessions`, each of which works on one quest, as that
/// quest's open view names them, and whether more stood open than the
/// view says, as `more` said before them: those that run still before
/// those ended, then by address, [`HOLDERS_MOST`] at most. Each is its
/// address and machine, cut and on one line, how it stands, since when
/// where that reads as a time, and when its last turn ended where its
/// presence says a time for it: never when it was last heard, which is
/// no word of whether it works. One whose address or machine holds
/// something shaped like a token isn't named.
pub(super) fn holders(sessions: &[&Session], more: bool) -> (Vec<Holder>, bool) {
    let timed = |said: Option<&str>| {
        said.filter(|said| said.parse::<jiff::Timestamp>().is_ok())
            .map(str::to_owned)
    };
    let named = |said: &str| cut(said, NAME_MOST).0;
    let mut held: Vec<Holder> = (sessions.iter())
        .filter(|session| {
            shape_of(&session.address).is_none() && shape_of(&session.machine).is_none()
        })
        .map(|session| Holder {
            address: named(&session.address),
            machine: named(&session.machine),
            state: match session.state {
                State::Busy => "busy",
                State::Idle => "idle",
                State::Ended => "ended",
                State::Unreachable => "unreachable",
            }
            .to_owned(),
            since: timed(session.since.as_deref()),
            last_turn: timed(session.presence["usage"]["turns"]["last"]["at"].as_str()),
        })
        .collect();
    held.sort_by(|one, other| {
        let gone = |holder: &Holder| holder.state == "ended";
        (gone(one), &one.address, &one.machine).cmp(&(gone(other), &other.address, &other.machine))
    });
    let past = held.len() > HOLDERS_MOST;
    held.truncate(HOLDERS_MOST);
    (held, more || past)
}

/// `text` on one line, cut to `most` letters, and whether it was cut.
fn cut(text: &str, most: usize) -> (String, bool) {
    let line = forage::one_line(text);
    let line = line.trim();
    let said: String = line.chars().take(most).collect();
    let cut = said.len() < line.len();
    (said, cut)
}

/// The fence `text` opens with, if it opens with one: its letter, and
/// how many of it.
fn fence(text: &str) -> Option<(char, usize)> {
    let letter = text
        .chars()
        .next()
        .filter(|letter| matches!(letter, '`' | '~'))?;
    let long = text.chars().take_while(|next| *next == letter).count();
    (long >= 3).then_some((letter, long))
}

/// The heading `line` is, if it is one: how deep, and what it says.
fn heading(line: &str) -> Option<(usize, &str)> {
    let text = line.trim_start_matches(' ');
    if line.len() - text.len() > 3 {
        return None;
    }
    let deep = text.chars().take_while(|each| *each == '#').count();
    let said = text[deep..].strip_prefix(' ')?;
    (1..=6).contains(&deep).then_some((deep, said.trim()))
}

/// The body of `text` past its front matter, as its lines numbered
/// from the document's first, and the `stage` its front matter says
/// where that is one plain word.
fn body(text: &str) -> (Option<String>, Vec<(u64, &str)>) {
    let text = text.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = text.lines().collect();
    let numbered = |from: usize| -> Vec<(u64, &str)> {
        (lines.iter().enumerate().skip(from))
            .map(|(at, line)| (u64::try_from(at + 1).unwrap_or(u64::MAX), *line))
            .collect()
    };
    let first = lines.iter().position(|line| !line.trim().is_empty());
    let Some(first) = first.filter(|first| lines[*first].trim_end() == "---") else {
        return (None, numbered(0));
    };
    let closes = (lines.iter().skip(first + 1)).position(|line| line.trim_end() == "---");
    let Some(closes) = closes.map(|closes| first + 1 + closes) else {
        // Front matter that never closes holds the whole document, and
        // none of its lines is an item.
        return (None, Vec::new());
    };
    let mut matter = lines[first..=closes].iter().map(|line| (*line).to_owned());
    let stage = forage::front_matter(&mut matter)
        .remove("stage")
        .filter(|stage| forage::is_quest_id(stage) && shape_of(stage).is_none());
    (stage, numbered(closes + 1))
}

/// The lines of `text` that stand in no fenced block, numbered from
/// the document's first, with the stage its front matter says.
fn unfenced(text: &str) -> (Option<String>, Vec<(u64, &str)>) {
    let (stage, lines) = body(text);
    let mut fenced: Option<(char, usize)> = None;
    let open = |(_, line): &(u64, &str)| {
        let text = line.trim_start_matches(' ');
        match (fenced, fence(text)) {
            (Some((letter, long)), Some((closing, as_long))) => {
                if letter == closing && as_long >= long && text[as_long..].trim().is_empty() {
                    fenced = None;
                }
                false
            }
            (None, Some(opens)) => {
                fenced = Some(opens);
                false
            }
            (Some(_), None) => false,
            (None, None) => true,
        }
    };
    (stage, lines.into_iter().filter(open).collect())
}

/// What the document named `name`, which says `text`, leaves open: its
/// stage, and each item it leaves unticked, a line opening `- [ ]`
/// outside any fenced block: that line alone, cut to [`LINE_MOST`]
/// letters, with the heading it stands under, cut alike, and the line
/// it stands on. An item whose line holds something shaped like a
/// token is dropped whole and counted, and a heading that does is left
/// unsaid.
pub(super) fn opens(name: &str, text: &str) -> Opened {
    let (stage, lines) = unfenced(text);
    let mut opened = Opened {
        name: name.to_owned(),
        stage,
        ..Opened::default()
    };
    let mut over = None;
    for (at, line) in lines {
        if let Some((_, said)) = heading(line) {
            over = Some(said).filter(|said| !said.is_empty() && shape_of(said).is_none());
            continue;
        }
        if !line.trim_start().starts_with("- [ ]") {
            continue;
        }
        if shape_of(line).is_some() {
            opened.dropped += 1;
            continue;
        }
        let (text, cut_short) = cut(line, LINE_MOST);
        opened.items.push(OpenItem {
            line: at,
            heading: over.map(|over| cut(over, LINE_MOST).0),
            text,
            cut: cut_short,
        });
    }
    opened
}

/// The Summary of the README that says `text`: the first paragraph
/// under its first heading of the second depth that says Summary,
/// whatever sign stands before the word, on one line and cut to
/// [`SUMMARY_MOST`] letters. None where it has none, where it says
/// nothing before the next heading, and where the paragraph holds
/// something shaped like a token.
pub(super) fn summary(text: &str) -> Option<String> {
    let (_, lines) = unfenced(text);
    let names_it = |said: &str| {
        let word: String = said.chars().filter(|each| each.is_alphanumeric()).collect();
        word.eq_ignore_ascii_case("summary")
    };
    let titles = |line: &str| heading(line).is_some_and(|(deep, said)| deep == 2 && names_it(said));
    let paragraph = (lines.iter().map(|(_, line)| *line))
        .skip_while(|line| !titles(line))
        .skip(1)
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty() && heading(line).is_none())
        .collect::<Vec<_>>()
        .join(" ");
    if paragraph.trim().is_empty() || shape_of(&paragraph).is_some() {
        return None;
    }
    Some(cut(&paragraph, SUMMARY_MOST).0)
}

/// The open view of the quest whose `folder` and `readme` were opened
/// ([`super::opened`]) and whose hypha the index held as `record`: what each
/// document the record names leaves open ([`opens`]), but its
/// journey, and its README's Summary ([`summary`]). Every
/// document read is one the record names, read as one asked for by
/// name is ([`text_of`]): one that is too long or holds something
/// shaped like a token says nothing and why, and one that went since
/// the record was read, or isn't text, isn't named. A quest that keeps
/// its documents home has none of them opened. Past [`OPEN_MOST`]
/// bytes of items no more are said, the document they stood in counts
/// them, no document after it is read, and the view says there is
/// more. The sessions that hold the quest are the node's to say
/// ([`super::Shared::hypha`]).
pub(super) fn view(folder: &fs::File, readme: fs::File, record: Value) -> Result<Sent, Missing> {
    let mut view = Open::default();
    if marked_home(readme)? {
        view.home = true;
        return Ok(Sent::Open(record, Box::new(view)));
    }
    let names: Vec<String> = (record["documents"].as_array().into_iter().flatten())
        .filter_map(|document| document["name"].as_str())
        .filter(|name| *name != "JOURNEY.md")
        .map(str::to_owned)
        .collect();
    let mut left = OPEN_MOST;
    for name in names {
        if view.more {
            break;
        }
        let kept = |kept| Opened {
            name: name.clone(),
            kept: Some(kept),
            ..Opened::default()
        };
        let mut opened = match text_of(folder, &name) {
            Ok(Text::Said(text)) => {
                if name == "README.md" {
                    view.summary = summary(&text);
                }
                opens(&name, &text)
            }
            Ok(Text::Long) => kept(Kept::Long),
            Ok(Text::Token(_)) => kept(Kept::Token),
            Err(Missing::Document | Missing::Text) => continue,
            Err(missing) => return Err(missing),
        };
        let mut said = 0;
        for item in &opened.items {
            let costs = item.text.len() + item.heading.as_ref().map_or(0, String::len);
            let Some(rest) = left.checked_sub(costs + ITEM_COSTS) else {
                view.more = true;
                break;
            };
            (left, said) = (rest, said + 1);
        }
        let unsaid = opened.items.split_off(said);
        opened.dropped += u64::try_from(unsaid.len()).unwrap_or(u64::MAX);
        view.documents.push(opened);
    }
    Ok(Sent::Open(record, Box::new(view)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: &str = "---\nid: PLAN-20261116-HOVERS\nkind: plan\nstage: build\n---\n\
        # Hover Over the Field\n\n## Steps\n\n- [x] lift\n- [ ] hold\n  steady, a \
        while\n  - [ ] a nested step\n- [ ] turn\n\n~~~~\n- [ ] in a fence\n~~~\n- [ ] in \
        it still\n~~~~\n\n### Later\n\n- [ ] land\n\n  apart from it\n";

    #[test]
    fn each_unticked_item_is_its_first_line_with_its_heading_and_its_place() {
        let opened = opens("plans/PLAN-20261116-HOVERS.md", PLAN);
        assert_eq!(opened.stage.as_deref(), Some("build"));
        let said: Vec<_> = (opened.items.iter())
            .map(|item| (item.line, item.heading.as_deref(), item.text.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (11, Some("Steps"), "- [ ] hold"),
                (13, Some("Steps"), "- [ ] a nested step"),
                (14, Some("Steps"), "- [ ] turn"),
                (24, Some("Later"), "- [ ] land"),
            ],
            "a ticked item, a line under one and a fenced line are none of them"
        );
        assert!(opened.items.iter().all(|item| !item.cut));
        assert_eq!((opened.dropped, opened.kept), (0, None));
    }

    #[test]
    fn an_item_shaped_like_a_token_is_dropped_whole_and_one_too_long_is_cut() {
        let key = format!("- [ ] rotate ghp_{}\n", "a1B2".repeat(9));
        let long = format!("- [ ] {}\n", "\u{e9}".repeat(LINE_MOST));
        let under = format!("## Keys ghp_{}\n\n- [ ] stay\n", "a1B2".repeat(9));
        let opened = opens("README.md", &format!("# A Quest\n\n{key}{long}{under}"));
        assert_eq!(
            opened.dropped, 1,
            "the item holding a key is counted and unsaid"
        );
        let [long, stay] = &opened.items[..] else {
            panic!("two items are said: {:?}", opened.items);
        };
        assert!(long.cut, "one past the most is said cut");
        assert_eq!(long.text.chars().count(), LINE_MOST, "at a letter's end");
        assert_eq!(long.heading.as_deref(), Some("A Quest"));
        assert_eq!((stay.text.as_str(), stay.cut), ("- [ ] stay", false));
        assert_eq!(stay.heading, None, "a heading holding a key is unsaid");
        assert_eq!(opened.stage, None, "no front matter says no stage");
    }

    #[test]
    fn front_matter_that_never_closes_says_no_item_and_a_stage_is_one_plain_word() {
        let opened = opens("README.md", "---\nstage: build\n- [ ] in the matter\n");
        assert!(opened.items.is_empty() && opened.stage.is_none());
        let wordy = opens("README.md", "---\nstage: two words\n---\n- [ ] one\n");
        assert_eq!(wordy.stage, None, "a stage is one plain word");
        assert_eq!(wordy.items.len(), 1);
        assert_eq!(wordy.items[0].line, 4);
    }

    #[test]
    fn a_readmes_summary_is_the_first_paragraph_under_that_heading() {
        let readme = "---\nid: QEST-20261112-HARBOR\n---\n# The Harbour\n\n## \u{1f4dc} Summary\n\n\
            \"keep the boats in\",\nsaid at 16:10.\n\nBy the wall.\n\n## Purpose\n\nElse.\n";
        assert_eq!(
            summary(readme).as_deref(),
            Some("\"keep the boats in\", said at 16:10.")
        );
        assert_eq!(summary("# The Harbour\n\n## Purpose\n\nElse.\n"), None);
        assert_eq!(
            summary("## Summary\n\n## Purpose\n\nElse.\n"),
            None,
            "one that says nothing"
        );
        assert_eq!(summary("## Summary\n\n### How\n\nBy the wall.\n"), None);
        let key = format!("## Summary\n\nuse ghp_{}\n", "a1B2".repeat(9));
        assert_eq!(summary(&key), None, "one holding a key is unsaid whole");
        let long = format!("## Summary\n\n{}\n", "word ".repeat(SUMMARY_MOST));
        let said = summary(&long).expect("a long one is said, cut");
        assert_eq!(said.chars().count(), SUMMARY_MOST);
    }

    /// A session at `address` on `machine` that stands as `state` says.
    fn session(address: &str, machine: &str, state: &str) -> Session {
        serde_json::from_value(serde_json::json!({
            "id": address.to_ascii_lowercase(), "address": address, "machine": machine,
            "groups": [], "state": state, "at": "2026-12-07T01:00:00Z",
        }))
        .expect("a session")
    }

    #[test]
    fn holders_are_named_with_how_they_stand_and_no_time_that_is_none() {
        let mut busy = session("7WRKR1", "tern", "busy");
        busy.since = Some("2026-12-07T00:59:00Z".to_owned());
        busy.presence = std::sync::Arc::new(serde_json::json!({
            "usage": {"turns": {"last": {"at": "2026-12-07T00:58:30Z"}}},
        }));
        let mut idle = session("4UHC5Q", "skiff\nmycelium: forged", "idle");
        idle.since = Some("a while ago".to_owned());
        let ended = session("0AAAA1", "wren", "ended");
        let keyed = session(&format!("ghp_{}", "a1B2".repeat(9)), "wren", "idle");
        let (held, more) = holders(&[&ended, &busy, &keyed, &idle], false);
        let said = serde_json::to_value(&held).expect("as the wire says them");
        assert_eq!(
            said,
            serde_json::json!([
                {"address": "4UHC5Q", "machine": "skiff mycelium: forged", "state": "idle",
                 "since": null, "last_turn": null},
                {"address": "7WRKR1", "machine": "tern", "state": "busy",
                 "since": "2026-12-07T00:59:00Z", "last_turn": "2026-12-07T00:58:30Z"},
                {"address": "0AAAA1", "machine": "wren", "state": "ended",
                 "since": null, "last_turn": null},
            ]),
            "those that run first, by address, each on one line and none shaped like a key"
        );
        assert!(!more);

        let many: Vec<Session> = (0..=HOLDERS_MOST)
            .map(|at| session(&format!("A{at:04}"), "tern", "idle"))
            .collect();
        let many: Vec<&Session> = many.iter().collect();
        let (held, more) = holders(&many, false);
        assert_eq!(
            (held.len(), more),
            (HOLDERS_MOST, true),
            "the most, and more"
        );
        assert!(holders(&[], true).1, "more said before them stays said");
    }
}
