import CoreGraphics
import Darwin
import Foundation

// Exchange two verified bundles on the same volume in a single syscall.
let args = CommandLine.arguments
if args.count == 4 && args[1] == "swap" {
    guard renamex_np(args[2], args[3], UInt32(RENAME_SWAP)) == 0 else {
        perror("Bundle exchange")
        exit(1)
    }
    exit(0)
}

guard args.count == 3, args[1] == "tap", let pid = Int32(args[2]), pid > 0 else { exit(2) }
let required = (CGEventMask(1) << CGEventType.keyDown.rawValue)
    | (CGEventMask(1) << CGEventType.flagsChanged.rawValue)
for _ in 0..<30 {
    var count: UInt32 = 0
    if CGGetEventTapList(0, nil, &count) == .success, count > 0 {
        var taps = [CGEventTapInformation](repeating: .init(), count: Int(count))
        if CGGetEventTapList(count, &taps, &count) == .success &&
            taps.prefix(Int(count)).contains(where: {
                $0.tappingProcess == pid && $0.enabled && ($0.eventsOfInterest & required) == required
            }) {
            print("Verified keyboard and modifier events for Spritz PID \(pid)")
            exit(0)
        }
    }
    usleep(200_000)
}
exit(1)
