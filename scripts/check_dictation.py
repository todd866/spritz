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
    for events in attempts:
        counts["first_audio"] += int("first_audio" in events)
        terminal = [k for k in ("completed", "cancelled", "failed") if k in events]
        outcome = max(terminal, key=events.get) if terminal else "no_terminal_event"
        counts[outcome] += 1
        if outcome == "completed" and "stop_requested" in events:
            delay = events["completed"] - events["stop_requested"]
            if delay >= 0:
                latencies.append(delay)
    counts["release_to_completion_median_ms"] = (
        round(statistics.median(latencies)) if latencies else None)
    return counts


def log_lines(root, since):
    for log in root.glob("*/*/*/*.log"):
        try:
            if log.stat().st_mtime >= since.timestamp():
                with log.open(errors="replace") as stream:
                    yield from stream
        except OSError:
            continue


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=int, default=24, choices=range(1, 169), metavar="1..168")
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
    print(json.dumps({
        "version": metadata.get("CFBundleShortVersionString"),
        "bundle_recognized": metadata.get("CFBundleIdentifier") in {"com.openai.codex", "com.openai.chat"},
        "fn_binding": fn,
        "helper_present": (app / "Contents/Resources/native/bare-modifier-monitor").is_file(),
        "since_utc": since.isoformat(timespec="seconds"),
        "observations": stats if stats["holds"] else None,
    }, indent=2))


if __name__ == "__main__":
    main()
