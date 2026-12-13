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
    private var pcm: ComparisonPCM?
    private let buffers = DispatchSemaphore(value: 32)
    private var failed = false
    var didFail: Bool { queue.sync { failed } }

    // All engine, format conversion and state changes run on this serial queue.
    func start(format: AVAudioFormat?, whisper: Bool) -> AsyncStream<AnalyzerInput> {
        queue.async { [self] in
            guard !ended else { return }
            let mic = engine.inputNode
            let source = mic.outputFormat(forBus: 0)
            guard source.sampleRate > 0, source.channelCount > 0 else { fail(); return }
            if let format { converter = AnalyzerInputConverter(analyzerFormat: format) }
            if whisper { pcm = ComparisonPCM(source: source) }
            guard converter != nil || pcm != nil else { fail(); return }
            mic.installTap(onBus: 0, bufferSize: 1024, format: source) { [weak self] buffer, time in
                guard let self else { return }
                guard self.buffers.wait(timeout: .now()) == .success else {
                    self.queue.async { self.fail() }
                    return
                }
                self.queue.async {
                    defer { self.buffers.signal() }
                    self.feed(buffer, time)
                }
            }
            tapped = true
            do { try engine.start() } catch { fail(); return }
            // Bound recording even if the main thread is delayed.
            queue.asyncAfter(deadline: .now() + 60) { [weak self] in
                guard let self, !self.ended else { return }
                self.fail()
            }
        }
        return stream.stream
    }

    private func feed(_ buffer: AVAudioPCMBuffer, _ time: AVAudioTime) {
        guard !ended else { return }
        pcm?.feed(buffer)
        guard let converter else { return }
        do {
            for input in try converter.convert(buffer, at: time) {
                guard case .enqueued = stream.continuation.yield(input) else { dropApple(); return }
            }
        } catch { dropApple() }
    }

    private func dropApple() {
        converter = nil
        failed = true
        stream.continuation.finish()
        if pcm == nil { finish() }
    }

    private func fail() { failed = true; pcm = nil; finish() }
    func release(_ completion: @escaping @Sendable ([Int16]) -> Void) {
        queue.async {
            guard !self.ended else { return }
            let data = self.pcm?.finish()
            self.finish()
            if let data { completion(data) }
        }
    }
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
        pcm = nil
        stream.continuation.finish()
    }
}

@available(macOS 27, *)
@MainActor
final class AppleComparison {
    enum Result: Sendable { case apple(String), whisper([Int16]) }
    private var current: UInt64?
    private var input: LocalSpeechInput?
    private var worker: Task<Void,Never>?
    private var deadline: Task<Void,Never>?
    private var released = false
    let locale: Locale?
    let format: AVAudioFormat?
    let whisper: Bool

    init(locale: Locale?, whisper: Bool) async {
        self.locale = locale
        self.whisper = whisper
        if let locale {
            let module = SpeechTranscriber(locale: locale, preset: .transcription)
            format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [module])
        } else {
            format = nil
        }
    }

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

    func update(id: UInt64?, held: Bool, done: @escaping @MainActor @Sendable (UInt64,Result) -> Void) {
        guard let id else { cancel(); return }
        if current == id {
            if !held && !released {
                released = true
                input?.release { [weak self] pcm in
                    Task { @MainActor in
                        guard self?.current == id, self?.released == true else { return }
                        done(id, .whisper(pcm))
                    }
                }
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
        let audio = source.start(format: format, whisper: whisper)
        guard let locale, format != nil else { return }
        worker = Task { [weak self] in
            let text = await Self.recognize(source, locale, audio)
            guard !Task.isCancelled, let self, self.current == id else { return }
            if self.released, let text, !text.isEmpty { done(id, .apple(text)) }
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

    nonisolated private static func recognize(_ source: LocalSpeechInput, _ locale: Locale,
                                               _ audio: AsyncStream<AnalyzerInput>) async -> String? {
        let module = SpeechTranscriber(locale: locale, preset: .transcription)
        let analyzer = SpeechAnalyzer(modules: [module])
        guard !Task.isCancelled else { return nil }
        return await withTaskCancellationHandler {
            let reader = Task<String,Error> {
                var text = ""
                for try await result in module.results {
                    if result.isFinal { text += String(result.text.characters) }
                }
                return text
            }
            do {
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
