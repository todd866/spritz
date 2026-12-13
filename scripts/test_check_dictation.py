import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from datetime import datetime, timezone

from check_dictation import collect, summarize, spritz_counts


def line(key, stage, ms):
    return (f"2026-12-12T03:00:00Z info dictation.startup attemptId={key} "
            f"stage={stage} elapsedMs={ms} startGesture=press-and-hold "
            "surface=global bareModifier=true")


class CheckDictation(unittest.TestCase):
    def read(self, lines):
        return summarize(collect(lines, datetime(2026, 12, 12, tzinfo=timezone.utc)))

    def test_replayed_and_disordered(self):
        lines = [line("private", "completed", 1300), line("private", "renderer_start", 0),
                 line("private", "stop_requested", 1000)]
        summary = self.read(lines + lines)
        self.assertEqual(summary["completed"], 1)
        self.assertEqual(summary["release_to_completion_median_ms"], 300)
        self.assertNotIn("private", str(summary))

    def test_exclusions_and_missing_terminal(self):
        event = line("one", "renderer_start", 0)
        summary = self.read([event, event.replace("global", "local").replace("one", "two"),
                             event.replace("2026", "2025").replace("one", "three"),
                             line("four", "failed", 3), "bad line"])
        self.assertEqual(summary["holds"], 1)
        self.assertEqual(summary["no_terminal_event"], 1)
        self.assertEqual(summary["failed"], 0)

    def test_disjoint_utc_buckets_and_allowlist(self):
        with TemporaryDirectory() as d:
            p = Path(d) / "metrics.json"
            self.assertIsNone(spritz_counts(p, 10, 2))
            p.write_text(json.dumps({"days": {
                "8": {"fnHold": {"count": 40}},
                "9": {"nativeRecovered": {"count": 2}, "fnHold": {"count": "hidden"}},
                "10": {"private": {"count": 1}, "nativeTranscriptCaptured": {"count": 3}},
                "11": {"fnHold": {"count": 99}}
            }}))
            self.assertEqual(spritz_counts(p, 10, 2), {
                "1970-01-10": {"nativeRecovered": 2}, "1970-01-11": {"nativeTranscriptCaptured": 3}
            })
            p.write_text("invalid")
            self.assertIsNone(spritz_counts(p, 10, 2))

    def test_completion_latency_samples_have_a_stop_and_valid_order(self):
        lines = []
        for n in range(1, 21):
            lines.extend([line(n, "renderer_start", 5), line(n, "first_audio", 95),
                          line(n, "stop_requested", 500), line(n, "completed", 500+n)])
        lines.extend([line("missing", "renderer_start", 0), line("missing", "completed", 9000)])
        summary = self.read(lines)
        self.assertEqual(summary["timed_completions"], 20)
        self.assertEqual(summary["release_to_completion_p95_ms"], 19)
        self.assertEqual(summary["start_to_first_audio_median_ms"], 90)

    def test_cancelled_is_not_a_failure(self):
        summary = self.read([line("one", "renderer_start", 0), line("one", "cancelled", 10)])
        self.assertEqual(summary["cancelled"], 1)
        self.assertEqual(summary["failed"], 0)
        self.assertIsNone(summary["release_to_completion_median_ms"])

if __name__ == "__main__":
    unittest.main()
