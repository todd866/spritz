import AppKit
import SwiftUI

@MainActor
final class DictationReviewWindow: NSWindow {
    init(bridge: SpritzBridge) {
        super.init(contentRect: NSRect(x: 0, y: 0, width: 520, height: 510),
                   styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        title = "Dictation review"
        isReleasedWhenClosed = false
        isRestorable = false
        contentMinSize = NSSize(width: 420, height: 430)
        contentView = NSHostingView(rootView: DictationReview(bridge: bridge))
    }

    override func close() {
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

    init(bridge: SpritzBridge, fixture: ReviewSource? = nil) {
        self.bridge = bridge
        let current = fixture ?? bridge.reviewSource()
        _sample = State(initialValue: current)
        _intended = State(initialValue: current?.text ?? "")
        _history = State(initialValue: fixture == nil ? bridge.reviewHistory() : "No saved reviews yet.")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let sample {
                Text("Inserted text").font(.headline)
                ScrollView {
                    Text(sample.text).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                }.frame(minHeight: 48, maxHeight: 92)
                HStack {
                    Text("What I meant").font(.headline)
                    Spacer()
                    Picker("Topic", selection: $topic) {
                        ForEach(["General", "Medical", "Names", "Numbers", "Technical"], id: \.self) {
                            Text($0).tag($0)
                        }
                    }.fixedSize()
                }
                TextEditor(text: $intended)
                    .autocorrectionDisabled()
                    .accessibilityLabel("What I meant")
                    .frame(minHeight: 68)
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(.quaternary))
                HStack {
                    Text("Saves counts and context only. Leaves your document unchanged.")
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    Spacer()
                    Button(intended == sample.text ? "Confirm exact" : "Save comparison") {
                        let result = bridge.confirmReview(sample.session, topic: topic, intended: intended)
                        if let saved = result["history"] {
                            history = saved
                            discard("Comparison saved on this Mac.")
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
            Text("Up to 100 reviews over 30 days. Timing runs from Fn release to stable text observed by Spritz.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(16)
        .task(id: sample?.session) {
            guard let id = sample?.session else { return }
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(1)) } catch { return }
                if bridge.reviewSource()?.session != id {
                    discard("Review expired. Reopen for the latest dictation.")
                    return
                }
            }
        }
    }

    private func discard(_ status: String) {
        sample = nil
        intended = ""
        message = status
    }
}
