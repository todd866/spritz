# Spritz

Clean-room native Rust + SwiftUI/AppKit keyboard-first emoji picker for macOS. Apple Silicon, macOS 14+, MIT licensed.

<table>
  <tr>
    <th>Light</th>
    <th>Dark</th>
  </tr>
  <tr>
    <td><img src="docs/screenshots/picker-light.png" alt="Spritz emoji picker in light mode" width="330"></td>
    <td><img src="docs/screenshots/picker-dark.png" alt="Spritz emoji picker in dark mode" width="330"></td>
  </tr>
</table>

## Features

- **One-key muscle memory (`1`–`0` & `a`–`z`):** Tap `Fn`/Globe (or `⌃⌘Space`) to open Spritz anchored to your caret, then press a single key to insert immediately at your cursor. Drag and drop any emoji onto a `1`–`0` or `a`–`z` slot to assign or swap; drag an assigned slot outside the grid to unbind it.
- **Direct Unicode insertion (never clobbers your clipboard):** Pastes via `CGEventKeyboardSetUnicodeString` with UTF-16-safe chunking (at most 20 UTF-16 code units per event). Automatically detects macOS Secure Event Input (`IsSecureEventInputEnabled` / IOKit holder PID) and switches cleanly to a local key-monitor and copy fallback when protected fields block synthetic events.
- **Fuzzy search & local context suggestions:** `fzy`-ranked search across 1,906 Emojibase v16 emojis with skin-tone support, plus local surrounding-text suggestions via Accessibility (including live async AX refresh for Chromium/Electron `contenteditable` fields).
- **Hold-`Fn` dictation pass-through & optional text-review strip:** A quick `Fn` tap invokes Spritz; holding `Fn` passes cleanly through to system or ChatGPT dictation without interference. Settled dictation diffs are captured locally and can surface side-by-side alternatives in the bottom strip:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/picker-review-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/picker-review-light.png">
  <img alt="Spritz picker with dictation text-review strip" src="docs/screenshots/picker-review-light.png" width="350">
</picture>

- **Compact single-screen settings, Touch Bar bridge & local-only telemetry:** Manage permissions, Globe/`⌃⌘Space` replacement, `SMAppService` Launch at Login, skin tone, and text review from one compact popover. Schema-v1 Touch Bar IPC (`--bridge-status`, `--show-picker`, `--enable-login`) and 90-day local operational telemetry (`--telemetry`) stay strictly on disk with zero network calls or third-party analytics.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.png">
  <img alt="Spritz settings popover" src="docs/screenshots/settings-light.png" width="350">
</picture>

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Fn` / Globe tap or `⌃⌘Space` | Toggle Spritz at the active caret (mouse cursor fallback) |
| `1`–`0`, `a`–`z` | Insert that slot's bound emoji and close (when not typing in Search) |
| Click **Search emoji** | Enter fuzzy search mode (`Backspace` edits query; disables `1`–`0`/`a`–`z` triggers) |
| `↑` `↓` `←` `→` | Navigate slots or search grid |
| `Return` / `Tab` | Insert selected emoji and close |
| `Shift+Return` / `Shift+Click` | Insert selected emoji and keep Spritz open |
| `Esc` | Dismiss picker |
| `Tab` / `Shift+Tab` (strip active) · `Fn+Tab` | Cycle dictation alternatives; press `Return` or **Use** to apply |
| Drag & drop | Drop an emoji onto a `1`–`0` or `a`–`z` slot to assign/swap; drag out to unbind |

## Download

Signed and notarized macOS builds (`Spritz-0.5.0.dmg`, Apple Silicon, macOS 14+) are available on [GitHub Releases](https://github.com/todd866/spritz/releases/latest).

## Spritz for iOS

Spritz also ships a clean-room iPhone custom keyboard extension (`SpritzKeyboard`) and companion host app (`SpritzMobile`) powered by the exact same Rust core crate (`crates/spritz-core`):

<table>
  <tr>
    <th>Light</th>
    <th>Dark</th>
    <th>Editing Bar</th>
    <th>Emoji Mode</th>
  </tr>
  <tr>
    <td><img src="docs/screenshots/ios-keyboard-light.png" alt="Spritz iOS keyboard in light mode" width="180"></td>
    <td><img src="docs/screenshots/ios-keyboard-dark.png" alt="Spritz iOS keyboard in dark mode" width="180"></td>
    <td><img src="docs/screenshots/ios-tools-dark.png" alt="Spritz iOS editing instrument bar" width="180"></td>
    <td><img src="docs/screenshots/ios-emoji-dark.png" alt="Spritz iOS emoji mode" width="180"></td>
  </tr>
</table>

- **Ergonomic deck & number row:** Direct UIKit touch handling (`touchesBegan`/`touchesMoved`) with multi-touch rollover, an optional compact `1`–`0` top row, downward flick secondary symbols (`! @ # $ % ...`), and long-press accent/alternate popups (`e` → `é è ê ë €`, `.` → `.com .au`).
- **Touch-coordinate spatial autocorrect & 1-tap Backspace undo:** Ranked across a 22,229-word on-device lexicon (`FrequencyWords` MIT + Australian/UK, clinical, developer, and contraction overlays) with AU/UK/US spelling protection (`colour`, `dyspnoea`, `oedema` are never "corrected" to US). Pressing `⌫` immediately after an auto-correction reverts your literal word and adds it to rejected corrections so it won't hijack you twice.
- **Sub-millisecond Rust glide typing:** Endpoint-indexed polyline decoder runs in process with smart trailing punctuation handling.
- **Gestures & editing instrument bar:** Horizontal spacebar drag moves the cursor character-by-character; swiping left from `⌫` deletes the previous word with an instant `↺` Undo pill. Toggle the compact `38 pt` instrument bar (`← → Sel ↶ Copy Paste Snips`) for fast cursor control, clipboard ops, and `/` text snippets (`/shrug`, `/check`, `/arrow`).
- **Inline Emoji Mode with live search & context hints:** Surfaces context-matched emoji pills right in the candidate bar (`☕` when typing about coffee), plus `Suggested`, `Pinned (1–0)`, `Recent`, and `All` grids with `fzy` search over QWERTY.
- **100% on-device privacy:** Zero keystroke logging, zero telemetry upload, and works completely offline even with **Allow Full Access** turned off (Full Access is only used by the optional Paste button).

### Build for iOS

Requires Xcode (iOS 17+ SDK), [`xcodegen`](https://github.com/yonaskolb/XcodeGen), and the Rust iOS targets:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
./scripts/build-ios-core.sh
xcodegen generate --spec ios/project.yml --project ios
```

Open `ios/SpritzMobile.xcodeproj` or build via `xcodebuild`. Personal signing team IDs stay out of version control by putting `DEVELOPMENT_TEAM = YOUR_TEAM_ID` in `~/.config/spritz/ios-private.xcconfig` (automatically included if present by [`ios/Config/Base.xcconfig`](ios/Config/Base.xcconfig)).

## Build & Install (macOS)

### Requirements

- macOS 14 or later (Sonoma+; renders native `NSGlassEffectView` Liquid Glass on macOS 26+)
- Rust toolchain (`cargo`, stable)
- Xcode / Swift 6 toolchain

### Build & Test

```sh
cargo test --workspace
./scripts/build.sh --release
```

This builds `libspritz_macos.a` in Rust, links the 6-file SwiftUI/AppKit shell against system frameworks only, and outputs `target/bundle-release/Spritz.app`. Pass `--debug` instead of `--release` for debug builds.

### Install Locally

```sh
./scripts/install-local.sh
```

`install-local.sh` builds the release bundle, signs it with `SPRITZ_SIGN_IDENTITY` (or auto-detects a `Developer ID Application` certificate in your keychain, falling back to ad-hoc `-` signing), backs up any previous `/Applications/Spritz.app` to `~/.local/state/spritz/previous-app/`, installs into `/Applications/Spritz.app`, launches it cleanly in the background, and verifies the live `CGEventTap`.

Set a custom signing identity when needed:

```sh
SPRITZ_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" ./scripts/install-local.sh
```

### Required Permissions

Grant both permissions in **System Settings → Privacy & Security** so Spritz can intercept `Fn` taps, detect your caret position, and insert text directly:

- **Accessibility** — caret bounds lookup, surrounding context, synthetic Unicode keystrokes
- **Input Monitoring** — low-latency `CGEventTap` for `Fn` tap vs hold detection and instant slot keys

## Configuration & CLI

User configuration and state live in standard XDG-style paths:

- Config: `~/.config/spritz/config.toml` (skin tone, `Fn` tap, `⌃⌘Space` replacement, Launch at Login, excluded bundle IDs, text review provider)
- State: `~/.local/state/spritz/state.json` (pinned `1`–`0` slots, `a`–`z` letter bindings, recents, usage counts)
- Telemetry: 90-day local-only summary stored in `~/Library/Application Support/Spritz/telemetry.json`

CLI flags supported by `/Applications/Spritz.app/Contents/MacOS/Spritz`:

- `--telemetry` — print the 90-day local operational telemetry report
- `--bridge-status` — print Touch Bar bridge schema v1 JSON state
- `--show-picker` / `--enable-login` — dispatch Touch Bar bridge commands (`--request-id`, `--expected-pid`, `--focus-generation`, `--instance-id`)
- `--render-preview <dir>` — render headless light/dark UI PNGs without taking focus

If you have existing `UserDefaults` preferences in `~/Library/Preferences/io.github.todd866.Spritz.plist`, migrate them once into `config.toml` and `state.json`:

```sh
python3 scripts/migrate_prefs.py --dry-run
python3 scripts/migrate_prefs.py
```

## Architecture

| Component | Responsibility |
| --- | --- |
| [`crates/spritz-core`](crates/spritz-core) | Pure Rust library with zero OS/UIKit/AppKit dependencies: Emojibase v16 catalog, `fzy` fuzzy search, `1`–`0` & `a`–`z` slot model, context matcher, spatial QWERTY keyboard engine (`keyboard.rs`), 22k MIT lexicon, glide decoder, `FnGesture` state machine, UTF-16 chunker, `VoiceBackend` trait, Touch Bar policy/state, local telemetry, config/state persistence |
| [`crates/spritz-macos`](crates/spritz-macos) | macOS platform I/O staticlib exposing C-ABI (`spritz_ffi.h`): `CGEventTap`, `AXObserver` + async AX cache, caret locator, chunked `CGEvent` Unicode inserter, Secure Input detector, dictation diff capture, Touch Bar state I/O |
| [`crates/spritz-ios`](crates/spritz-ios) | iOS staticlib (`SpritzCore.xcframework`) exposing C-ABI (`spritz_ios_ffi.h`) for key taps, spatial autocorrect, glide decoding, snippets, skin-tone-aware emoji search/pinning, and App Group state sync |
| [`macos`](macos) | Thin SwiftUI + AppKit shell (`NonActivatingPanel`, Liquid Glass chrome, menu bar item, compact settings, Touch Bar listener, `SMAppService`) |
| [`ios`](ios) | `SpritzKeyboard` (`UIInputViewController` UIKit touch deck, flick hints, accents, glide trail, spacebar trackpad, editing bar, emoji grid) and 3-tab `SpritzMobile` host app |

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for module details and how the OS-agnostic `spritz-core` crate and shadow-first `VoiceBackend` trait work across both macOS and iOS.

## License & Third-Party Notices

- Code: [MIT License](LICENSE)
- Bundled emoji catalog (`emojibase-data` v16), English lexicon (`hermitdave/FrequencyWords`), and Rust crate attributions: [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md)

### Checking Fn after a ChatGPT update

Spritz distinguishes a quick Fn tap from a hold at 300 ms. The macOS event tap returns the original modifier event, so ChatGPT can receive it independently. ChatGPT records, transcribes and inserts the text in pass-through mode. Spritz can offer a separate local review of a change in the focused field. The settings indicator observes ChatGPT's helper process. It does not route audio.

The helper may start after the main app. Spritz rechecks after 1, 2, 4, 8, 15 and 30 seconds before returning to once per minute. The Spritz keyboard listener pauses while Settings has keyboard focus and resumes when you switch back to a document if permissions and pause settings allow it. A process query error shows “Fn status unavailable”. This alone does not establish that dictation failed.

Run the local diagnostic after a normal hold.

```sh
python3 scripts/check_dictation.py --hours 24
```

The command reads bundle metadata, the Fn keybinding and local startup events since the later of the requested cutoff or the bundle modification time. It does not initiate recording, request permissions, read the clipboard, launch ChatGPT, save transcripts or send a network request. The output contains aggregate counts only. Missing observations or a changed log format are inconclusive. A completion event measures the renderer’s lifecycle. Confirm insertion separately in a disposable text field. The report gives median time to first audio and release-to-completion median and p95. The latter two exclude speaking time.

Add `--spritz-days 2` for the installed Spritz version and separate UTC day counts. A ChatGPT completion can occur without Spritz ever seeing stable text. The Spritz counts can include other app versions and time windows. Do not divide one set of counters by the other. The diagnostic skips missing metrics.

Spritz waits for three matching reads of the changed text and its caret or selection. It tolerates a delayed caret, field read error or inconsistent text for up to 1.5 seconds at a time. If the editor leaves exactly the inserted text selected, Spritz allows local review only. It skips replacement and Antigravity for that observation.

### Reviewing a dictation on Mac

Choose **Review Last Dictation…** from the menu bar within two minutes of a stable insertion. Check the original, edit **What I meant** and choose a topic. **Confirm exact** records a good sample. **Save comparison** records a correction. Neither changes the destination document. A new hold replaces the previous opportunity. Unreadable fields, secure input, changed focus during capture, expired sessions and manual whole-field analysis do not provide review samples.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/review-dark.png">
  <img src="docs/screenshots/review-light.png" alt="Review a single name correction across four sources with sample data" width="460">
</picture>

The comparison uses the text Spritz saw inserted. This may include changes made by the destination app. The reference is what you explicitly confirm, never a guess based on subsequent typing. Comparisons use case-insensitive Unicode word boundaries and count substitutions, missing words and extra words against the reference. Exact matching also checks formatting. Both inputs are limited to 512 words and 16,000 UTF-8 bytes. The delay includes polling and settling time after Fn release.

Only confirmed metadata is written to `~/Library/Application Support/Spritz/dictation-reviews.json` with owner-only permissions. It includes UTC day, available ChatGPT build, broad app category, field state, topic, observed delay, reference word count, edit counts and exact-match flag. No words, audio, surrounding text, window titles or bundle identifiers are stored there. The comparison does not call a network service or modify the existing optional Antigravity text review setting.

History groups the selected samples by build and topic. Include some correct samples for comparison. A history of just problem cases cannot estimate general accuracy. History is limited to the latest 100 entries and pruned to 30 UTC days on read or save. Use **Clear history…** to delete it. Run `lean +leanprover/lean4:v4.36.0 --run proofs/Feedback.lean | diff - proofs/feedback.txt` to check the save decision vectors against the Lean proof. Rust tests replay all 16 combinations.

#### Reusing an edit from the original field

Correct a word in place, leave the cursor in the dictated phrase and choose **Review Last Dictation…** before changing apps. When you open review, Spritz makes one bounded accessibility read on a background thread. It suggests a small local change only if the original field and surrounding text still match. Choose **Use original** to reject a suggestion, or edit **What I meant** before confirming. Ordinary continuations and substantial rewrites are excluded by a heuristic. The app cannot tell who made the edit. Check suggestions before saving.

Opening the review transfers a read-only draft into the window. It does not transfer permission to replace text. Closing the window, starting another dictation, switching to another application, sleep, or the original two-minute deadline invalidates the draft. There is no background keystroke capture. The field can still contain an initial transcription error before Spritz first observes stable text. In that case use manual review.

Check the candidate and window rules with `lean +leanprover/lean4:v4.36.0 --run proofs/Correction.lean | diff - proofs/correction.txt` and `cargo test --workspace -j 2`.

### Nearby spelling and optional speech comparison

Hold Fn as usual. ChatGPT inserts first. Tap Fn after the text settles to see **Nearby** when a single spelling change is supported by the same field. Check the suggestion and press **Use** to apply it. Switching fields or editing the original can make replacement unavailable.

The Rust matcher uses at most 320 UTF-16 units either side of the inserted span. It can join “swift ui” when SwiftUI is nearby. It skips ambiguous matches and observations more than four seconds after release. A personal mapping also requires its destination spelling to appear nearby. For example, add this table to the end of config.toml, or add the entry to the existing table.

```toml
[context_aliases]
sprint = "Spritz"
```

Use lowercase spoken forms and exact target spellings. The accessibility adapter can read a full field to isolate the insertion and verify replacements. Nearby context stays in memory and is excluded from prompts and history. The separate Antigravity review can process the original dictation when enabled. Choose **Text review → Off** to disable that step.

On macOS 27 or later, enable either or both comparisons in Settings. Both are off at launch and require microphone access.

- **Compare with Apple** uses an installed English speech model. The separate Australian English download button installs the model without starting capture.
- **Compare with Whisper** uses a local `whisper-cli` in `/opt/homebrew/bin` or `/usr/local/bin` and `~/.local/share/whisper-models/ggml-large-v3-turbo-q5_0.bin`. It pipes audio directly to the CPU recogniser after release. Spritz runs no server and writes no audio files.

The comparisons share one additional microphone input during eligible Fn holds. Capture starts after hold detection and can miss the first word. It stops at release or 60 seconds. Spritz ignores Apple results more than five seconds after release and Whisper results more than 20 seconds after release. ChatGPT never waits for these results.

**Review Last Dictation…** updates as results arrive. Saving scores only the available alternatives against your confirmed wording. Fewer word edits wins, with an exact match breaking ties. History includes per-source edit counts, exact-match flags and completion times when available. Compare similar samples, including names, numbers and medical terms, before drawing conclusions about accuracy or speed.

**Simulated +250 ms** tests whether using nearby names and another transcript would have helped. For a verified insertion with a local result, Spritz considers results available within 250 ms of the stable field observation. If that observation took over four seconds or no results met the deadline, the sample counts as late. A proposed change needs one unambiguous nearby spelling, agreement on the remaining words and no conflicting timely result. Spritz chooses before using your confirmed wording to score the change. Only the outcome is added to the record. This experiment never changes the destination text or adds a delay.

Run `scripts/test-comparison.sh` for silent audio conversion tests or add `--whisper` to transcribe the Homebrew sample on Apple Silicon. Neither test opens the microphone. Check the decision vectors replayed by Rust with the following commands.

```sh
for name in Context Capture Choice Listening; do
  lean +leanprover/lean4:v4.36.0 --run "proofs/$name.lean" | diff - "proofs/$(echo "$name" | tr A-Z a-z).txt" || exit 1
done
```

#### Remember a correction

Switch between **Inserted**, **Nearby**, **Apple** and **Whisper** to inspect the available results without changing the reference text. For **Names** and **Technical** reviews, Spritz can offer **Remember** for a single replacement of up to three spoken words with one mixed-case name. The checkbox starts off and resets when you edit the reference or change topic. Only select it for a pair you want to keep.

Checked pairs are stored separately from history in the owner-only file `~/Library/Application Support/Spritz/dictation-spellings.json`. Up to 128 pairs remain until **Forget spellings…** is used. **Clear history…** deletes comparison records only. Manual config aliases take precedence and are unaffected by both controls. A remembered spelling still requires the target name nearby and explicit use. No personal vocabulary is sent to a transcription service by this feature.

The report groups paired word edits and wins by ChatGPT build and topic. Time percentiles use nearest ranks over the same timed pairs in each group. Apple and Whisper times end at each local final result. Inserted time ends at the stable field observation. A low sample count or selective reviews limit what the comparison can tell you.

Check the opt-in decision with `lean +leanprover/lean4:v4.36.0 --run proofs/Spelling.lean | diff - proofs/spelling.txt`.

### Verified local upgrade

Both Mac install scripts use `scripts/install-verified.sh`. To verify a signed candidate without touching the running application, run `scripts/install-verified.sh target/bundle-release/Spritz.app --check`. Installation verifies the staged bundle and backs up the installed copy before stopping it. The installer exchanges bundles atomically, starts Spritz in the background and verifies the new process and keyboard event tap. Failed launch checks trigger rollback. An unavailable existing tap stops the update before shutdown. This procedure preserves the ChatGPT Fn binding.
