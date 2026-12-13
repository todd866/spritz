//! Release-to-insertion observation. A selection can be reviewed locally,
//! but never serves as a replacement receipt or an external review request.
use crate::{insertion::DictatedInsertion, nearby::Stability};

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[repr(u8)]
pub enum Access {
    Wait,
    Local,
    Caret,
}
pub fn listen(ax: bool, monitoring: bool, paused: bool, settings_key: bool) -> bool {
    ax && monitoring && !paused && !settings_key
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[repr(u8)]
pub enum Mode {
    Skip,
    Observe,
    AllowComparison,
}

pub fn mode(safe: bool, focused: bool, helper: bool, editable: bool) -> Mode {
    match (safe && focused, helper && editable) {
        (false, _) => Mode::Skip,
        (true, false) => Mode::Observe,
        (true, true) => Mode::AllowComparison,
    }
}

fn access(anchored: bool, settled: bool, caret: bool, selected: bool) -> Access {
    match (anchored && settled, caret, selected) {
        (true, true, false) => Access::Caret,
        (true, false, true) => Access::Local,
        _ => Access::Wait,
    }
}

pub fn accept(same: bool, released: bool, fresh: bool, first: bool, nonempty: bool) -> bool {
    same && released && fresh && first && nonempty
}

#[derive(Debug, PartialEq)]
pub enum Observation {
    Pending,
    Unreadable,
    Diverged,
    CaretMismatch,
    Captured(String, Access),
}

#[derive(Default)]
pub struct Observer {
    stability: Stability,
    selected: bool,
    invalid_since: Option<u128>,
    recovered: bool,
}

impl Observer {
    pub fn interval(&self, elapsed: u128) -> u64 {
        self.stability.interval_ms(elapsed)
    }

    pub fn recovered(&self) -> bool {
        self.recovered
    }

    fn interrupted(&mut self, elapsed: u128, reason: Observation) -> Observation {
        self.recovered = true;
        self.stability.observe(None);
        // A faster polling interval must not shrink the time allowed for an
        // editor to publish coherent text + selection. Bound by wall clock.
        if elapsed.saturating_sub(*self.invalid_since.get_or_insert(elapsed)) >= 1500 {
            reason
        } else {
            Observation::Pending
        }
    }

    pub fn observe(
        &mut self,
        elapsed: u128,
        before: &str,
        start: usize,
        replaced: usize,
        read: Option<(&str, usize, usize)>,
    ) -> Observation {
        let Some((after, loc, len)) = read else {
            return self.interrupted(elapsed, Observation::Unreadable);
        };
        if before == after {
            self.stability.observe(None);
            self.invalid_since = None;
            return Observation::Pending;
        }
        let Some((text, end)) = DictatedInsertion::anchored(before, start, replaced, after) else {
            return self.interrupted(elapsed, Observation::Diverged);
        };
        let caret = loc == end && len == 0;
        let selected = loc == start && len == end - start;
        if !caret && !selected {
            return self.interrupted(elapsed, Observation::CaretMismatch);
        }
        self.invalid_since = None;
        if selected != self.selected {
            self.stability.observe(None);
        }
        self.selected = selected;
        let mode = access(true, self.stability.observe(Some(&text)), caret, selected);
        if mode == Access::Wait {
            Observation::Pending
        } else {
            Observation::Captured(text, mode)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_updates_must_settle_again() {
        let mut o = Observer::default();
        let mut observe = |t, val| o.observe(t, "👋 here", 3, 4, val);
        for t in [100, 200, 300, 400] {
            assert_eq!(observe(t, Some(("👋 there", 3, 0))), Observation::Pending);
        }
        for t in [500, 570] {
            assert_eq!(observe(t, Some(("👋 there", 8, 0))), Observation::Pending);
        }
        assert_eq!(observe(640, None), Observation::Pending);
        for t in [740, 810] {
            assert_eq!(observe(t, Some(("👋 there", 8, 0))), Observation::Pending);
        }
        assert_eq!(
            observe(880, Some(("👋 there", 8, 0))),
            Observation::Captured("there".into(), Access::Caret)
        );
        assert!(o.recovered());
    }

    #[test]
    fn only_the_exact_new_selection_can_be_reviewed_locally() {
        let mut o = Observer::default();
        for (t, len) in [(100, 0), (170, 0), (240, 4), (310, 4)] {
            assert_eq!(
                o.observe(
                    t,
                    "a b",
                    2,
                    0,
                    Some(("a 🧑xyb", if len == 0 { 6 } else { 2 }, len))
                ),
                Observation::Pending
            );
        }
        assert_eq!(
            o.observe(380, "a b", 2, 0, Some(("a 🧑xyb", 2, 4))),
            Observation::Captured("🧑xy".into(), Access::Local)
        );
        for (value, error) in [
            (Some(("a 🧑xyb", 2, 3)), Observation::CaretMismatch),
            (Some(("a 🧑xy!", 2, 4)), Observation::Diverged),
            (None, Observation::Unreadable),
        ] {
            let mut o = Observer::default();
            assert_eq!(o.observe(100, "a b", 2, 0, value), Observation::Pending);
            assert_eq!(o.observe(1600, "a b", 2, 0, value), error);
        }
    }

    #[test]
    fn listening_vectors() {
        let mut out = String::new();
        for a in [false, true] {
            for b in [false, true] {
                for c in [false, true] {
                    for d in [false, true] {
                        out.push_str(&format!(
                            "{a} {b} {c} {d} {} {}\n",
                            listen(a, b, c, d),
                            mode(a, b, c, d) as u8
                        ));
                    }
                }
            }
        }
        assert_eq!(out, include_str!("../../../proofs/listening.txt"));
    }

    #[test]
    fn replay_lean() {
        let mut out = String::new();
        for a in [false, true] {
            for s in [false, true] {
                for c in [false, true] {
                    for r in [false, true] {
                        out.push_str(&format!("{a} {s} {c} {r} {}\n", access(a, s, c, r) as u8));
                        for n in [false, true] {
                            out.push_str(&format!(
                                "{a} {s} {c} {r} {n} {}\n",
                                accept(a, s, c, r, n)
                            ));
                        }
                    }
                }
            }
        }
        assert_eq!(out, include_str!("../../../proofs/capture.txt"));
    }
}
