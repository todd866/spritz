import AppKit
import SwiftUI

@MainActor
final class DictationReviewWindow: NSWindow {
    private let bridge: SpritzBridge
    let session: UInt64?

    init(bridge: SpritzBridge) {
        self.bridge = bridge
        let source = bridge.reviewSource()
        session = source?.session
        super.init(contentRect: NSRect(x: 0, y: 0, width: 520, height: 510),
                   styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        title = "Dictation review"
        isReleasedWhenClosed = false
        isRestorable = false
        contentMinSize = NSSize(width: 460, height: 510)
        contentView = NSHostingView(rootView: DictationReview(bridge: bridge, source: source))
    }

    override func close() {
        bridge.endReview()
        contentView = nil
        super.close()
    }
}

struct DictationReview: View {
    let bridge: SpritzBridge
    @State private var sample: ReviewSource?
    @State private var intended: String
    @State private var topic = "General"
    @State private var history: String
    @State private var message = ""
    @State private var confirmingErase = false
    @State private var confirmingForget = false
    @State private var source = "Inserted"
    @State private var rememberedPair = ""
    private let preview: Bool

    init(bridge: SpritzBridge, source current: ReviewSource?, preview: Bool = false) {
        self.bridge = bridge
        self.preview = preview
        _topic = State(initialValue: preview ? "Names" : "General")
        _sample = State(initialValue: current)
        _intended = State(initialValue: current?.candidate ?? current?.text ?? "")
        _history = State(initialValue: preview ? "Sample history · Names\nNearby vs inserted · 2 better · 1 tied · 0 worse\nApple vs inserted · 1 better · 2 tied · 0 worse" : bridge.reviewHistory())
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let sample {
                let pair = preview ? "sprint → Spritz" : bridge.previewSpelling(sample.session, topic: topic, intended: intended)
                let transcript = source == "Whisper" ? sample.whisper : source == "Apple" ? sample.apple : source == "Nearby" ? sample.nearby : sample.text
                let timing = source == "Whisper" ? sample.whisperMs : source == "Apple" ? sample.appleMs : sample.observedMs
                HStack {
                    if sample.whisper != nil || sample.apple != nil || sample.nearby != nil {
                        Picker("Transcript", selection: $source) {
                            Text("Inserted").tag("Inserted")
                            if sample.nearby != nil { Text("Nearby").tag("Nearby") }
                            if sample.apple != nil { Text("Apple").tag("Apple") }
                            if sample.whisper != nil { Text("Whisper").tag("Whisper") }
                        }.pickerStyle(.segmented).labelsHidden()
                    } else {
                        Text("Inserted text").font(.headline)
                    }
                    Spacer(minLength: 4)
                    if let timing {
                        Text("\(timing) ms").font(.callout.monospacedDigit()).foregroundStyle(.secondary)
                            .fixedSize().help("Time from Fn release. Nearby uses the inserted text observation time.")
                    }
                }
                if sample.pending == true {
                    Label("Whisper is processing · save now to skip it", systemImage: "clock")
                        .font(.caption).foregroundStyle(.secondary)
                } else if sample.failed == true {
                    Label("No Whisper result", systemImage: "waveform.slash").font(.caption).foregroundStyle(.secondary)
                }
                ScrollView {
                    Text(transcript ?? sample.text).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }.padding(8).frame(minHeight: 46, maxHeight: 86)
                    .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 6))
                    .id(source)
                HStack {
                    Text("What I meant").font(.headline)
                    Spacer()
                    Picker("Topic", selection: $topic) {
                        ForEach(["General", "Medical", "Names", "Numbers", "Technical"], id: \.self) {
                            Text($0).tag($0)
                        }
                    }.fixedSize()
                }
                if let edit = sample.candidate {
                    HStack {
                        Label("Edit detected in the original field", systemImage: "pencil")
                            .font(.callout).foregroundStyle(.secondary)
                        Spacer()
                        Button(intended == sample.text ? "Use edit" : "Use original") {
                            intended = intended == sample.text ? edit : sample.text
                        }
                        .controlSize(.small)
                    }
                }
                TextEditor(text: $intended)
                    .autocorrectionDisabled()
                    .accessibilityLabel("What I meant")
                    .frame(minHeight: 68)
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(.quaternary))
                HStack {
                    if !pair.isEmpty {
                        Toggle(isOn: Binding(get: { rememberedPair == pair }, set: { rememberedPair = $0 ? pair : "" })) {
                            Text("Remember " + pair).fixedSize(horizontal: false, vertical: true)
                        }.toggleStyle(.checkbox).help("Store this pair on this Mac for future nearby suggestions.")
                    } else {
                        Text("Saves counts and context only.").font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button(intended == sample.text ? "Confirm exact" : "Save comparison") {
                        let remember = !pair.isEmpty && rememberedPair == pair
                        let result = bridge.confirmReview(sample.session, topic: topic, intended: intended, remember: remember)
                        if let saved = result["history"] {
                            history = saved
                            discard(remember ? (result["remembered"] == "true" ? "Comparison and spelling saved on this Mac." : "Comparison saved. Spelling could not be saved.") : "Comparison saved on this Mac.")
                        } else {
                            message = result["error"] ?? "Unable to save."
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(intended.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            } else if message.isEmpty {
                Text("No recent insertion to review").font(.headline)
                Text("After holding Fn, wait for the text to appear in an editable field. Reopen this window within two minutes. Some apps hide text from Spritz.")
                    .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            if !message.isEmpty { Text(message).font(.callout).textSelection(.enabled) }
            Divider()
            HStack {
                Text("Local history").font(.headline)
                Spacer()
                Button("Forget spellings…") { confirmingForget = true }.controlSize(.small)
                    .confirmationDialog("Forget all learned spelling pairs on this Mac?", isPresented: $confirmingForget) {
                        Button("Forget spellings", role: .destructive) {
                            rememberedPair = ""
                            message = bridge.forgetSpellings() ? "Learned spellings deleted." : "Unable to delete spellings."
                        }
                    }
                Button("Clear history…") { confirmingErase = true }.controlSize(.small)
                    .confirmationDialog("Delete all saved dictation comparisons?", isPresented: $confirmingErase) {
                        Button("Delete all", role: .destructive) {
                            history = bridge.reviewHistory(erase: true)
                            if sample == nil { message = "" }
                        }
                    }
            }
            ScrollView {
                Text(history).monospacedDigit().textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }.frame(minHeight: 64)
            Text("Up to 100 reviews · 30 days · timings from Fn release")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(16)
        .onChange(of: intended) { rememberedPair = "" }
        .onChange(of: topic) { rememberedPair = "" }
        .task(id: sample?.session) {
            guard let id = sample?.session, !preview else { return }
            var tick = 0
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(1)) } catch { return }
                tick += 1
                guard sample?.session == id, !Task.isCancelled else { return }
                if tick <= 22, let refreshed = bridge.reviewSource(), refreshed.session == id {
                    // Refresh only observations. Never overwrite the user's reference.
                    sample = refreshed
                } else if !bridge.reviewValid(id) {
                    bridge.endReview()
                    discard("Review expired. Reopen for the latest dictation.")
                    return
                }
            }
        }
    }

    private func discard(_ status: String) {
        rememberedPair = ""
        sample = nil
        intended = ""
        message = status
    }
}
