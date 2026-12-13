#!/bin/bash
# Silent audio conversion and optional local recognizer test. No live mic.
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d "${TMPDIR:-/tmp}/spritz-comparison.XXXXXX")
trap 'rm -rf "$d"' EXIT
xcrun swiftc -swift-version 6 -module-cache-path "$d/cache" macos/Sources/SpritzApp/ComparisonPCM.swift scripts/comparison/AudioFixture.swift -o "$d/fixture"
"$d/fixture"
echo "Passed 16, 44.1 and 48 kHz mono and stereo conversions"
if [[ "${1:-}" == --whisper ]]; then
  rustc --edition 2021 -O scripts/comparison/fixture.rs -o "$d/compare"
  "$d/fixture" /opt/homebrew/opt/whisper-cpp/share/whisper-cpp/jfk.wav | "$d/compare"
fi
