#!/usr/bin/env python3
"""Read-only macOS Fn diagnostics. Emit aggregate event counts and timings only."""
import argparse
import json
import plistlib
import re
import statistics
from datetime import datetime, timedelta, timezone
from pathlib import Path

EVENT = re.compile(r'\b(attemptId|stage|elapsedMs|startGesture|surface|bareModifier)=([^\s]+)')
STAGES = {"renderer_start", "recording_started", "first_audio", "stop_requested",
          "completed", "cancelled", "failed"}


def collect(lines, since):
    attempts = {}
    for line in lines:
        if " dictation.startup " not in line:
            continue
        fields = dict(EVENT.findall(line))
        if (fields.get("surface") != "global" or fields.get("bareModifier") != "true"
                or fields.get("startGesture") != "press-and-hold"
                or fields.get("stage") not in STAGES or not fields.get("attemptId")):
            continue
        try:
            stamp = datetime.fromisoformat(line.split()[0].replace("Z", "+00:00"))
            elapsed = float(fields["elapsedMs"])
        except (IndexError, ValueError, KeyError):
            continue
        if stamp.tzinfo is None or stamp < since or not 0 <= elapsed < 86400000:
            continue
        events = attempts.setdefault(fields["attemptId"], {})
        events[fields["stage"]] = max(events.get(fields["stage"], 0), elapsed)
    return [x for x in attempts.values() if "renderer_start" in x]


def summarize(attempts):
    counts = {"holds": len(attempts), "first_audio": 0, "completed": 0,
              "cancelled": 0, "failed": 0, "no_terminal_event": 0}
    latencies = []
    starts = []
    for events in attempts:
        counts["first_audio"] += int("first_audio" in events)
        if "first_audio" in events and events["first_audio"] >= events["renderer_start"]:
            starts.append(events["first_audio"] - events["renderer_start"])
        terminal = [k for k in ("completed", "cancelled", "failed") if k in events]
        outcome = max(terminal, key=events.get) if terminal else "no_terminal_event"
        counts[outcome] += 1
        if outcome == "completed" and "stop_requested" in events:
            delay = events["completed"] - events["stop_requested"]
            if delay >= 0:
                latencies.append(delay)
    counts["release_to_completion_median_ms"] = (
        round(statistics.median(latencies)) if latencies else None)
    counts["release_to_completion_p95_ms"] = (
        round(sorted(latencies)[(95 * len(latencies) - 1) // 100]) if latencies else None)
    counts["timed_completions"] = len(latencies)
    counts["start_to_first_audio_median_ms"] = round(statistics.median(starts)) if starts else None
    return counts


def log_lines(root, since):
    for log in root.glob("*/*/*/*.log"):
        try:
            if log.stat().st_mtime >= since.timestamp():
                with log.open(errors="replace") as stream:
                    yield from stream
        except OSError:
            continue


# Only aggregate counters. Never load review history, microphone data or spellings.
METRICS = ("fnHold", "nativeObservationStarted", "nativeBaselineFailed",
           "nativeDiffMismatch", "nativeCaretMismatch", "nativeFocusLost", "nativeReadFailed",
           "nativeInterrupted", "nativeCaptureTimeout", "nativeTranscriptCaptured",
           "nativeRecovered", "nativeSelected", "appleTrialReady", "whisperTrialStarted",
           "whisperTrialReady", "whisperTrialFailed", "whisperTrialTimeout")


def spritz_counts(path, today, days):
    try:
        data = json.loads(path.read_text())
    except (ValueError, OSError):
        return None
    if not isinstance(data, dict) or not isinstance(data.get("days"), dict):
        return None
    result = {}
    for day in range(today - days + 1, today + 1):
        bucket = data["days"].get(str(day))
        if not isinstance(bucket, dict):
            continue
        row = {}
        for key in METRICS:
            item = bucket.get(key)
            if not isinstance(item, dict):
                continue
            value = item.get("count")
            if type(value) is int and value >= 0:
                row[key] = value
        if row:
            result[datetime.fromtimestamp(day * 86400, timezone.utc).date().isoformat()] = row
    return result or None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=int, default=24, choices=range(1, 169), metavar="1..168")
    parser.add_argument("--spritz-days", type=int, choices=range(1, 91), metavar="1..90",
                        help="Include separate Spritz UTC day counts, including today")
    args = parser.parse_args()
    app = Path("/Applications/ChatGPT.app")
    since = datetime.now(timezone.utc) - timedelta(hours=args.hours)
    try:
        with (app / "Contents/Info.plist").open("rb") as stream:
            metadata = plistlib.load(stream)
        since = max(since, datetime.fromtimestamp(app.stat().st_mtime, timezone.utc))
    except (OSError, plistlib.InvalidFileException):
        parser.error("Cannot inspect the installed ChatGPT bundle.")
    try:
        bindings = json.loads((Path.home() / ".codex/keybindings.json").read_text())
        fn = any(isinstance(b, dict) and b.get("command") == "globalDictationHold"
                 and b.get("key") == "Fn" for b in bindings) if isinstance(bindings, list) else None
    except (OSError, ValueError):
        fn = None
    root = Path.home() / "Library/Logs/com.openai.codex"
    stats = summarize(collect(log_lines(root, since), since))
    report = {
        "version": metadata.get("CFBundleShortVersionString"),
        "bundle_recognized": metadata.get("CFBundleIdentifier") in {"com.openai.codex", "com.openai.chat"},
        "fn_binding": fn,
        "helper_present": (app / "Contents/Resources/native/bare-modifier-monitor").is_file(),
        "since_utc": since.isoformat(timespec="seconds"),
        "observations": stats if stats["holds"] else None,
    }
    if args.spritz_days:
        try:
            with Path("/Applications/Spritz.app/Contents/Info.plist").open("rb") as stream:
                report["installed_spritz"] = plistlib.load(stream).get("CFBundleShortVersionString")
        except (OSError, plistlib.InvalidFileException):
            report["installed_spritz"] = None
        report["spritz_utc_days"] = spritz_counts(
            Path.home() / "Library/Application Support/Spritz/telemetry.json",
            int(datetime.now(timezone.utc).timestamp()) // 86400, args.spritz_days)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
