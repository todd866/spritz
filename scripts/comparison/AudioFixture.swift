import AVFoundation
import Foundation

@main
struct AudioFixture {
    static func main() throws {
        for rate in [16000, 44100, 48000] {
            for channels: AVAudioChannelCount in [1, 2] {
                let format = AVAudioFormat(standardFormatWithSampleRate: Double(rate), channels: channels)!
                let capture = ComparisonPCM(source: format)!
                var offset = 0
                while offset < rate {
                    let n = min(1024, rate - offset)
                    let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(n))!
                    buf.frameLength = AVAudioFrameCount(n)
                    for i in 0..<n {
                        let x = Float(sin(Double(i + offset) * 2 * Double.pi * 440 / Double(rate)) * 0.5)
                        for c in 0..<Int(channels) { buf.floatChannelData![c][i] = x }
                    }
                    capture.feed(buf)
                    offset += n
                }
                guard let samples = capture.finish(), abs(samples.count - 16000) < 3,
                      samples.contains(where: { $0 > 10000 }), capture.finish() == nil else {
                    fatalError("conversion failed for \(rate) Hz, \(channels) channels")
                }
            }
        }
        if CommandLine.arguments.count == 2 {
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: CommandLine.arguments[1]))
            let format = file.processingFormat
            let capture = ComparisonPCM(source: format)!
            while file.framePosition < file.length {
                let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 1024)!
                try file.read(into: buf)
                guard buf.frameLength > 0 else { break }
                capture.feed(buf)
            }
            guard let samples = capture.finish() else { fatalError("sample conversion failed") }
            samples.withUnsafeBytes { FileHandle.standardOutput.write(Data($0)) }
        }
    }
}
