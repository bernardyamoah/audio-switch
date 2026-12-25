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
    let report = #"{"SPBluetoothDataType":[{"device_connected":[{"A":{"device_address":"aa:bb:cc:dd:ee:ff","device_batteryLevelMain":"80%"}},{"B":{"device_address":"11:22:33:44:55:66","device_batteryLevelLeft":"70 %","device_batteryLevelRight":"65 %","device_batteryLevelCase":"10 %"}},{"C":{"device_address":"0"}}],"device_not_connected":[{"D":{"device_address":"9","device_batteryLevelMain":"5%"}}]}]}"#
    precondition(batteries(in: Data(report.utf8)) == ["AA:BB:CC:DD:EE:FF": 80, "11:22:33:44:55:66": 65] && batteries(in: Data()).isEmpty)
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
    if all.contains(where: { $0.kind == .bluetooth }) { Task { picker.batteries = await batteries() } }
    NSApp.run()
} else {
    print("usage: audio-switch output|input|list|check")
    exit(2)
}
