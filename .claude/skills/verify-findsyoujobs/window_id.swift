import CoreGraphics
import Foundation

/// Prints the window id that `screencapture -l` needs: the largest window on screen of the process whose id is the 1 argument.

func fail(_ why: String) -> Never {
    FileHandle.standardError.write(Data("\(why)\n".utf8))
    exit(1)
}

func area(_ window: [String: Any]) -> Double {
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return (bounds["Width"] ?? 0) * (bounds["Height"] ?? 0)
}

guard CommandLine.arguments.count == 2, let pid = Int(CommandLine.arguments[1]) else {
    fail("usage: swift window_id.swift <process id>")
}
let onScreen = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let ofTheProcess = onScreen.filter { ($0[kCGWindowOwnerPID as String] as? Int) == pid }
guard let largest = ofTheProcess.max(by: { area($0) < area($1) }), let id = largest[kCGWindowNumber as String] as? Int else {
    fail("process \(pid) has no window on screen")
}
guard CGPreflightScreenCaptureAccess() else {
    fail("this session has no Screen Recording permission, so it can take no picture of a window. Grant it to the app that runs this agent, in System Settings, Privacy & Security")
}
print(id)
