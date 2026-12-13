//! Explicit feedback only. Neither sentence is part of the persisted type.
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

pub fn may_save(native: bool, current: bool, fresh: bool, confirmed: bool) -> bool {
    native && current && fresh && confirmed
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Surface {
    Chat,
    Browser,
    Editor,
    Other,
}
impl Surface {
    pub fn from_bundle(bundle: &str) -> Self {
        match bundle {
            "com.openai.codex"
            | "com.openai.chat"
            | "com.apple.MobileSMS"
            | "com.tinyspeck.slackmacgap" => Self::Chat,
            "com.apple.Safari"
            | "com.google.Chrome"
            | "org.mozilla.firefox"
            | "com.microsoft.edgemac" => Self::Browser,
            "com.apple.Notes"
            | "com.apple.TextEdit"
            | "com.microsoft.VSCode"
            | "com.apple.dt.Xcode" => Self::Editor,
            _ => Self::Other,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Topic {
    General,
    Medical,
    Names,
    Numbers,
    Technical,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Context {
    pub surface: Surface,
    pub replaced_selection: bool,
    pub existing_text: bool,
    pub observed_ms: u64,
    pub chatgpt_build: Option<u64>,
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
pub struct Edits {
    pub substitutions: usize,
    pub missing: usize,
    pub extra: usize,
}
impl Edits {
    pub fn total(self) -> usize {
        self.substitutions + self.missing + self.extra
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Simulation {
    Late,
    Kept,
    Better,
    Tied,
    Worse,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Review {
    pub day: i64,
    pub context: Context,
    pub topic: Topic,
    pub intended_words: usize,
    pub edits: Edits,
    pub exact: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearby_edits: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearby_exact: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_edits: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_exact: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper_edits: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper_exact: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simulation: Option<Simulation>,
}

impl Review {
    pub fn compare_alternative(&self, edits: usize, exact: Option<bool>) -> std::cmp::Ordering {
        edits
            .cmp(&self.edits.total())
            .then_with(|| self.exact.cmp(&exact.unwrap_or(self.exact)))
    }

    pub fn score_prediction(&mut self, prediction: crate::choice::Prediction, intended: &str) {
        self.simulation = if !prediction.timely {
            Some(Simulation::Late)
        } else if let Some(revised) = prediction.revised {
            Self::compare(self.day, self.context, self.topic, &revised, intended).map(|other| {
                match self.compare_alternative(other.edits.total(), Some(other.exact)) {
                    std::cmp::Ordering::Less => Simulation::Better,
                    std::cmp::Ordering::Equal => Simulation::Tied,
                    std::cmp::Ordering::Greater => Simulation::Worse,
                }
            })
        } else {
            Some(Simulation::Kept)
        };
    }

    // Align observed words to the user's reference. Prefer substitutions on ties.
    pub fn compare(
        day: i64,
        context: Context,
        topic: Topic,
        observed: &str,
        intended: &str,
    ) -> Option<Self> {
        if observed.len().max(intended.len()) > 16000 {
            return None;
        }
        let words = |s: &str| s.unicode_words().map(str::to_lowercase).collect::<Vec<_>>();
        let actual = words(observed);
        let reference = words(intended);
        if reference.is_empty() || actual.len().max(reference.len()) > 512 {
            return None;
        }
        let mut row: Vec<_> = (0..=actual.len())
            .map(|extra| Edits {
                extra,
                ..Default::default()
            })
            .collect();
        for target in &reference {
            let mut diagonal = row[0];
            row[0].missing += 1;
            for (j, word) in actual.iter().enumerate() {
                let above = row[j + 1];
                let left = row[j];
                row[j + 1] = if word == target {
                    diagonal
                } else if diagonal.total() <= above.total().min(left.total()) {
                    Edits {
                        substitutions: diagonal.substitutions + 1,
                        ..diagonal
                    }
                } else if above.total() <= left.total() {
                    Edits {
                        missing: above.missing + 1,
                        ..above
                    }
                } else {
                    Edits {
                        extra: left.extra + 1,
                        ..left
                    }
                };
                diagonal = above;
            }
        }
        Some(Self {
            day,
            context,
            topic,
            intended_words: reference.len(),
            edits: row[actual.len()],
            exact: observed == intended,
            nearby_edits: None,
            nearby_exact: None,
            apple_edits: None,
            apple_exact: None,
            apple_ms: None,
            whisper_edits: None,
            whisper_exact: None,
            whisper_ms: None,
            simulation: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_breaks_word_ties_only_when_known() {
        let row = Review::compare(1, CTX, Topic::Technical, "swiftui", "SwiftUI").unwrap();
        assert_eq!(
            row.compare_alternative(0, Some(true)),
            std::cmp::Ordering::Less
        );
        assert_eq!(row.compare_alternative(0, None), std::cmp::Ordering::Equal);
        assert_eq!(
            row.compare_alternative(1, Some(false)),
            std::cmp::Ordering::Greater
        );
    }

    const CTX: Context = Context {
        surface: Surface::Other,
        existing_text: true,
        replaced_selection: false,
        observed_ms: 1300,
        chatgpt_build: None,
    };
    #[test]
    fn consent_vectors() {
        let mut got = String::new();
        for n in [false, true] {
            for c in [false, true] {
                for f in [false, true] {
                    for y in [false, true] {
                        got.push_str(&format!("{n} {c} {f} {y} {}\n", may_save(n, c, f, y)));
                    }
                }
            }
        }
        assert_eq!(got, include_str!("../../../proofs/feedback.txt"));
    }
    #[test]
    fn distinguish_omissions_additions_and_formatting() {
        let check = |a, b| Review::compare(1, CTX, Topic::General, a, b).unwrap();
        assert_eq!(check("alpha beta", "alpha new beta").edits.missing, 1);
        assert_eq!(check("extra alpha", "alpha").edits.extra, 1);
        assert_eq!(check("sprint", "Spritz").edits.substitutions, 1);
        let r = check("CAFÉ!", "café");
        assert_eq!(r.edits.total(), 0);
        assert!(!r.exact);
        assert!(check("yes", "yes").exact);
        assert!(Review::compare(1, CTX, Topic::Names, "x", " ").is_none());
        assert!(Review::compare(1, CTX, Topic::Names, "x", &"word ".repeat(513)).is_none());
    }
    #[test]
    fn shadow_predictions_are_blind_and_store_only_the_outcome() {
        let index = crate::choice::Evidence::new(&"Spritz".encode_utf16().collect::<Vec<_>>(), &[]);
        for (intended, result) in [
            ("open Spritz", Simulation::Better),
            ("open sprint", Simulation::Worse),
            ("open spring", Simulation::Tied),
        ] {
            let trial = index.predict(
                "open sprint",
                900,
                [Some(&("Open Spritz.".into(), 800)), None],
            );
            let mut r = Review::compare(1, CTX, Topic::Names, "open sprint", intended).unwrap();
            r.score_prediction(trial, intended);
            assert_eq!(r.simulation, Some(result));
            let json = serde_json::to_string(&r).unwrap();
            assert!(!json.contains("Spritz") && !json.contains("sprint") && !json.contains("open"));
        }
    }

    #[test]
    fn no_free_text() {
        let r = Review::compare(1, CTX, Topic::Names, "sensitive", "private").unwrap();
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains("sensitive") && !json.contains("private"));
    }
}

pub fn retain_review(opened: bool, own_window: bool, fresh: bool) -> bool {
    opened && own_window && fresh
}

fn offer_edit(same_field: bool, safe: bool, anchored: bool, local_edit: bool) -> bool {
    same_field && safe && anchored && local_edit
}

impl crate::dictation::DictationReceipt {
    /// Only offer a small edit inside an intact insertion. A continuation,
    /// a different message in a cleared composer or an active selection is ambiguous.
    pub fn correction(
        &self,
        value: &str,
        caret: usize,
        selected: usize,
        same_field: bool,
        safe: bool,
    ) -> Option<String> {
        let candidate = self.edited_span(value, caret, selected);
        let local = candidate
            .as_deref()
            .is_some_and(|s| local_change(&self.text, s));
        if offer_edit(same_field, safe, candidate.is_some(), local) {
            candidate
        } else {
            None
        }
    }
}

fn local_change(original: &str, current: &str) -> bool {
    let a = original.trim();
    let b = current.trim();
    if a == b
        || b.is_empty()
        || a.is_empty()
        || b.len() > 16000
        || b.contains('\0')
        || a.lines().count() != b.lines().count()
    {
        return false;
    }
    let words = |s: &str| {
        s.unicode_words()
            .take(513)
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let (before, after) = (words(a), words(b));
    if before.is_empty() || after.is_empty() || before.len().max(after.len()) > 512 {
        return false;
    }
    if after.len() > before.len() && (after.starts_with(&before) || after.ends_with(&before)) {
        return false;
    }
    let front = before
        .iter()
        .zip(&after)
        .take_while(|(l, r)| l == r)
        .count();
    let back = before[front..]
        .iter()
        .rev()
        .zip(after[front..].iter().rev())
        .take_while(|(l, r)| l == r)
        .count();
    let shared = front + back;
    // No unchanged word in a one-word correction. Require a shared spelling anchor.
    if shared == 0 {
        return before.len() == 1
            && after.len() == 1
            && before[0]
                .chars()
                .zip(after[0].chars())
                .take_while(|(l, r)| l == r)
                .count()
                >= 2;
    }
    let width = before.len().max(after.len());
    width - shared <= 4 && 2 * shared >= width
}

#[cfg(test)]
mod correction_tests {
    use super::*;
    use crate::dictation::DictationReceipt;
    #[test]
    fn lean_contract() {
        let mut got = String::new();
        for s in [false, true] {
            for p in [false, true] {
                for a in [false, true] {
                    got.push_str(&format!("retain {s} {p} {a} {}\n", retain_review(s, p, a)));
                    for e in [false, true] {
                        got.push_str(&format!(
                            "offer {s} {p} {a} {e} {}\n",
                            offer_edit(s, p, a, e)
                        ));
                    }
                }
            }
        }
        assert_eq!(got, include_str!("../../../proofs/correction.txt"));
    }
    #[test]
    fn accepts_isolated_utf16_edit_only() {
        let src = "open sprint now";
        let r = DictationReceipt::capture("😀open sprint now.", 17, 0, src).unwrap();
        let current = "😀open Spritz now.";
        assert_eq!(
            r.correction(current, 13, 0, true, true).as_deref(),
            Some("open Spritz now")
        );
        for (value, caret, len, focus, safe) in [
            (current, 1, 0, true, true),
            (current, 18, 0, true, true),
            (current, 13, 1, true, true),
            (current, 13, 0, false, true),
            (current, 13, 0, true, false),
            ("😀open Spritz now!", 13, 0, true, true),
            ("🚲open Spritz now.", 13, 0, true, true),
            ("😀open sprint now.", 17, 0, true, true),
            ("😀.", 2, 0, true, true),
        ] {
            assert!(r.correction(value, caret, len, focus, safe).is_none());
        }
    }
    #[test]
    fn early_edit_does_not_authorize_a_replacement() {
        let original = "Open sprint now";
        let edited = "Open Spritz now";
        let anchor = DictationReceipt::capture(original, 15, 0, original).unwrap();
        assert!(DictationReceipt::capture(edited, 11, 0, original).is_none());
        assert!(!anchor.matches(edited, 11, 0));
        assert_eq!(
            anchor.correction(edited, 11, 0, true, true).as_deref(),
            Some(edited)
        );
    }

    #[test]
    fn ignore_continuations_and_rewrites() {
        assert!(local_change("sprint", "Spritz"));
        assert!(local_change("book a visit", "book a new visit"));
        assert!(local_change("seven seven days", "seven days"));
        assert!(local_change("Call me", "Call me."));
        for edit in [
            "call me later",
            "please call me",
            "Good morning",
            "call me\nanother note",
            "",
            " call me ",
        ] {
            assert!(!local_change("call me", edit));
        }
    }
}
