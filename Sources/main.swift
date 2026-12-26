import AppKit

// Audio Switch.app. For the build and for debugging, its program also takes: check|list

@MainActor func check() {
    func device(_ audio: UInt32, _ kind: Device.Kind = .other, current: Bool = false) -> Device {
        Device(side: .output, audio: audio, name: "\(audio)", kind: kind, isCurrent: current)
    }
    precondition(likely([device(1, current: true), device(2)])?.audio == 2)
    precondition(likely([device(1), device(2, current: true), device(3, .virtual)])?.audio == 1)
    precondition(likely([device(1), device(3, .virtual, current: true)])?.audio == 1)
    precondition(likely([device(1, current: true)])?.audio == 1 && likely([device(3, .virtual)])?.audio == 3 && likely([]) == nil)
    let report = #"{"SPBluetoothDataType":[{"device_connected":[{"A":{"device_address":"aa:bb:cc:dd:ee:ff","device_batteryLevelMain":"80%"}},{"B":{"device_address":"11:22:33:44:55:66","device_batteryLevelLeft":"70 %","device_batteryLevelRight":"65 %","device_batteryLevelCase":"10 %"}},{"C":{"device_address":"0"}}],"device_not_connected":[{"D":{"device_address":"9","device_batteryLevelMain":"5%"}}]}]}"#
    precondition(batteries(in: Data(report.utf8)) == ["AA:BB:CC:DD:EE:FF": 80, "11:22:33:44:55:66": 65] && batteries(in: Data()).isEmpty)

    // a stuck battery reader ends when told to
    var found: [String: Int]?
    let stuck = batteries(from: "/bin/sleep", ["60"]) { found = $0 }
    stuck?.terminate()
    let soon = Date(timeIntervalSinceNow: 5)
    while found == nil, soon > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
    precondition(stuck != nil && found == [:])

    // opening and closing many times leaves nothing behind; the window is built but never put on the screen
    _ = NSApplication.shared
    let app = AppDelegate()
    for all in Array(repeating: Side.allCases.flatMap(devices), count: 5) + [[]] {
        weak var panel: Panel?
        weak var picker: Picker?
        autoreleasepool {
            app.build(all)
            (panel, picker) = (app.panel, app.panel?.picker)
            precondition(panel != nil && picker?.rows == all.map(Row.device) && volumeChanged != nil)
            panel?.contentView?.layoutSubtreeIfNeeded()
            // a device that is gone: the window stays open and says so
            picker?.choose(device(.max))
            precondition(app.panel === panel && picker?.problem != nil)
            app.hide()
            precondition(app.panel == nil && volumeChanged == nil)
        }
        let limit = Date(timeIntervalSinceNow: 5)
        while panel != nil || picker != nil, limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        precondition(panel == nil && picker == nil)
    }
    checkRoute()
    checkRoutes()
    checkWindow()
    checkUpdate()
    print("ok")
}

let command = CommandLine.arguments.dropFirst().first ?? ""
if command == "check" {
    check()
} else if command == "list" {
    for device in Side.allCases.flatMap(devices) { print(device.side.rawValue, device.isCurrent ? "*" : " ", device.name) }
} else {
    let delegate = AppDelegate()
    NSApplication.shared.delegate = delegate
    NSApp.setActivationPolicy(.accessory)
    withExtendedLifetime(delegate) { NSApp.run() }
}
