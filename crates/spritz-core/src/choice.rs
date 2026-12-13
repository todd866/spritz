//! Counterfactual only. There is no field handle, reference answer, user topic
//! or replacement action in this module. Compare once a person confirms.
use crate::nearby::{bare, valid_pair};
use std::collections::BTreeSet;
use unicode_segmentation::UnicodeSegmentation;

fn change(name: bool, timely: bool, support: bool, conflict: bool) -> bool {
    name && timely && support && !conflict
}

#[derive(Default)]
pub struct Evidence {
    names: BTreeSet<String>,
}

impl Evidence {
    pub fn new(left: &[u16], right: &[u16]) -> Self {
        Self {
            names: crate::nearby::terms(left, right),
        }
    }

    // A single local spelling must explain the entire word difference.
    // Keep all punctuation, spaces outside the span, and surrounding words.
    fn name(&self, text: &str, other: &str) -> Option<String> {
        let a: Vec<_> = text.unicode_word_indices().take(513).collect();
        let b: Vec<_> = other.unicode_word_indices().take(513).collect();
        if a.len().max(b.len()) > 512 || a.len() < b.len() || a.len() > b.len() + 2 {
            return None;
        }
        let equal = |x: &str, y: &str| x.eq_ignore_ascii_case(y);
        let i = a.iter().zip(&b).position(|(x, y)| !equal(x.1, y.1))?;
        let j = i + a.len() - b.len();
        if !a[j + 1..]
            .iter()
            .zip(&b[i + 1..])
            .all(|(x, y)| equal(x.1, y.1))
        {
            return None;
        }
        let (start, end) = (a[i].0, a[j].0 + a[j].1.len());
        let spoken = &text[start..end];
        let (at, local) = b[i];
        if !bare(text, start, end) || !bare(other, at, at + local.len()) {
            return None;
        }
        let mut matches = self.names.iter().filter(|s| equal(s, local));
        let target = matches.next()?;
        if matches.next().is_some()
            || !valid_pair(spoken, target)
            || self.names.iter().any(|s| equal(s, spoken))
            || !same_family(spoken, target)
        {
            return None;
        }
        let mut revised = text.to_owned();
        revised.replace_range(start..end, target);
        Some(revised)
    }

    pub fn predict(
        &self,
        original: &str,
        observed_ms: u64,
        results: [Option<&(String, u64)>; 2],
    ) -> Prediction {
        let mut choice = None;
        let mut conflict = false;
        let mut timely = false;
        for (text, ms) in results.into_iter().flatten() {
            if *ms > observed_ms.saturating_add(250) || observed_ms > 4000 {
                continue;
            }
            timely = true;
            match self.name(original, text) {
                Some(name) if choice.as_ref().is_none_or(|c| c == &name) => choice = Some(name),
                _ => conflict = true,
            }
        }
        let revised = if change(!self.names.is_empty(), timely, choice.is_some(), conflict) {
            choice
        } else {
            None
        };
        Prediction { timely, revised }
    }
}

pub struct Prediction {
    pub timely: bool,
    pub revised: Option<String>,
}

fn same_family(spoken: &str, target: &str) -> bool {
    let compact = spoken.replace(' ', "").to_ascii_lowercase();
    let name = target.to_ascii_lowercase();
    // Exact joins, or a short spelling difference with a shared initial.
    if compact == name {
        return true;
    }
    if compact.len().min(name.len()) < 5 || !compact.starts_with(&name[..1]) {
        return false;
    }
    let blocked = [
        "negative", "positive", "without", "never", "none", "right", "left", "daily", "weekly",
        "twice", "before", "after", "increase", "decrease", "start", "stop", "zero", "one", "two",
        "three", "four", "five", "six", "seven", "eight", "nine", "ten", "hundred", "thousand",
    ];
    if blocked.contains(&compact.as_str()) || blocked.contains(&name.as_str()) {
        return false;
    }
    let mut cost: Vec<usize> = (0..=name.len()).collect();
    for (i, x) in compact.bytes().enumerate() {
        let mut diag = cost[0];
        cost[0] = i + 1;
        for (j, y) in name.bytes().enumerate() {
            let old = cost[j + 1];
            cost[j + 1] = (diag + usize::from(x != y)).min(old.min(cost[j]) + 1);
            diag = old;
        }
    }
    cost[name.len()] <= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evidence(s: &str) -> Evidence {
        Evidence::new(&s.encode_utf16().collect::<Vec<_>>(), &[])
    }
    #[test]
    fn only_early_uncontested_names() {
        let n = evidence("Spritz and SwiftUI.");
        let vote = ("Open Spritz.".to_owned(), 1100);
        let against = ("open sprint".to_owned(), 1050);
        let late = ("open sprint".to_owned(), 1350);
        let pick = |a, b| n.predict("open sprint!", 900, [a, b]).revised;
        assert_eq!(pick(Some(&vote), None).as_deref(), Some("open Spritz!"));
        assert_eq!(pick(Some(&vote), Some(&late)), pick(None, Some(&vote)));
        assert!(pick(Some(&vote), Some(&against)).is_none());
        assert!(pick(None, None).is_none());
        assert!(!n.predict("open sprint!", 600, [Some(&vote), None]).timely);
        assert!(n
            .predict("open sprint!", 4001, [Some(&vote), None])
            .revised
            .is_none());
        assert_eq!(
            n.name("👋 open swift ui, please.", "Open SwiftUI please")
                .as_deref(),
            Some("👋 open SwiftUI, please.")
        );
    }
    #[test]
    fn ambiguous_numeric_negated_or_multiple_edits_abstain() {
        for (context, text, other) in [
            ("", "open sprint", "open Spritz"),
            ("Spritz SPRITZ", "open sprint", "open Spritz"),
            ("Spritz sprint", "open sprint", "open Spritz"),
            ("Spritz", "open sprint 2", "open Spritz 3"),
            ("Spritz", "do not sprint", "do Spritz"),
            ("Spritz", "user@sprint.com", "user@Spritz.com"),
            ("Spritz", "open sprint now", "open Spritz tomorrow"),
            ("Right", "light", "right"),
            ("Spritz", "open sprint", "open Spring"),
            ("Spritz", "open", "Spritz"),
            ("Spritz", "open sprint", "do open Spritz"),
        ] {
            assert!(
                evidence(context).name(text, other).is_none(),
                "{context} {text}"
            );
        }
    }
    #[test]
    fn choice_vectors() {
        let mut out = String::new();
        for a in [false, true] {
            for b in [false, true] {
                for c in [false, true] {
                    for d in [false, true] {
                        out.push_str(&format!("{a} {b} {c} {d} {}\n", change(a, b, c, d)));
                    }
                }
            }
        }
        assert_eq!(out, include_str!("../../../proofs/choice.txt"));
    }
}
