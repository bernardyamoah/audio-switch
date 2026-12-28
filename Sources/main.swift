import AppKit
import Carbon.HIToolbox
import ServiceManagement
import SwiftUI

// Audio Switch.app. For the build and for debugging, its program also takes: check|list|picture FOLDER

@MainActor func check() {
    func device(_ audio: UInt32, _ kind: Device.Kind = .other, current: Bool = false) -> Device {
        Device(side: .output, audio: audio, name: "\(audio)", kind: kind, isCurrent: current)
    }
    precondition(likely([device(1, current: true), device(2)])?.audio == 2)
    precondition(likely([device(1), device(2, current: true), device(3, .virtual)])?.audio == 1)
    precondition(likely([device(1), device(3, .virtual, current: true)])?.audio == 1)
    precondition(likely([device(1, current: true)])?.audio == 1 && likely([device(3, .virtual)])?.audio == 3 && likely([]) == nil)
    let report = #"{"SPBluetoothDataType":[{"device_connected":[{"A":{"device_address":"aa:bb:cc:dd:ee:ff","device_minorType":"Headset","device_batteryLevelMain":"80%"}},{"B":{"device_address":"11:22:33:44:55:66","device_batteryLevelLeft":"70 %","device_batteryLevelRight":"65 %","device_batteryLevelCase":"10 %"}},{"C":{"device_address":"0a","device_minorType":"Speaker"}},{"E":{"device_address":"1","device_minorType":"HiFiStereo"}},{"F":{"device_address":"2","device_minorType":"Car Audio"}}],"device_not_connected":[{"D":{"device_address":"9","device_minorType":"Speaker","device_batteryLevelMain":"5%"}}]}]}"#
    precondition(batteries(in: Data(report.utf8)) == ["AA:BB:CC:DD:EE:FF": 80, "11:22:33:44:55:66": 65] && batteries(in: Data()).isEmpty)
    precondition(speakers(in: Data(report.utf8)) == ["0A", "1", "2"] && speakers(in: Data()).isEmpty)
    checkIcons()

    checkBatteries()

    // opening and closing many times leaves nothing behind; the window is built but never put on the screen
    _ = NSApplication.shared
    for design in Design.allCases {
        let app = appToCheck(design)
        // the classic one has no closing to play
        app.isOnScreen = { _ in design == .classic }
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
                precondition(app.panel == nil && app.leaving == nil && volumeChanged == nil)
            }
            let limit = Date(timeIntervalSinceNow: 5)
            while panel != nil || picker != nil, limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
            precondition(panel == nil && picker == nil)
        }
    }
    checkRoute()
    checkRoutes()
    checkDesign()
    Design.allCases.forEach(checkWindow)
    checkShortcut()
    Design.allCases.forEach(checkSettings)
    checkLeaving()
    checkUpdate()
    print("ok")
}

/// Draws the window in every state, with made-up devices and apps. Nothing is put on the screen.
@MainActor func pictures(in folder: URL) {
    _ = NSApplication.shared
    func device(_ audio: UInt32, _ name: String, _ kind: Device.Kind, volume: Int? = nil, current: Bool = false, side: Side = .output) -> Device {
        Device(side: side, audio: 4_000_000_000 + audio, name: name, kind: kind, isCurrent: current, volume: volume, isHeadphones: side == .output && kind == .bluetooth, bluetooth: kind == .bluetooth ? "A" : nil, uid: "\(audio)")
    }
    let few = [device(1, "MacBook Speakers", .builtIn, volume: 45, current: true), device(2, "Studio Headphones", .bluetooth, volume: 60), device(3, "MacBook Microphone", .builtIn, current: true, side: .input)]
    let many = few + [device(4, "Kitchen Speaker", .other, volume: 30), device(5, "Living Room Television", .other, volume: 70), device(2, "Studio Headphones", .bluetooth, side: .input)]
    let apps = [("Music", "Default"), ("Game", "Studio Headphones"), ("Browser", "Default")].map { AppRow(app: SoundApp(key: "no.such.\($0.0)", name: $0.0), name: $0.0, status: $0.1) }
    func window(_ all: [Device], _ apps: [AppRow], isDark: Bool, notch: Bool) -> Panel {
        let picker = Picker(all) { _ in }, screen = NSRect(x: 0, y: 0, width: 1512, height: 982)
        let panel = Panel(picker, on: notch ? Spot(screen: screen, notch: 32, left: 663.5) : Spot(screen: screen)) {}
        if !notch { panel.appearance = NSAppearance(named: isDark ? .darkAqua : .aqua) }
        picker.batteries = ["A": 80]
        picker.show(apps)
        if let stage = panel.stage { (stage.progress, stage.shown, stage.filled) = (1, 1, 1) }
        return panel
    }
    /// Several windows side by side, on a plain desk.
    func write(_ name: String, _ size: NSSize, isDark: Bool, across: Int = 1, _ views: [NSBitmapImageRep]) {
        let whole = NSSize(width: size.width * Double(across), height: size.height * Double((views.count + across - 1) / across))
        let picture = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(whole.width * 2), pixelsHigh: Int(whole.height * 2), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        picture.size = whole
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: picture)
        for (place, view) in views.enumerated() {
            let part = NSRect(x: Double(place % across) * size.width, y: whole.height - Double(place / across + 1) * size.height, width: size.width, height: size.height)
            (isDark ? NSColor(srgbRed: 0.29, green: 0.42, blue: 0.49, alpha: 1) : NSColor(srgbRed: 0.66, green: 0.76, blue: 0.8, alpha: 1)).setFill()
            part.insetBy(dx: across > 1 ? 2 : 0, dy: across > 1 ? 2 : 0).fill()
            view.draw(in: NSRect(x: part.minX, y: part.maxY - view.size.height, width: view.size.width, height: view.size.height), from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: false, hints: nil)
        }
        NSGraphicsContext.current = nil
        try! picture.representation(using: .png, properties: [:])!.write(to: folder.appending(path: "\(name).png"))
    }
    func seen(_ panel: Panel, after seconds: Double) -> NSBitmapImageRep {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
        let view = panel.contentView!, whole = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
        view.cacheDisplay(in: view.bounds, to: whole)
        return whole
    }
    func draw(_ name: String, _ all: [Device], _ apps: [AppRow], isDark: Bool = true, notch: Bool = false, height: Double = 470, change: (Picker) -> Void = { _ in }) {
        let panel = window(all, apps, isDark: isDark, notch: notch)
        change(panel.picker)
        write(name, NSSize(width: panel.frame.width, height: height), isDark: isDark, [seen(panel, after: 0.6)])
        panel.picker.stop()
    }
    func drawClassic(_ name: String, _ all: [Device], _ apps: [AppRow], isDark: Bool = true, _ change: (Picker) -> Void = { _ in }) {
        let picker = Picker(all) { _ in }, panel = ClassicPanel(picker, on: NSRect(x: 0, y: 0, width: 1512, height: 948)) {}
        panel.appearance = NSAppearance(named: isDark ? .darkAqua : .aqua)
        (picker.batteries, picker.shortcut) = (["A": 80], .standard)
        if !apps.isEmpty { panel.show(apps) }
        change(picker)
        write("classic-\(name)", panel.frame.size, isDark: isDark, [seen(panel, after: 0.6)])
        picker.stop()
    }
    /// Moments of the opening and then of the closing, from the same springs as on the screen.
    func film() {
        let panel = window(few, apps, isDark: true, notch: true), stage = panel.stage!
        _ = seen(panel, after: 0.6)
        var views: [NSBitmapImageRep] = []
        for time in [0, 0.05, 0.1, 0.16, 0.25, 0.4] {
            let shown = UnitCurve.easeOut.value(at: min(max(time - 0.08, 0) / 0.3, 1))
            (stage.progress, stage.shown, stage.filled) = (Motion.open.value(target: 1, time: time), shown, shown * 0.7)
            views.append(seen(panel, after: 0.05))
        }
        for time in [0, 0.05, 0.1, 0.16, 0.25, 0.5] {
            (stage.progress, stage.shown, stage.filled) = (1 - Motion.close.value(target: 1, time: time), 1 - UnitCurve.easeOut.value(at: min(time / 0.12, 1)), 1)
            views.append(seen(panel, after: 0.05))
        }
        write("motion", NSSize(width: panel.frame.width, height: 490), isDark: true, across: 3, views)
        panel.picker.stop()
    }
    func open(_ app: String, _ picker: Picker) {
        picker.search = app
        picker.confirm()
    }
    try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let permission = Message(title: "Play Music on another speaker?", text: "Audio Switch has to receive its sound. macOS calls this recording audio. Nothing is saved or sent.", action: "Continue")
    let update = Message(title: "Audio Switch 1.4 is ready", text: "You have 1.3.", action: "Download", other: "Later", onlyClick: true, leave: {})
    draw("dark-notch", few, apps, notch: true)
    draw("light", few, apps, isDark: false)
    draw("many", many, apps, notch: true, height: 560)
    // the highlight is on the output in use
    func highlightInUse(_ picker: Picker) { while !picker.sections[0].rows.contains(where: { $0.id == picker.highlighted && picker.isInUse($0) }) { picker.move(1) } }
    let headphones = many.map { device($0.audio - 4_000_000_000, $0.name, $0.kind, volume: $0.volume, current: $0.side == .output ? $0.kind == .bluetooth : $0.isCurrent, side: $0.side) }
    draw("in-use", few, apps, change: highlightInUse)
    draw("in-use-many", headphones, apps, isDark: false, height: 560, change: highlightInUse)
    draw("app", few, apps, isDark: false) { open("Music", $0) }
    draw("search", few, apps) { $0.search = "head" }
    draw("no-match", few, apps, isDark: false) { $0.search = "piano" }
    draw("permission", few, apps, notch: true) {
        open("Music", $0)
        $0.message = permission
    }
    draw("problem", few, apps, isDark: false) { $0.problem = "Could not switch to Studio Headphones." }
    draw("update", [], [], notch: true) { $0.message = update }
    draw("no-devices", [], [], isDark: false)
    film()
    drawClassic("dark", few, apps)
    drawClassic("light", few, apps, isDark: false)
    drawClassic("app", few, apps, isDark: false) { open("Music", $0) }
    drawClassic("permission", few, apps) {
        open("Music", $0)
        $0.message = permission
    }
    drawClassic("update", [], []) { $0.message = update }

    typealias Choice = Settings.Choice
    let two = [Choice(id: "no.such.Film", name: "Film", speaker: "Studio Headphones"), Choice(id: "no.such.Music", name: "Music", speaker: "Desk Speaker")]
    let away = [two[0], Choice(id: two[1].id, name: two[1].name, speaker: "Kitchen Speaker, not connected")]
    let long = "An app with a name that goes on for much longer than the card is wide", worst = (1...7).map { Choice(id: "no.such.\($0)", name: "\($0) \(long)", speaker: "\(long), not connected") }
    func page(_ shortcut: Shortcut? = .standard, _ design: Design = .new, login: SMAppService.Status = .enabled, apps: [Choice]? = two, then change: @escaping (Settings) -> Void = { _ in }) -> (Picker) -> Void {
        { picker in
            let settings = Settings(shortcut, design: design, login: login, own: "1.3", apps: apps)
            settings.changeKeys = { _ in false }
            settings.findUpdate = { $0(UpdateAnswer(newest: [1, 4], own: [1, 3])) }
            picker.makeSettings = { settings }
            picker.openSettings()
            change(settings)
        }
    }
    func typed(_ code: Int, _ flags: NSEvent.ModifierFlags) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: UInt16(code))!
    }
    let ours = Shortcut(kVK_ANSI_S, [.control, .option], "S"), large = Shortcut(kVK_F12, [.control, .option, .shift, .command], "F12")
    let record: (Settings) -> Void = { $0.press(.keys) }, taken: (Settings) -> Void = { $0.press(.keys); $0.record(typed(kVK_F12, [.control, .option, .shift, .command])) }
    draw("settings-dark", few, apps, change: page())
    draw("settings-light", few, apps, isDark: false, change: page())
    draw("settings-notch", few, apps, notch: true, change: page())
    draw("settings-recording", few, apps, change: page(then: record))
    draw("settings-taken", few, apps, isDark: false, change: page(then: taken))
    draw("settings-none", few, apps, change: page(nil, apps: []))
    draw("settings-login-off", few, apps, isDark: false, change: page(ours, login: .requiresApproval))
    draw("settings-away-update", few, apps, change: page(login: .notRegistered, apps: away) { $0.press(.update) })
    draw("settings-worst", few, apps, isDark: false, height: 600, change: page(large, login: .requiresApproval, apps: worst, then: taken))
    draw("settings-no-apps", few, [], height: 560, change: page(apps: nil))
    draw("settings-tab", few, apps, isDark: false, change: page { settings in (1...4).forEach { _ in settings.move(1) } })
    drawClassic("settings-dark", few, apps, page(.standard, .classic))
    drawClassic("settings-light", few, apps, isDark: false, page(.standard, .classic))
    drawClassic("settings-recording", few, apps, page(.standard, .classic, then: record))
    drawClassic("settings-taken", few, apps, isDark: false, page(.standard, .classic, then: taken))
    drawClassic("settings-none", few, apps, page(nil, .classic, apps: []))
    drawClassic("settings-login-off", few, apps, isDark: false, page(ours, .classic, login: .requiresApproval))
    drawClassic("settings-away-update", few, apps, page(.standard, .classic, login: .notRegistered, apps: away) { $0.press(.update) })
    drawClassic("settings-worst", few, apps, isDark: false, page(large, .classic, login: .requiresApproval, apps: worst, then: taken))
    drawClassic("settings-no-apps", few, [], isDark: false, page(.standard, .classic, apps: nil))
}

let command = CommandLine.arguments.dropFirst().first ?? ""
if command == "check" {
    check()
} else if command == "list" {
    for device in Side.allCases.flatMap(devices) { print(device.side.rawValue, device.isCurrent ? "*" : " ", device.name) }
} else if command == "picture" {
    // never on to the app itself, also without a folder
    if let folder = CommandLine.arguments.dropFirst(2).first { pictures(in: URL(filePath: folder)) } else { print("picture FOLDER") }
} else {
    let delegate = AppDelegate()
    NSApplication.shared.delegate = delegate
    NSApp.setActivationPolicy(.accessory)
    withExtendedLifetime(delegate) { NSApp.run() }
}
