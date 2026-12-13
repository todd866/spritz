use spritz_core::feedback::{Review, Simulation};
use spritz_core::telemetry::{default_telemetry_path, TelemetryStore};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

fn update(path: &Path, day: i64, append: Option<Review>) -> io::Result<Vec<Review>> {
    let mut rows: Vec<Review> = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e),
    };
    let initial = rows.len();
    rows.retain(|r| (day - 29..=day).contains(&r.day));
    let changed = append.is_some() || rows.len() != initial;
    rows.extend(append);
    if changed {
        rows.drain(..rows.len().saturating_sub(100));
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let outcome = (|| -> io::Result<()> {
            file.write_all(&serde_json::to_vec(&rows)?)?;
            file.sync_all()?;
            fs::rename(&tmp, path)
        })();
        if outcome.is_err() {
            let _ = fs::remove_file(tmp);
        }
        outcome?;
    }
    Ok(rows)
}

pub fn report(append: Option<Review>, erase: bool) -> io::Result<String> {
    let path = default_telemetry_path().with_file_name("dictation-reviews.json");
    if !path.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if erase {
        match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => return Ok("Saved reviews cleared.".into()),
        }
    }
    let day = TelemetryStore::utc_day_now();
    let rows = update(&path, day, append)?;
    Ok(format_reviews(&rows, day))
}

fn format_reviews(rows: &[Review], day: i64) -> String {
    if rows.is_empty() {
        return "No saved reviews yet.".into();
    }
    let mut groups = std::collections::BTreeMap::new();
    for r in rows {
        groups
            .entry((r.context.chatgpt_build, format!("{:?}", r.topic)))
            .or_insert_with(Vec::new)
            .push(r);
    }
    let mut summary = String::from("Reviewed samples only");
    for ((build, topic), samples) in groups {
        let label = build
            .map(|n| format!("Build {n}"))
            .unwrap_or_else(|| "Unknown build".into());
        let changes = samples.iter().map(|r| r.edits.total()).sum::<usize>();
        let words = samples.iter().map(|r| r.intended_words).sum::<usize>();
        let count = samples.len();
        summary.push_str(&format!(
            "\n{label} · {topic} · {count} reviewed · edits {changes} · words {words}"
        ));
        let outcomes = |kind| {
            samples
                .iter()
                .filter(|s| s.simulation == Some(kind))
                .count()
        };
        let late = outcomes(Simulation::Late);
        let kept = outcomes(Simulation::Kept);
        let wins = outcomes(Simulation::Better);
        let ties = outcomes(Simulation::Tied);
        let losses = outcomes(Simulation::Worse);
        if late + kept + wins + ties + losses > 0 {
            summary.push_str(&format!("\nSimulated +250 ms · {late} late · {kept} kept\nChanges · {wins} better · {ties} tied · {losses} worse"));
        }
        for label in ["Nearby", "Apple", "Whisper"] {
            let mut counts = [0usize; 3];
            let mut times = Vec::new();
            let mut inserted = Vec::new();
            let mut totals = [0usize; 3];
            for r in &samples {
                let (Some(other), exact, time) = (match label {
                    "Nearby" => (r.nearby_edits, r.nearby_exact, None),
                    "Apple" => (r.apple_edits, r.apple_exact, r.apple_ms),
                    _ => (r.whisper_edits, r.whisper_exact, r.whisper_ms),
                }) else {
                    continue;
                };
                let i = match r.compare_alternative(other, exact) {
                    std::cmp::Ordering::Less => 0,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Greater => 2,
                };
                counts[i] += 1;
                totals[0] += other;
                totals[1] += r.edits.total();
                totals[2] += r.intended_words;
                if let Some(ms) = time {
                    times.push(ms);
                    inserted.push(r.context.observed_ms);
                }
            }
            let pairs = counts.iter().sum::<usize>();
            if pairs == 0 {
                continue;
            }
            summary.push_str(&format!(
                "\n{label} vs inserted · {} better · {} tied · {} worse\n{pairs}/{count} paired · {} vs {} edits · words {}",
                counts[0], counts[1], counts[2], totals[0], totals[1], totals[2]
            ));
            if !times.is_empty() {
                let n = times.len();
                times.sort_unstable();
                inserted.sort_unstable();
                let p50 = (n - 1) / 2;
                let p95 = (95 * n).div_ceil(100) - 1;
                summary.push_str(&format!(
                    "\n{n} timed · p50 {} vs {} ms · p95 {} vs {} ms",
                    times[p50], inserted[p50], times[p95], inserted[p95]
                ));
            }
        }
    }
    let mut lines = vec![summary];
    for r in rows.iter().rev() {
        let e = r.edits;
        let result = if r.exact {
            "Exact match".into()
        } else if e.total() == 0 {
            "Same words, different formatting".into()
        } else {
            format!(
                "{} substituted · {} missing · {} extra",
                e.substitutions, e.missing, e.extra
            )
        };
        let c = r.context;
        let field = if c.replaced_selection {
            "selection"
        } else if c.existing_text {
            "existing text"
        } else {
            "empty field"
        };
        let age = match day - r.day {
            0 => "Today (UTC)".to_owned(),
            1 => "Yesterday (UTC)".to_owned(),
            days => format!("{days} days ago"),
        };
        let build = c
            .chatgpt_build
            .map(|v| format!("ChatGPT build {v}"))
            .unwrap_or_else(|| "Unknown build".to_owned());
        let mut result = result;
        if let Some(n) = r.nearby_edits {
            result.push_str(&format!(" · Nearby edits {n}"));
        }
        if let (Some(n), Some(ms)) = (r.apple_edits, r.apple_ms) {
            result.push_str(&format!(" · Apple {ms} ms, edits {n}"));
        }
        if let (Some(n), Some(ms)) = (r.whisper_edits, r.whisper_ms) {
            result.push_str(&format!(" · Whisper {ms} ms, edits {n}"));
        }
        if let Some(sim) = r.simulation {
            result.push_str(&format!(" · Simulation {sim:?}"));
        }
        lines.push(format!(
            "{age} · {build} · {} ms\n{:?} · {:?} · {} · intended words {}\n{}",
            c.observed_ms, r.topic, c.surface, field, r.intended_words, result
        ));
    }
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use spritz_core::feedback::{Context, Surface, Topic};
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn groups_by_build_and_user_topic() {
        let ctx = Context {
            surface: Surface::Editor,
            existing_text: true,
            replaced_selection: false,
            observed_ms: 1020,
            chatgpt_build: Some(123),
        };
        let mut first = Review::compare(5, ctx, Topic::Names, "sprint", "Spritz").unwrap();
        let mut second = Review::compare(5, ctx, Topic::Names, "correct", "correct").unwrap();
        let other = Review::compare(
            5,
            Context {
                chatgpt_build: Some(124),
                ..ctx
            },
            Topic::Names,
            "a b",
            "a",
        )
        .unwrap();
        first.simulation = Some(Simulation::Better);
        second.simulation = Some(Simulation::Late);
        first.whisper_edits = Some(1);
        first.whisper_ms = Some(1700);
        first.nearby_edits = Some(0);
        second.apple_edits = Some(1);
        second.apple_ms = Some(350);
        let text = format_reviews(&[first, second, other], 5);
        assert!(text.contains("Nearby vs inserted · 1 better · 0 tied · 0 worse"));
        assert!(text.contains("Apple vs inserted · 0 better · 0 tied · 1 worse"));
        assert!(text.contains("Simulated +250 ms · 1 late · 0 kept"));
        assert!(text.contains("Changes · 1 better · 0 tied · 0 worse"));
        assert!(text.contains("Whisper vs inserted · 0 better · 1 tied · 0 worse"));
        assert!(text.contains("1 timed · p50 1700 vs 1020 ms"));
        assert!(text.contains("Apple 350 ms"));
        assert!(text.contains("1/2 paired · 1 vs 0 edits · words 1"));
        assert!(text.contains("1 timed · p50 350 vs 1020 ms"));
        assert!(!text.split("Build 124").last().unwrap().contains("paired"));
        assert!(text.contains("Build 123 · Names · 2 reviewed · edits 1 · words 2"));
        assert!(text.contains("Build 124 · Names · 1 reviewed · edits 1 · words 1"));
        assert!(!text.contains("sprint") && !text.contains("Spritz"));
    }

    #[test]
    fn bounded_private_history() {
        let p = std::env::temp_dir().join(format!("spritz-review-{}.json", std::process::id()));
        let ctx = Context {
            surface: Surface::Chat,
            existing_text: false,
            replaced_selection: false,
            observed_ms: 1000,
            chatgpt_build: None,
        };
        let make = || Review::compare(50, ctx, Topic::General, "secret", "corrected").unwrap();
        fs::write(
            &p,
            serde_json::to_vec(&(0..100).map(|_| make()).collect::<Vec<_>>()).unwrap(),
        )
        .unwrap();
        assert_eq!(update(&p, 50, Some(make())).unwrap().len(), 100);
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(update(&p, 79, None).unwrap().len(), 100);
        assert!(update(&p, 80, None).unwrap().is_empty());
        fs::write(&p, "broken").unwrap();
        assert!(update(&p, 81, Some(make())).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "broken");
        fs::remove_file(&p).unwrap();
    }
}

// An explicitly opened review owns a read-only copy. It never retains an AX
// element after the one-shot read, or any ability to write to the destination.
pub struct Draft {
    pub session: u64,
    pub text: String,
    pub context: spritz_core::feedback::Context,
    pub until: f64,
    pub candidate: Option<String>,
    pub nearby: Option<String>,
    pub apple: Option<(String, u64)>,
    pub whisper: Option<(String, u64)>,
    pub trial_id: Option<u64>,
    pub evidence: Option<spritz_core::choice::Evidence>,
    pub pending: Option<std::sync::mpsc::Receiver<Option<String>>>,
}

impl Draft {
    pub fn fresh(&self) -> bool {
        crate::cf::epoch_secs() < self.until
            && !crate::secure_input::is_secure_event_input_enabled()
    }

    pub fn poll(&mut self) -> bool {
        let Some(reader) = self.pending.as_ref() else {
            return false;
        };
        match reader.try_recv() {
            Ok(value) => self.candidate = value,
            Err(std::sync::mpsc::TryRecvError::Empty) => return true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => (),
        }
        self.pending = None;
        false
    }

    pub fn check_once(
        &mut self,
        pid: i32,
        element: crate::cf::CFRef,
        receipt: spritz_core::dictation::DictationReceipt,
    ) {
        use crate::{ax, secure_input::is_secure_event_input_enabled};
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            if is_secure_event_input_enabled() {
                return;
            }
            let snap = ax::inspect_focused_element_for_pid(pid, 0.08);
            if !snap.have_field_info
                || snap.is_secure
                || !snap.is_editable
                || snap.element.as_ref() != Some(&element)
                || is_secure_event_input_enabled()
            {
                return;
            }
            let Some((value, caret, len)) = ax::read_field_value_and_selection(&element, 0.08)
            else {
                return;
            };
            let candidate = receipt.correction(
                &value,
                caret,
                len,
                ax::verify_focused_element_fast(pid, &element),
                !is_secure_event_input_enabled(),
            );
            let _ = tx.send(candidate);
        });
    }
}
