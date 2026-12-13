@preconcurrency import AVFoundation
import Foundation

// Owned by the audio queue. Reuse the one converter for all microphone
// buffers. A discontinuity invalidates the sample instead of clipping it.
final class ComparisonPCM {
    private let format: AVAudioFormat
    private let converter: AVAudioConverter
    private var samples = [Int16]()
    private var invalid = false

    init?(source: AVAudioFormat) {
        guard let format = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000,
                                         channels: 1, interleaved: false),
              let converter = AVAudioConverter(from: source, to: format) else { return nil }
        self.format = format
        self.converter = converter
    }

    func feed(_ buffer: AVAudioPCMBuffer) {
        guard !invalid, buffer.format == converter.inputFormat else { invalid = true; return }
        convert(buffer)
    }

    func finish() -> [Int16]? {
        guard !invalid else { return nil }
        convert(nil)
        defer { invalid = true; samples = [] }
        return invalid || samples.count < 4000 ? nil : samples
    }

    private func convert(_ next: AVAudioPCMBuffer?) {
        final class Input: @unchecked Sendable { var read = false }
        let input = Input()
        for _ in 0..<32 {
            guard let out = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 4096) else {
                invalid = true
                return
            }
            var error: NSError?
            let status = converter.convert(to: out, error: &error) { _, state in
                guard let next else { state.pointee = .endOfStream; return nil }
                guard !input.read else { state.pointee = .noDataNow; return nil }
                input.read = true
                state.pointee = .haveData
                return next
            }
            let count = Int(out.frameLength)
            guard status != .error, error == nil, let channel = out.int16ChannelData?[0],
                  samples.count + count <= 960000 else { invalid = true; return }
            samples.append(contentsOf: UnsafeBufferPointer(start: channel, count: count))
            if status == .endOfStream || status == .inputRanDry { return }
            if count == 0 { invalid = true; return }
        }
        invalid = true
    }
}
