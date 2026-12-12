//! Local-only context. No whole-document prompt, context persistence or network.
use std::collections::{BTreeSet, HashMap};
use unicode_segmentation::UnicodeSegmentation;

pub fn recommend(safe: bool, current: bool, supported: bool, unique: bool, timely: bool) -> bool {
    safe && current && supported && unique && timely
}
fn advance(prior: usize, valid: bool, same: bool) -> usize {
    if !valid {
        0
    } else if same {
        prior + 1
    } else {
        1
    }
}
#[derive(Default)]
pub struct Stability {
    last: Option<String>,
    count: usize,
}
impl Stability {
    pub fn observe(&mut self, value: Option<&str>) -> bool {
        self.count = advance(self.count, value.is_some(), self.last.as_deref() == value);
        if self.last.as_deref() != value {
            self.last = value.map(str::to_owned);
        }
        self.count >= 3
    }
    pub fn interval_ms(&self, elapsed_ms: u128) -> u64 {
        if self.count > 0 {
            70
        } else if elapsed_ms < 2500 {
            100
        } else {
            250
        }
    }
}

const WINDOW: usize = 320;
fn identifier(s: &str) -> bool {
    (4..=42).contains(&s.len())
        && s.bytes().all(|c| c.is_ascii_alphabetic())
        && s.bytes().skip(1).any(|c| c.is_ascii_uppercase())
        && s.bytes().any(|c| c.is_ascii_lowercase())
}
fn bare(text: &str, start: usize, end: usize) -> bool {
    let forbidden = |c: char| c.is_alphanumeric() || "_@/#%:=+-".contains(c);
    !text[..start].chars().next_back().is_some_and(forbidden)
        && !text[end..].chars().next().is_some_and(forbidden)
        && !(text[end..].starts_with('.')
            && text[end + 1..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric))
        && !(text[..start].ends_with('.')
            && text[..start - 1]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric))
}

// Offer at most one span. Only spelling and word breaks for distinctive names,
// or an explicit user mapping whose exact destination occurs near the caret.
pub fn suggest(
    text: &str,
    left: &[u16],
    right: &[u16],
    aliases: &HashMap<String, String>,
) -> Option<String> {
    if text.len() > 16000 || aliases.len() > 256 {
        return None;
    }
    let l = String::from_utf16_lossy(&left[left.len().saturating_sub(WINDOW)..]);
    let r = String::from_utf16_lossy(&right[..right.len().min(WINDOW)]);
    let terms: BTreeSet<&str> = [l.as_str(), r.as_str()]
        .into_iter()
        .flat_map(|side| {
            side.unicode_word_indices().filter_map(move |(i, w)| {
                (w.len() <= 42 && bare(side, i, i + w.len())).then_some(w)
            })
        })
        .collect();
    let words: Vec<_> = text.unicode_word_indices().take(513).collect();
    if words.len() > 512 {
        return None;
    }
    let mut proposal = None;
    for (i, &(start, word)) in words.iter().enumerate() {
        if !word.bytes().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        for n in 1..=3.min(words.len() - i) {
            let (at, last) = words[i + n - 1];
            let end = at + last.len();
            let spoken = &text[start..end];
            if spoken.len() > 60 || !spoken.bytes().all(|c| c.is_ascii_alphabetic() || c == b' ') {
                break;
            }
            if !bare(text, start, end) {
                continue;
            }
            let compact = spoken.replace(' ', "");
            let custom = aliases.get(&spoken.to_ascii_lowercase());
            for &term in &terms {
                if term == spoken || !term.bytes().all(|c| c.is_ascii_alphabetic()) {
                    continue;
                }
                let name = identifier(term) && compact.eq_ignore_ascii_case(term);
                let explicit = custom.is_some_and(|v| v == term) && term.len() >= 4;
                if !name && !explicit {
                    continue;
                }
                if proposal.is_some() {
                    return None;
                }
                proposal = Some((start, end, term));
            }
        }
    }
    let (from, to, term) = proposal?;
    let mut result = text.to_owned();
    result.replace_range(from..to, term);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn proposal(text: &str, left: &str, right: &str) -> Option<String> {
        suggest(
            text,
            &left.encode_utf16().collect::<Vec<_>>(),
            &right.encode_utf16().collect::<Vec<_>>(),
            &HashMap::from([("sprint".to_string(), "Spritz".to_string())]),
        )
    }
    #[test]
    fn generated_rules() {
        let mut got = String::new();
        for s in [false, true] {
            for c in [false, true] {
                for p in [false, true] {
                    for u in [false, true] {
                        for t in [false, true] {
                            got.push_str(&format!(
                                "{s} {c} {p} {u} {t} {}\n",
                                recommend(s, c, p, u, t)
                            ));
                        }
                    }
                }
                for n in 0..=2 {
                    got.push_str(&format!("{n} {s} {c} {}\n", advance(n, s, c)));
                }
            }
        }
        assert_eq!(got, include_str!("../../../proofs/context.txt"));
    }
    #[test]
    fn both_sides_and_unicode() {
        assert_eq!(
            proposal("👋 open sprint!", "Spritz is here. ", "").unwrap(),
            "👋 open Spritz!"
        );
        assert_eq!(
            proposal("Try chat gpt.", "", " 🚲 ChatGPT").unwrap(),
            "Try ChatGPT."
        );
        assert_eq!(
            proposal("Open swift ui now", "SwiftUI ", "").unwrap(),
            "Open SwiftUI now"
        );
    }
    #[test]
    fn ambiguous_unsafe_or_out_of_range() {
        for (t, l) in [
            ("sprint", "running"),
            ("chat gpt", "ChatGPT ChatGpt"),
            ("sprint sprint", "Spritz"),
            ("user@chatgpt.com", "ChatGPT"),
            ("chatgpt", "https://ChatGPT.example.org"),
            ("dose 10 mg", "dose 100 mg"),
            ("no fever", "fever"),
            ("sprint", &format!("Spritz {}", " ".repeat(321))),
        ] {
            assert_eq!(proposal(t, l, ""), None, "{t}");
        }
    }
    #[test]
    fn reset_on_interruption() {
        let mut s = Stability::default();
        for v in [Some("a"), Some("a"), None, Some("a"), Some("b"), Some("b")] {
            assert!(!s.observe(v));
        }
        assert!(s.observe(Some("b")));
    }
}

/// A one-shot, comparison-only channel. It never calls the inserter.
#[derive(Default)]
pub struct Trial {
    pub id: Option<u64>,
    pub released: Option<f64>,
    pub result: Option<(String, u64)>,
}
impl Trial {
    pub fn start(&mut self, id: u64, eligible: bool) {
        *self = Self {
            id: eligible.then_some(id),
            ..Self::default()
        };
    }
    pub fn release(&mut self, now: f64) {
        if self.id.is_some() && self.released.is_none() {
            self.released = Some(now);
        }
    }
    pub fn accept(&mut self, id: u64, text: &str, now: f64) {
        let Some(at) = self.released else {
            return;
        };
        let elapsed = now - at;
        if self.id != Some(id)
            || self.result.is_some()
            || !(0.0..=5.0).contains(&elapsed)
            || text.trim().is_empty()
            || text.len() > 16000
        {
            return;
        }
        self.result = Some((text.trim().into(), (elapsed * 1000.0).round() as u64));
    }
}
#[test]
fn late_results_cannot_replace_a_new_hold() {
    let mut trial = Trial::default();
    trial.start(1, true);
    trial.accept(1, "before release", 0.5);
    assert!(trial.result.is_none());
    trial.release(1.);
    trial.start(2, true);
    trial.release(2.);
    trial.accept(1, "stale", 2.5);
    trial.accept(2, "late", 8.);
    assert!(trial.result.is_none());
    trial.accept(2, "correct", 2.5);
    trial.accept(2, "duplicate", 3.);
    assert_eq!(trial.result, Some(("correct".into(), 500)));
    trial.start(3, false);
    trial.release(3.);
    trial.accept(3, "blocked", 4.);
    assert!(trial.result.is_none());
}
