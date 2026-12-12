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
#[derive(Debug, Serialize, Deserialize)]
pub struct Review {
    pub day: i64,
    pub context: Context,
    pub topic: Topic,
    pub intended_words: usize,
    pub edits: Edits,
    pub exact: bool,
}

impl Review {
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn no_free_text() {
        let r = Review::compare(1, CTX, Topic::Names, "sensitive", "private").unwrap();
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains("sensitive") && !json.contains("private"));
    }
}
