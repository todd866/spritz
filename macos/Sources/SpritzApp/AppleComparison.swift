import Foundation
@preconcurrency import AVFoundation
import Speech

// A separate mic permission is requested only by the Settings action.
// Nothing from this path is ever written to a file or posted to the inserter.
@available(macOS 27, *)
private final class LocalSpeechInput: @unchecked Sendable {
    private let queue = DispatchQueue(label: "Spritz.AppleComparison")
    private let engine = AVAudioEngine()
    private var tapped = false
    private var ended = false
    private let stream = AsyncStream<AnalyzerInput>.makeStream(bufferingPolicy: .bufferingOldest(48))
    private var converter: AnalyzerInputConverter?
    private var failed = false
    var didFail: Bool { queue.sync { failed } }

    // All engine, format conversion and state changes run on this serial queue.
    func start(format: AVAudioFormat) -> AsyncStream<AnalyzerInput> {
        queue.async { [self] in
            guard !ended else { return }
            let mic = engine.inputNode
            let source = mic.outputFormat(forBus: 0)
            guard source.sampleRate > 0, source.channelCount > 0 else { fail(); return }
            converter = AnalyzerInputConverter(analyzerFormat: format)
            mic.installTap(onBus: 0, bufferSize: 1024, format: source) { [weak self] buffer, time in
                guard let self else { return }
                self.queue.async { self.feed(buffer, time) }
            }
            tapped = true
            do { try engine.start() } catch { fail() }
        }
        return stream.stream
    }

    private func feed(_ buffer: AVAudioPCMBuffer, _ time: AVAudioTime) {
        guard !ended, let converter else { return }
        do {
            for input in try converter.convert(buffer, at: time) {
                guard case .enqueued = stream.continuation.yield(input) else { fail(); return }
            }
        } catch { fail() }
    }

    private func fail() { failed = true; finish() }
    func stop() { queue.async { self.finish() } }
    private func finish() {
        guard !ended else { return }
        ended = true
        if tapped {
            engine.inputNode.removeTap(onBus: 0)
            engine.stop()
            do {
                for input in try converter?.flush() ?? [] {
                    if case .dropped = stream.continuation.yield(input) { failed = true }
                }
            } catch { failed = true }
        } else { failed = true }
        converter = nil
        stream.continuation.finish()
    }
}

@available(macOS 27, *)
@MainActor
final class AppleComparison {
    private var current: UInt64?
    private var input: LocalSpeechInput?
    private var worker: Task<Void,Never>?
    private var deadline: Task<Void,Never>?
    private var released = false
    let locale: Locale

    init(locale: Locale) { self.locale = locale }

    static func installedEnglish() async -> Locale? {
        guard SpeechTranscriber.isAvailable else { return nil }
        let installed = await SpeechTranscriber.installedLocales
        for region in ["AU","GB","US"] {
            if let match = installed.first(where: {
                $0.language.languageCode?.identifier == "en" && $0.region?.identifier == region
            }) { return match }
        }
        return nil
    }

    static func installAustralianEnglish() async throws -> Bool {
        guard SpeechTranscriber.isAvailable,
              let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: "en-AU")),
              locale.region?.identifier == "AU" else { return false }
        let module = SpeechTranscriber(locale: locale, preset: .transcription)
        if let request = try await AssetInventory.assetInstallationRequest(supporting: [module]) {
            try await request.downloadAndInstall()
        }
        return await installedEnglish() != nil
    }

    func cancel() {
        input?.stop()
        input = nil
        worker?.cancel()
        worker = nil
        deadline?.cancel()
        deadline = nil
        current = nil
        released = false
    }

    func update(id: UInt64?, held: Bool, done: @escaping @MainActor @Sendable (UInt64,String) -> Void) {
        guard let id else { cancel(); return }
        if current == id {
            if !held && !released {
                released = true
                input?.stop()
                limit(seconds: 5)
            }
            return
        }
        cancel()
        guard held, AVCaptureDevice.authorizationStatus(for: .audio) == .authorized else { return }
        current = id
        let source = LocalSpeechInput()
        input = source
        limit(seconds: 60)
        let locale = self.locale
        worker = Task { [weak self] in
            let text = await Self.recognize(source, locale)
            source.stop()
            guard !Task.isCancelled, let self, self.current == id else { return }
            if self.released, let text, !text.isEmpty { done(id,text) }
            self.input = nil
            self.deadline?.cancel()
        }
    }

    private func limit(seconds: Int) {
        deadline?.cancel()
        deadline = Task { [weak self] in
            do { try await Task.sleep(for:.seconds(seconds)) } catch { return }
            self?.input?.stop()
            self?.worker?.cancel()
        }
    }

    nonisolated private static func recognize(_ source: LocalSpeechInput, _ locale: Locale) async -> String? {
        let module = SpeechTranscriber(locale: locale, preset: .transcription)
        let analyzer = SpeechAnalyzer(modules: [module])
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith:[module]),
              !Task.isCancelled else { return nil }
        return await withTaskCancellationHandler {
            let reader = Task<String,Error> {
                var text = ""
                for try await result in module.results {
                    if result.isFinal { text += String(result.text.characters) }
                }
                return text
            }
            do {
                let audio = source.start(format: format)
                guard let last = try await analyzer.analyzeSequence(audio) else {
                    reader.cancel(); await analyzer.cancelAndFinishNow(); return nil
                }
                try await analyzer.finalizeAndFinish(through:last)
                let text = try await reader.value
                return source.didFail ? nil : text
            } catch {
                reader.cancel()
                await analyzer.cancelAndFinishNow()
                return nil
            }
        } onCancel: {
            source.stop()
            Task { await analyzer.cancelAndFinishNow() }
        }
    }
}
