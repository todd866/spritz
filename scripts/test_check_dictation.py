import unittest
from datetime import datetime, timezone

from check_dictation import collect, summarize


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

    def test_cancelled_is_not_a_failure(self):
        summary = self.read([line("one", "renderer_start", 0), line("one", "cancelled", 10)])
        self.assertEqual(summary["cancelled"], 1)
        self.assertEqual(summary["failed"], 0)
        self.assertIsNone(summary["release_to_completion_median_ms"])

if __name__ == "__main__":
    unittest.main()
