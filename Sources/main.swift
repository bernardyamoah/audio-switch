import AppKit

// Opens a window to pick the Mac's sound output or input: audio-switch output|input|list|check

func notify(_ title: String, _ text: String) {
    let script = Process()
    script.executableURL = URL(filePath: "/usr/bin/osascript")
    script.arguments = ["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", "--", title, text]
    guard (try? script.run()) != nil else { return }
    script.waitUntilExit()
}

func check() {
    func device(_ audio: UInt32, _ kind: Device.Kind = .other, current: Bool = false) -> Device {
        Device(side: .output, audio: audio, name: "\(audio)", kind: kind, isCurrent: current)
    }
    precondition(likely([device(1, current: true), device(2)])?.audio == 2)
    precondition(likely([device(1), device(2, current: true), device(3, .virtual)])?.audio == 1)
    precondition(likely([device(1), device(3, .virtual, current: true)])?.audio == 1)
    precondition(likely([device(1, current: true)])?.audio == 1 && likely([device(3, .virtual)])?.audio == 3 && likely([]) == nil)
    print("ok")
}

let command = CommandLine.arguments.dropFirst().first ?? ""
if command == "check" {
    check()
} else if command == "list" {
    for device in Side.allCases.flatMap(devices) { print(device.side.rawValue, device.isCurrent ? "*" : " ", device.name) }
} else if let start = Side(rawValue: command) {
    let all = Side.allCases.flatMap(devices)
    guard !all.isEmpty else {
        notify("Sound", "No sound device was found.")
        exit(1)
    }
    NSApplication.shared.setActivationPolicy(.accessory)
    var panel: Panel?
    let picker = Picker(all, start: start) { device in
        // closing first would end the program before the switch
        let worked = use(device)
        panel?.delegate = nil
        panel?.orderOut(nil)
        if !worked { notify("Sound \(device.side.rawValue)", "Could not switch to \(device.name).") }
        exit(worked ? 0 : 1)
    }
    panel = Panel(picker) { exit(0) }
    panel?.makeKeyAndOrderFront(nil)
    NSApp.run()
} else {
    print("usage: audio-switch output|input|list|check")
    exit(2)
}
