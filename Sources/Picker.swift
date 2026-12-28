import AppKit
import CoreAudio
import SwiftUI

/// A plain black or white shell that hangs from the top edge of the screen, with a card for each device and app.
enum Style {
    static let width = 744.0, tallest = 560.0, ear = 24.0, radius = 32.0, strip = 36.0, edge = 16.0, big = 136.0, small = 56.0
    /// Between cards, between groups, and the header of a group with the space below it.
    static let gap = 10.0, group = 22.0, header = 18.0, below = 8.0
    /// Around the shell, for its shadow and for the spring that goes past its end.
    static let margin = 56.0
    static let shell = grey(1, 0), foreground = grey(0, 1), orange = Color(red: 1, green: 0x74 / 255, blue: 0x33 / 255)
    static let soft = grey(0.35, 0.6), card = grey(0, 1, 0.06, 0.08), pill = grey(0, 1, 0.1, 0.14)

    private static func grey(_ light: Double, _ dark: Double, _ lightAlpha: Double = 1, _ darkAlpha: Double = 1) -> Color {
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? NSColor(white: dark, alpha: darkAlpha) : NSColor(white: light, alpha: lightAlpha) })
    }
}

/// How everything moves. With Reduce Motion nothing does: things only fade.
@MainActor enum Motion {
    static var isReduced: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    static let open = Spring(response: 0.47, dampingRatio: 0.76), close = Spring(response: 0.54, dampingRatio: 0.9)
    /// By then nothing can be seen to move any more.
    static let closing = 0.6
    static let enter = Animation.easeOut(duration: 0.3).delay(0.08), leave = Animation.easeOut(duration: 0.12), fade = Animation.easeOut(duration: 0.15)
    static let fill = Animation.smooth(duration: 0.6).delay(0.15)
    static let blur = 6.0, scale = 0.97
    /// Not withAnimation(nil): SwiftUI then loses the change if another came just before it in the same turn.
    static func play(_ motion: Animation?, _ change: () -> Void) { if let motion { withAnimation(motion, change) } else { change() } }
    static var slide: Animation? { isReduced ? nil : .smooth(duration: 0.2) }
    static var swap: Animation { isReduced ? fade : .smooth(duration: 0.3) }
}

/// Solar icons (Line Duotone) by 480 Design, CC BY 4.0: the main line, then the paler one after "|".
enum Solar: String {
    case headphones = "M5.56129 21.8728C6.20632 21.9793 6.52883 22.0326 6.78984 21.9788C7.30414 21.8729 7.72826 21.4938 7.90852 20.9791C8 20.7178 8 20.3763 8 19.6934V15.1871C8 14.6088 8 14.3196 7.93097 14.0899C7.77135 13.5588 7.35457 13.156 6.83579 13.0313C6.61143 12.9775 6.33578 13.0002 5.78447 13.0457C4.82772 13.1247 4.34935 13.1642 3.95934 13.3151C3.06004 13.6629 2.3739 14.4394 2.1131 15.4044C2 15.8229 2 16.3248 2 17.3285V17.514C2 18.5431 2 19.0577 2.12305 19.493C2.36454 20.3475 2.942 21.0543 3.71133 21.437C4.10333 21.632 4.58932 21.7123 5.56129 21.8728ZM18.4387 21.8728C17.7937 21.9793 17.4712 22.0326 17.2102 21.9788C16.6959 21.8729 16.2717 21.4938 16.0915 20.9791C16 20.7178 16 20.3763 16 19.6934V15.1871C16 14.6088 16 14.3196 16.069 14.0899C16.2286 13.5588 16.6454 13.156 17.1642 13.0313C17.3886 12.9775 17.6642 13.0002 18.2155 13.0457C19.1723 13.1247 19.6506 13.1642 20.0407 13.3151C20.94 13.6629 21.6261 14.4394 21.8869 15.4044C22 15.8229 22 16.3248 22 17.3285V17.514C22 18.5431 22 19.0577 21.877 19.493C21.6355 20.3475 21.058 21.0543 20.2887 21.437C19.8967 21.632 19.4107 21.7123 18.4387 21.8728Z|M22 17V12C22 6.47715 17.5228 2 12 2C6.47715 2 2 6.47715 2 12V18"
    case laptop = "M7 18H17C18.8856 18 19.8284 18 20.4142 17.4142C21 16.8284 21 15.8856 21 14V9C21 6.17157 21 4.75736 20.1213 3.87868C19.2426 3 17.8284 3 15 3H9C6.17157 3 4.75736 3 3.87868 3.87868C3 4.75736 3 6.17157 3 9V14C3 15.8856 3 16.8284 3.58579 17.4142C4.17157 18 5.11438 18 7 18Z|M22 21H2M15 15H9"
    case microphone = "M12 16C9.23858 16 7 13.7614 7 11V8C7 5.23858 9.23858 3 12 3C14.7614 3 17 5.23858 17 8V11C17 13.7614 14.7614 16 12 16Z|M13 8L17 8M13 11L17 11M20 10V11C20 15.4183 16.4183 19 12 19M4 10V11C4 15.4183 7.58172 19 12 19M12 19V22"
    case speaker = "M16 14C16 16.2091 14.2091 18 12 18C9.79086 18 8 16.2091 8 14C8 11.7909 9.79086 10 12 10C14.2091 10 16 11.7909 16 14ZM10 6H14|M12 22C8.22876 22 6.34315 22 5.17157 20.8284C4 19.6569 4 17.7712 4 14V10C4 6.22876 4 4.34315 5.17157 3.17157C6.34315 2 8.22876 2 12 2C15.7712 2 17.6569 2 18.8284 3.17157C20 4.34315 20 6.22876 20 10V14C20 17.7712 20 19.6569 18.8284 20.8284C17.6569 22 15.7712 22 12 22Z"
    case volume = "M1.5 11.9998C1.5 12.3222 1.51299 12.6706 1.53479 13.0282C1.60847 14.237 1.64531 14.8414 1.95854 15.4228C2.24473 15.9539 2.7923 16.4692 3.33988 16.7225C3.93921 16.9998 4.62617 16.9998 6.00008 16.9998C6.51215 16.9998 6.76819 16.9998 7.0162 17.0417C7.26138 17.0831 7.50046 17.1548 7.72795 17.2552C7.95806 17.3567 8.17181 17.4977 8.59932 17.7796L8.81825 17.9239C11.3612 19.6006 12.6327 20.4389 13.7001 20.0747C13.9047 20.0049 14.1028 19.9041 14.2797 19.7797C15.2024 19.1313 15.2725 17.6226 15.4127 14.6052C15.4646 13.4879 15.5 12.5317 15.5 11.9998C15.5 11.4679 15.4646 10.5117 15.4127 9.3944C15.2725 6.37699 15.2024 4.86829 14.2797 4.21984C14.1028 4.09551 13.9047 3.9947 13.7001 3.92487C12.6327 3.56063 11.3612 4.39898 8.81825 6.07566L8.59932 6.22002C8.17181 6.50189 7.95806 6.64283 7.72795 6.74438C7.50046 6.84478 7.26138 6.9165 7.0162 6.95791C6.76819 6.99979 6.51215 6.99979 6.00008 6.99979C4.62617 6.99979 3.93921 6.99979 3.33988 7.27707C2.7923 7.53042 2.24473 8.04563 1.95854 8.57679C1.64531 9.15814 1.60847 9.76255 1.53479 10.9714C1.51299 11.329 1.5 11.6774 1.5 11.9998Z|M20 6C20 6 21.5 7.8 21.5 12C21.5 16.2 20 18 20 18M18 9C18 9 18.5 9.9 18.5 12C18.5 14.1 18 15 18 15"
    case battery = "M10 20H11.5C15.2712 20 17.1569 20 18.3284 18.8284C19.5 17.6569 19.5 15.7712 19.5 12C19.5 8.22876 19.5 6.34315 18.3284 5.17157C17.1569 4 15.2712 4 11.5 4H10C6.22876 4 4.34315 4 3.17157 5.17157C2 6.34315 2 8.22876 2 12C2 15.7712 2 17.6569 3.17157 18.8284C4.34315 20 6.22876 20 10 20ZM7 9C7 9 7.5 9.9 7.5 12C7.5 14.1 7 15 7 15M14 9C14 9 14.5 9.9 14.5 12C14.5 14.1 14 15 14 15|M10.5 9C10.5 9 11 9.9 11 12C11 14.1 10.5 15 10.5 15M20 10V14C20.9428 14 21.4142 14 21.7071 13.7071C22 13.4142 22 12.9428 22 12C22 11.0572 22 10.5858 21.7071 10.2929C21.4142 10 20.9428 10 20 10Z"
    case search = "M18.5 18.5L22 22|M21 11.5A9.5 9.5 0 1 1 2 11.5A9.5 9.5 0 1 1 21 11.5Z"
    case back = "M15 5L9 12L15 19"
    case window = "M2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12ZM12 6H12.0001|M2 9.5H9M9 9.5H22M9 9.5V21.9799M9 6H9.0001M6 6H6.0001"
    case gear = "M15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12Z|M13.765 2.152C13.398 2 12.932 2 12 2s-1.398 0-1.765.152a2 2 0 0 0-1.083 1.083c-.092.223-.129.484-.143.863a1.617 1.617 0 0 1-.79 1.353 1.617 1.617 0 0 1-1.567.008c-.336-.178-.579-.276-.82-.308a2 2 0 0 0-1.478.396C4.040 5.790 3.806 6.193 3.340 7s-.7 1.210-.751 1.605a2 2 0 0 0 .396 1.479c.148.192.355.353.676.555.473.297.777.803.777 1.361s-.304 1.064-.777 1.360c-.321.203-.529.364-.676.556a2 2 0 0 0-.396 1.479c.052.394.285.798.750 1.605.467.807.700 1.210 1.015 1.453a2 2 0 0 0 1.479.396c.240-.032.483-.130.819-.308a1.617 1.617 0 0 1 1.567.008c.483.280.770.795.790 1.353.014.380.050.640.143.863a2 2 0 0 0 1.083 1.083C10.602 22 11.068 22 12 22s1.398 0 1.765-.152a2 2 0 0 0 1.083-1.083c.092-.223.129-.483.143-.863.020-.558.307-1.074.790-1.353a1.617 1.617 0 0 1 1.567-.008c.336.178.579.276.819.308a2 2 0 0 0 1.479-.396c.315-.242.548-.646 1.014-1.453s.700-1.210.751-1.605a2 2 0 0 0-.396-1.479c-.148-.192-.355-.353-.676-.555A1.617 1.617 0 0 1 19.562 12c0-.558.304-1.064.777-1.360.321-.203.529-.364.676-.556a2 2 0 0 0 .396-1.479c-.052-.394-.285-.798-.750-1.605-.467-.807-.700-1.210-1.015-1.453a2 2 0 0 0-1.479-.396c-.240.032-.483.130-.820.308a1.617 1.617 0 0 1-1.566-.008 1.617 1.617 0 0 1-.790-1.353c-.014-.380-.050-.640-.143-.863a2 2 0 0 0-1.083-1.083Z"

    func image(_ size: Double, line: Double = 1.5) -> NSImage {
        let lines = rawValue.split(separator: "|")
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24'><g fill='none' stroke='black' stroke-width='\(line)' stroke-linecap='round' stroke-linejoin='round'><path d='\(lines[0])'/><path opacity='0.5' d='\(lines.last!)'/></g></svg>"
        let image = NSImage(data: Data(svg.utf8)) ?? NSImage()
        image.isTemplate = true
        image.size = NSSize(width: size, height: size)
        return image
    }

    func view(_ size: Double, line: Double = 1.5) -> some View {
        Image(nsImage: image(size, line: line)).resizable().interpolation(.high).frame(width: size, height: size).accessibilityHidden(true)
    }
}

extension Device {
    var icon: Solar { side == .input ? .microphone : isHeadphones ? .headphones : kind == .builtIn ? .laptop : .speaker }
}

/// An app in the list, and the speaker it is set to.
struct AppRow: Equatable {
    let app: SoundApp, name: String
    /// None follows the computer.
    var speaker: String?
    /// What the row says about it: a speaker's name, "Default", or why it is not there.
    var status = "Default"
}

enum Row: Identifiable, Equatable {
    case device(Device), app(AppRow), follow
    var id: String { switch self { case .device(let device): device.id; case .app(let row): "app \(row.app.key)"; case .follow: "default" } }
    var name: String { switch self { case .device(let device): device.name; case .app(let row): row.name; case .follow: "Default" } }
    var icon: Solar { switch self { case .device(let device): device.icon; case .app: .window; case .follow: .volume } }
}

/// An app's own icon. None if it isn't there any more, or has none and would only get macOS's blank one.
@MainActor func appIcon(_ key: String) -> NSImage? {
    if let known = appIcons[key] { return known }
    guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: key), let info = Bundle(url: url)?.infoDictionary,
          ["CFBundleIconName", "CFBundleIconFile"].contains(where: { (info[$0] as? String)?.isEmpty == false }) else { return nil }
    let icon = NSWorkspace.shared.icon(forFile: url.path)
    appIcons[key] = icon
    return icon
}
// rows are drawn again on every move of the pointer
@MainActor private var appIcons: [String: NSImage] = [:]

/// Something to read in place of the cards, with one button or two.
struct Message {
    let title: String
    var text = "", action: String?, run: () -> Void = {}
    /// The button that goes back.
    var other: String? = "Not now"
    /// Return does nothing, because it may have been meant for another app.
    var onlyClick = false
    /// In place of going back to the cards.
    var leave: (() -> Void)?
}

@MainActor @Observable
final class Picker {
    var search = "" {
        // the field also sends its unchanged text, for example on Return
        didSet {
            guard search != oldValue else { return }
            problem = nil
            highlighted = rows.first?.id
            announce(or: isFinding ? "" : "No match")
        }
    }
    private(set) var highlighted: Row.ID? { didSet { (isPointed, pointer) = (false, mouse()) } }
    /// The pointer chose it, so the cards may not scroll away from under the pointer.
    @ObservationIgnored private(set) var isPointed = false
    /// By Bluetooth address; they arrive just after the window opens.
    var batteries: [String: Int] = [:]
    /// Bluetooth speakers, by address. They come with the batteries.
    var speakers: Set<String> = []
    /// What went wrong, shown in place of the cards until the next move.
    var problem: String? {
        didSet {
            if problem != oldValue, !isList { turned = .now }
            if let problem { say(problem) }
        }
    }
    /// Reads the batteries; ended with the window, so a stuck one cannot pile up.
    private(set) var reader: Process?
    private(set) var all: [Device]
    /// They come after the devices, because finding them takes longer.
    private(set) var apps: [AppRow] = []
    /// Until then, a search without a match may still get one.
    var isFinding = false
    /// The app a speaker is being chosen for, in the second view.
    private(set) var picking: AppRow?
    var message: Message? { didSet { turned = .now; if let message { say("\(message.title) \(message.text)") } } }
    /// The app whose sound is on its way to its speaker.
    var waiting: String? { didSet { turned = .now; if let waiting { say("Waiting for sound from \(waiting)") } } }
    /// The page in place of the cards. Made anew at each opening.
    private(set) var settings: Settings?
    @ObservationIgnored var makeSettings: () -> Settings? = { nil }
    /// Told when that page comes or goes, for the classic window.
    @ObservationIgnored var resize: () -> Void = {}
    /// Letters an input method is still composing would come back after that page.
    @ObservationIgnored var endComposing: () -> Void = {}
    /// The keys that open the window. None if there are none, or another app has them.
    var shortcut: Shortcut?
    let choose: (Device) -> Void
    /// Gives an app a speaker, or with none lets it follow the computer.
    @ObservationIgnored var assign: (AppRow, Device?) -> Void = { _, _ in }
    /// Ends the wait: the user went back, or the window is closing.
    @ObservationIgnored var cancel: (_ closing: Bool) -> Void = { _ in }
    /// The classic design: one row below the other, and a problem leaves them where they are.
    @ObservationIgnored var isList = false
    // the pointer may already rest where a card appears; only a moved one picks it
    @ObservationIgnored private var pointer = NSEvent.mouseLocation
    @ObservationIgnored var mouse: () -> NSPoint = { NSEvent.mouseLocation }
    /// When the view turned, and when apps made the window longer.
    @ObservationIgnored private var turned = Date.distantPast { didSet { pointer = mouse() } }
    @ObservationIgnored private var grown = Date.distantPast { didSet { pointer = mouse() } }

    var sections: [(title: String, rows: [Row])] {
        let words = search.split(separator: " ")
        func matches(_ text: String) -> Bool { words.allSatisfy { text.localizedStandardContains($0) } }
        func devices(_ side: Side) -> [Row] { all.filter { $0.side == side && matches("\($0.name) \(side.title)") }.map(Row.device) }
        let sections: [(String, [Row])] = if let picking {
            [(picking.name, (matches("Default") ? [.follow] : []) + devices(.output).filter { if case .device(let device) = $0 { !device.isCombined } else { true } })]
        } else {
            Side.allCases.map { ($0.title, devices($0)) } + [("Apps", apps.filter { matches("\($0.name) Apps") }.map(Row.app))]
        }
        return sections.filter { !$0.1.isEmpty }
    }
    var rows: [Row] { sections.flatMap(\.rows) }
    var current: Row? { rows.first { $0.id == highlighted } }
    /// As they are drawn: three in a line, and each group starts a new one.
    var lines: [[Row]] { sections.flatMap { Self.lines($0.rows) } }
    static func lines(_ rows: [Row]) -> [[Row]] { stride(from: 0, to: rows.count, by: 3).map { Array(rows[$0..<min($0 + 3, rows.count)]) } }
    /// What is shown in place of the cards.
    var note: Message? {
        message ?? waiting.map { Message(title: "Waiting for sound from \($0)", other: "Cancel") } ?? problem.map { Message(title: $0, action: "OK", other: nil) }
    }
    /// Where the user is, if there is a way back from it.
    var place: String? { settings != nil ? "Settings" : picking?.name ?? (message?.leave == nil ? nil : "Update") }
    /// What Return does.
    var action: String? {
        if waiting != nil || settings != nil { return nil }
        if let message { return message.action }
        return switch (current, picking) {
        case (nil, _): nil
        case (_, let app?): "Use for \(app.name)"
        case (.device(let device), nil): "Use for \(device.side.title)"
        default: "Choose speaker"
        }
    }

    init(_ all: [Device], choose: @escaping (Device) -> Void) {
        (self.all, self.choose) = (all, choose)
        highlighted = (likely(all.filter { $0.side == .output }) ?? all.first)?.id
        volumeChanged = { [weak self] in self?.readVolume($0) }
        all.forEach { $0.followVolume(true) }
    }

    /// Stops everything still running, once the window has closed.
    func stop() {
        reader?.terminate()
        reader = nil
        settings?.stopRecording()
        volumeChanged = nil
        all.forEach { $0.followVolume(false) }
        if waiting != nil { cancel(true) }
    }

    /// Finds the batteries and which devices are speakers. Takes about a third of a second.
    func readBluetooth(_ report: [String] = ["/usr/sbin/system_profiler", "SPBluetoothDataType", "-json", "-timeout", "5"], _ list: [String] = ["/usr/bin/pmset", "-g", "accps", "-xml"]) {
        reader = run(report, bluetooth) { [weak self] levels, speakers, unmeasured in
            // the window may have closed by now
            guard let self, reader != nil else { return }
            (batteries, self.speakers) = (levels, speakers)
            // only now, so the second tool cannot hold back the first, and does not run without need, such as for a keyboard
            let unmeasured = unmeasured.filter { one in all.contains { $0.bluetooth == one.value } }
            guard !unmeasured.isEmpty else { return }
            reader = run(list, accessories) { [weak self] levels in
                guard let self, reader != nil else { return }
                for (name, address) in unmeasured { if let level = levels[name] { batteries[address] = level } }
            }
        }
    }

    private func readVolume(_ audio: AudioDeviceID) {
        if let place = all.firstIndex(where: { $0.audio == audio && $0.side == .output }) { all[place].readVolume() }
    }

    /// Adds the apps below the devices; the highlight stays where it is.
    func show(_ apps: [AppRow]) {
        animate(Motion.swap) { self.apps = apps }
        (isFinding, grown) = (false, .now)
        if current == nil {
            highlighted = rows.first?.id
            announce(or: "No match")
        }
    }

    /// How the choices are doing may change while the window is open.
    func refresh(_ apps: [AppRow]) {
        let isResized = apps.count != self.apps.count
        if apps != self.apps { self.apps = apps }
        // one that was only there because of its choice goes with it
        if let old = picking {
            let now = apps.first { $0.app.key == old.app.key } ?? AppRow(app: old.app, name: old.name)
            if now != old { picking = now }
        }
        if current == nil, let first = rows.first {
            highlighted = first.id
            if settings == nil { announce(or: "") }
        }
        if isResized { resize() }
    }

    /// To the next card, or to the next line as far along as that one goes.
    func move(_ step: Int, byLine: Bool = false) {
        let lines = byLine && !isList ? lines : rows.map { [$0] }
        guard !lines.isEmpty, message == nil, waiting == nil else { return }
        problem = nil
        let line = lines.firstIndex { $0.contains { $0.id == highlighted } } ?? 0, column = lines[line].firstIndex { $0.id == highlighted } ?? 0
        let next = lines[(line + step + lines.count) % lines.count]
        animate(Motion.slide) { highlighted = next[min(column, next.count - 1)].id }
        announce(or: "")
    }

    func hover(_ row: Row) {
        guard mouse() != pointer, highlighted != row.id else { return }
        animate(Motion.slide) { highlighted = row.id }
        isPointed = true
    }

    func isInUse(_ row: Row) -> Bool {
        switch row {
        case .device(let device): picking.map { $0.speaker == device.uid } ?? device.isCurrent
        case .follow: picking?.speaker == nil
        case .app: false
        }
    }

    /// What VoiceOver says after the name.
    func details(_ row: Row) -> [String] {
        let inUse = isInUse(row) ? "in use" : nil
        return switch row {
        case .device(let device): [inUse, battery(device).map { "battery \($0)%" }, device.isMuted ? "muted" : device.volume.map { "volume \($0)%" }].compactMap(\.self)
        case .app(let row): ["set to \(row.status)"]
        case .follow: [inUse].compactMap(\.self)
        }
    }
    /// A Bluetooth speaker may pass for headphones until the report arrives.
    func icon(_ row: Row) -> Solar {
        if case .device(let device) = row, device.side == .output, let address = device.bluetooth, speakers.contains(address) { return .speaker }
        return row.icon
    }
    func battery(_ device: Device) -> Int? { device.bluetooth.flatMap { batteries[$0] } }

    func confirm(clicked: Bool = false) {
        guard waiting == nil else { return }
        if let message {
            if clicked || !message.onlyClick { message.run() }
        } else if problem != nil, !isList {
            problem = nil
            announce(or: "")
        } else if let current { use(current) }
    }

    /// A click soon after things have moved may be the second half of a double click on what was there before.
    func click(_ row: Row?) {
        let limit = NSEvent.doubleClickInterval, isNew = if case .app = row { true } else { row == nil }
        guard Date.now.timeIntervalSince(turned) > limit, !isNew || Date.now.timeIntervalSince(grown) > limit else { return }
        if let row { if waiting == nil { use(row) } } else { confirm(clicked: true) }
    }
    func clickBack() { if Date.now.timeIntervalSince(turned) > NSEvent.doubleClickInterval { _ = back() } }

    func clickSettings() { if Date.now.timeIntervalSince(turned) > NSEvent.doubleClickInterval { openSettings() } }

    /// Not in place of a question or its answer.
    func openSettings() {
        guard settings == nil, message == nil, waiting == nil, let new = makeSettings() else { return }
        new.leave = { [weak self] in _ = self?.back() }
        endComposing()
        search = ""
        problem = nil
        settings = new
        turned = .now
        resize()
        say("Settings")
    }

    private func use(_ row: Row) {
        switch (row, picking) {
        case (.app(let app), _): turn(to: app)
        case (.device(let device), let app?): assign(app, device)
        case (.follow, let app?): assign(app, nil)
        case (.device(let device), nil): choose(device)
        case (.follow, nil): break
        }
    }

    /// Whether there was something to go back from.
    func back() -> Bool {
        if let settings {
            settings.stopRecording()
            self.settings = nil
            turned = .now
            resize()
            announce(or: "")
        } else if waiting != nil {
            waiting = nil
            message = nil
            cancel(false)
        } else if let leave = message?.leave {
            leave()
        } else if message != nil {
            message = nil
            announce(or: "")
        } else if picking != nil {
            turn(to: nil)
        } else { return false }
        return true
    }

    /// Shows the speakers for an app, or with none goes back to the app they were for.
    private func turn(to app: AppRow?) {
        let before = picking
        picking = app
        search = ""
        problem = nil
        turned = .now
        let rows = rows
        highlighted = (rows.first { row in if let before, app == nil, case .app(let one) = row { one.app.key == before.app.key } else { false } }
            ?? rows.first { app != nil && !isInUse($0) } ?? rows.first)?.id
        announce(or: "", after: app.map { "Speaker for \($0.name). " } ?? "")
    }

    private func animate(_ motion: Animation?, _ change: () -> Void) { Motion.play(isList ? nil : motion, change) }

    // the search field keeps the focus, so VoiceOver has to be told
    private func announce(or none: String, after start: String = "") {
        let kind = switch current { case .device(let device): ", \(device.side.title)"; case .app: ", App"; default: "" }
        say(start + (current.map { row in "\(row.name)\(kind)\(details(row).map { ", \($0)" }.joined())" } ?? none))
    }
}

@MainActor func say(_ text: String) { if !text.isEmpty { AccessibilityNotification.Announcement(text).post() } }

/// Where the window hangs: the whole screen, how high its notch is, and how much of its width is free to the left of that.
struct Spot {
    var screen = NSRect(x: 0, y: 0, width: 1440, height: 900), notch = 0.0, left: Double?

    @MainActor static var underMouse: Spot {
        guard let screen = screenUnderMouse else { return Spot() }
        return Spot(screen: screen.frame, notch: screen.safeAreaInsets.top, left: screen.auxiliaryTopLeftArea.map { $0.width })
    }
    @MainActor static var screenUnderMouse: NSScreen? {
        let mouse = NSEvent.mouseLocation
        return NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main
    }
    var width: Double { min(Style.width, screen.width - 2 * Style.ear) }
    var tallest: Double { min(Style.tallest, screen.height * 0.8) }
    var strip: Double { max(Style.strip, notch) }
    /// What the shell grows out of: the notch, or a line at the top edge.
    var closed: NSSize { left.map { NSSize(width: screen.width - 2 * $0, height: notch) } ?? NSSize(width: 200, height: 0) }
    /// How much of the strip the notch leaves for the search.
    var free: Double { left.map { $0 - (screen.width - width) / 2 } ?? width }
}

/// How far the window is open. It changes at once; only what is drawn takes its time.
@MainActor @Observable
final class Stage {
    /// The shell, from the notch to its full size, and what is in it.
    var progress = 0.0
    var shown = 0.0
    /// The volume bars and battery rings.
    var filled = 0.0
    /// Of the open shell.
    private(set) var height = 0.0
    /// The last one of each view. One that comes back while it is still leaving does not report its height again.
    @ObservationIgnored private var heights: [String: Double] = [:]

    func open() {
        if Motion.isReduced {
            (progress, filled) = (1, 1)
            return withAnimation(Motion.fade) { shown = 1 }
        }
        withAnimation(.spring(Motion.open)) { progress = 1 }
        withAnimation(Motion.enter) { shown = 1 }
        withAnimation(Motion.fill) { filled = 1 }
    }
    func close() {
        if !Motion.isReduced { withAnimation(.spring(Motion.close)) { progress = 0 } }
        withAnimation(Motion.leave) { shown = 0 }
    }
    /// The one that is coming or here. One that leaves may still report its height.
    @ObservationIgnored private var view: String?
    func turn(to view: String) {
        self.view = view
        if let height = heights[view] { grow(to: height, for: view) }
    }
    func grow(to height: Double, for view: String) {
        heights[view] = height
        guard view == self.view else { return }
        Motion.play(progress == 0 || self.height == 0 || Motion.isReduced ? nil : .spring(Motion.open)) { self.height = height }
    }
}

/// Curves out into the top edge of the screen, and is round at the bottom. The spring takes it past its full size, but never away from the edge.
struct Shell: Shape {
    let spot: Spot
    var progress: Double, height: Double
    var animatableData: AnimatablePair<Double, Double> {
        get { AnimatablePair(progress, height) }
        set { (progress, height) = (newValue.first, newValue.second) }
    }

    func path(in rect: CGRect) -> Path {
        let progress = max(progress, 0), grown = min(progress, 1)
        let width = spot.closed.width + (spot.width - spot.closed.width) * progress, height = spot.closed.height + (height - spot.closed.height) * progress
        guard height > 0 else { return Path() }
        let ear = min(Style.ear * grown, height / 2), radius = min(10 + (Style.radius - 10) * grown, height - ear)
        let left = rect.midX - width / 2, right = rect.midX + width / 2, top = rect.minY, bottom = rect.minY + height
        var path = Path()
        path.move(to: CGPoint(x: left - ear, y: top))
        path.addArc(tangent1End: CGPoint(x: left, y: top), tangent2End: CGPoint(x: left, y: bottom), radius: ear)
        path.addArc(tangent1End: CGPoint(x: left, y: bottom), tangent2End: CGPoint(x: right, y: bottom), radius: radius)
        path.addArc(tangent1End: CGPoint(x: right, y: bottom), tangent2End: CGPoint(x: right, y: top), radius: radius)
        path.addArc(tangent1End: CGPoint(x: right, y: top), tangent2End: CGPoint(x: right + ear, y: top), radius: ear)
        path.addLine(to: CGPoint(x: right + ear, y: top))
        path.closeSubpath()
        return path
    }
}

/// A dot that sends out rings: this one is in use. Core Animation moves them, so the app does nothing meanwhile.
struct Ping: NSViewRepresentable {
    // as large as the ring gets, so nothing cuts it off
    static let dot = 8.0, reach = 3.0, size = CGSize(width: dot * reach, height: dot * reach)

    func makeNSView(context: Context) -> PingView { PingView() }
    func updateNSView(_ view: PingView, context: Context) {}
    func sizeThatFits(_ proposal: ProposedViewSize, nsView: PingView, context: Context) -> CGSize? { Self.size }
}

final class PingView: NSView {
    let ring = CALayer()

    init() {
        super.init(frame: NSRect(origin: .zero, size: Ping.size))
        wantsLayer = true
        for circle in [ring, CALayer()] {
            circle.frame = bounds.insetBy(dx: (bounds.width - Ping.dot) / 2, dy: (bounds.height - Ping.dot) / 2)
            (circle.cornerRadius, circle.backgroundColor) = (Ping.dot / 2, NSColor(Style.orange).cgColor)
            layer?.addSublayer(circle)
        }
        ring.opacity = 0
        setAccessibilityElement(false)
    }
    required init?(coder: NSCoder) { nil }

    // macOS drops the animation when the view changes its window, as it does to play the closing
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        ring.removeAllAnimations()
        guard window != nil, !Motion.isReduced else { return }
        let both = CAAnimationGroup()
        both.animations = [("transform.scale", [1, Ping.reach, Ping.reach]), ("opacity", [0.7, 0, 0])].map { path, values in
            let one = CAKeyframeAnimation(keyPath: path)
            // the last fifth is a rest
            (one.values, one.keyTimes) = (values, [0, 0.8, 1])
            one.timingFunctions = [CAMediaTimingFunction(controlPoints: 0.23, 1, 0.32, 1), CAMediaTimingFunction(name: .linear)]
            return one
        }
        (both.duration, both.repeatCount, both.isRemovedOnCompletion) = (1.8, .infinity, false)
        ring.add(both, forKey: "ping")
    }
    // a click is for the card
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

struct Press: ButtonStyle {
    static let animation = Animation.easeOut(duration: 0.16)
    @MainActor static func scale(_ isPressed: Bool) -> Double { isPressed && !Motion.isReduced ? 0.97 : 1 }
    var changed: (Bool) -> Void = { _ in }

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.scaleEffect(Self.scale(configuration.isPressed)).animation(Self.animation, value: configuration.isPressed)
            .onChange(of: configuration.isPressed) { changed($1) }
    }
}

/// One view comes for another. The one that leaves takes no clicks.
struct Swap: Transition {
    func body(content: Content, phase: TransitionPhase) -> some View {
        let isHere = phase.isIdentity, isStill = Motion.isReduced
        content.opacity(isHere ? 1 : 0).blur(radius: isHere || isStill ? 0 : Motion.blur).scaleEffect(isHere || isStill ? 1 : Motion.scale, anchor: .top)
            .allowsHitTesting(phase != .didDisappear)
    }
}

/// A title over the search field, which is out of use then but keeps the focus.
struct Titled: ViewModifier {
    let title: String?, font: Font
    var leading = 0.0
    func body(content: Content) -> some View {
        content.opacity(title == nil ? 1 : 0).accessibilityHidden(title != nil)
            .overlay(alignment: .leading) { if let title { Text(title).font(font).padding(.leading, leading).accessibilityAddTraits(.isHeader) } }
    }
}

/// The line above a group.
struct Heading: View {
    let title: String, icon: Solar
    var body: some View {
        HStack(spacing: 6) {
            icon.view(15)
            Text(title).font(.system(size: 13, weight: .semibold)).lineLimit(1)
        }
        .foregroundStyle(Style.soft).padding(.leading, 6).frame(height: Style.header)
        .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
    }
}

struct PickerView: View {
    @Bindable var picker: Picker
    let stage: Stage
    let spot: Spot
    @Namespace private var space
    @State private var isPressed = false

    var body: some View {
        let sections = picker.sections, note = picker.note, away = Motion.isReduced ? 0 : 1 - stage.shown
        let view = picker.settings.map { _ in "settings" } ?? note.map { "note \($0.title)" } ?? (sections.isEmpty ? "nothing" : "cards \(picker.picking?.app.key ?? "")")
        let shell = Shell(spot: spot, progress: stage.progress, height: stage.height)
        VStack(alignment: .leading, spacing: Style.gap) {
            // only fades, because the blur could disturb the field
            strip.opacity(stage.shown)
            ZStack(alignment: .top) {
                Group {
                    if let settings = picker.settings {
                        Capped(height: spot.tallest - spot.strip - Style.gap - 3) { SettingsPage(settings: settings, isList: false) }
                    } else if let note { self.note(note) } else if sections.isEmpty { nothing } else { cards(sections, view) }
                }
                .onGeometryChange(for: Double.self) { $0.size.height } action: { stage.grow(to: 3 + spot.strip + Style.gap + $0, for: view) }
                .id(view)
                .transition(Swap())
            }
            .animation(Motion.swap, value: view)
            .onChange(of: view, initial: true) {
                stage.turn(to: view)
                // the click may have taken the pressed card away
                isPressed = false
            }
            .opacity(stage.shown).blur(radius: Motion.blur * away).scaleEffect(1 - (1 - Motion.scale) * away, anchor: .top)
        }
        .padding(.top, 3).frame(width: spot.width)
        .foregroundStyle(Style.foreground)
        // the rest of the window stays clear and lets clicks through
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .clipShape(shell)
        .background { shell.fill(Style.shell).shadow(color: .black.opacity(stage.progress > 0 ? 0.3 : 0), radius: 16, y: 6) }
        .opacity(Motion.isReduced ? stage.shown : 1)
    }

    // the field is the same one in every view, because it keeps the focus
    private var strip: some View {
        HStack(spacing: 10) {
            if picker.place != nil {
                Button { picker.clickBack() } label: { Solar.back.view(16).frame(width: Style.strip, height: Style.strip).background(Style.card, in: .circle).contentShape(.circle) }
                    .buttonStyle(Press()).accessibilityLabel("Back").modifier(Focused(isOn: picker.settings?.focus == .back, radius: Style.strip / 2))
            } else {
                Solar.search.view(18).foregroundStyle(Style.soft).padding(.leading, 6)
            }
            TextField("", text: $picker.search, prompt: picker.place.map { Text($0).foregroundStyle(Style.foreground) } ?? Text("Search").foregroundStyle(Style.soft))
                .textFieldStyle(.plain).font(.system(size: 14, weight: picker.place != nil && picker.search.isEmpty ? .semibold : .regular)).tint(Style.orange)
                .accessibilityLabel(picker.picking.map { "Search speakers for \($0.name)" } ?? picker.place ?? "Search sound devices")
                .modifier(Titled(title: picker.settings == nil ? nil : "Settings", font: .system(size: 14, weight: .semibold)))
            if picker.place == nil {
                Button { picker.clickSettings() } label: { Solar.gear.view(18).frame(width: Style.strip, height: Style.strip).background(Style.card, in: .circle).contentShape(.circle) }
                    .buttonStyle(Press()).accessibilityLabel("Settings").help("Settings (⌘,)")
            }
        }
        .padding(.horizontal, Style.edge).frame(width: spot.free, height: spot.strip)
    }

    private func note(_ note: Message) -> some View {
        HStack(alignment: note.text.isEmpty ? .center : .bottom, spacing: 24) {
            VStack(alignment: .leading, spacing: 8) {
                Text(note.title).font(.system(size: 24, weight: .semibold)).lineLimit(3).truncationMode(.middle)
                if !note.text.isEmpty { Text(note.text).font(.system(size: 14)).lineSpacing(3).foregroundStyle(Style.foreground.opacity(0.82)).frame(maxWidth: 364, alignment: .leading) }
            }
            .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            HStack(spacing: 8) {
                let words = [note.other, note.action].compactMap(\.self)
                if let other = note.other { pill(other, of: words, isMain: false) { picker.clickBack() } }
                if let action = note.action { pill(action, of: words, isMain: true) { picker.click(nil) } }
            }
        }
        .padding(EdgeInsets(top: 12, leading: 22, bottom: 22, trailing: 22))
    }

    // as wide as the longest of them, so that both are the same
    private func pill(_ word: String, of words: [String], isMain: Bool, press: @escaping () -> Void) -> some View {
        Button(action: press) {
            ZStack {
                ForEach(words, id: \.self) { Text($0).hidden() }
                Text(word)
            }
            .font(.system(size: 14, weight: .semibold)).fixedSize().padding(.horizontal, 20).frame(height: 44)
            .foregroundStyle(isMain ? Style.shell : Style.foreground).background(isMain ? Style.foreground : Style.pill, in: .capsule(style: .circular)).contentShape(.capsule)
        }
        .buttonStyle(Press()).accessibilityLabel(word)
    }

    private var nothing: some View {
        VStack(spacing: 12) {
            if picker.search.isEmpty {
                Solar.speaker.view(40)
                Text("Plug in a speaker or headphones")
            } else if !picker.isFinding {
                Text("Nothing called “\(picker.search)”").lineLimit(1).truncationMode(.middle)
            }
        }
        .font(.system(size: 20, weight: .semibold)).padding(.horizontal, 22)
        .frame(maxWidth: .infinity).frame(height: picker.search.isEmpty ? 176 : Style.big).padding(.bottom, Style.edge)
    }

    // everything is read here and not in the closures below, so that a view that leaves keeps what it had
    private func cards(_ sections: [(title: String, rows: [Row])], _ view: String) -> some View {
        let hasHeaders = picker.picking == nil, chosen = picker.current?.id
        let groups = sections.map { section in
            let isBig = section.rows.count <= 3 && (!hasHeaders || section.title == Side.output.title)
            return (title: section.title, height: isBig ? Style.big : Style.small, lines: Picker.lines(section.rows).map { $0.map { (id: $0.id, card: card($0, isBig: isBig, view)) } })
        }
        let all = groups.reduce(Style.edge - Style.group) { $0 + Style.group + (hasHeaders ? Style.header + Style.below : 0) + Double($1.lines.count) * ($1.height + Style.gap) - Style.gap }
        func line(_ cards: [(id: Row.ID, card: some View)], _ height: Double) -> some View {
            HStack(spacing: Style.gap) {
                ForEach(cards, id: \.id) { $0.card }
                ForEach(cards.count..<3, id: \.self) { _ in Color.clear }
            }
            .frame(height: height)
        }
        return ScrollViewReader { scroll in
            ScrollView {
                VStack(alignment: .leading, spacing: Style.group) {
                    ForEach(groups, id: \.title) { group in
                        VStack(alignment: .leading, spacing: Style.gap) {
                            VStack(alignment: .leading, spacing: Style.below) {
                                if hasHeaders { header(group.title) }
                                line(group.lines[0], group.height)
                            }
                            .id(group.title)
                            ForEach(Array(group.lines.enumerated().dropFirst()), id: \.offset) { line($1, group.height) }
                        }
                        .transition(.opacity)
                    }
                }
                .background {
                    // one shape that slides from card to card
                    if let chosen {
                        RoundedRectangle(cornerRadius: 20, style: .circular).fill(Style.foreground).scaleEffect(Press.scale(isPressed)).animation(Press.animation, value: isPressed)
                            .matchedGeometryEffect(id: view + chosen, in: space, isSource: false)
                    }
                }
                .padding(.horizontal, Style.edge)
            }
            // kept free below the card it scrolls to, where the shell is round
            .safeAreaPadding(.bottom, Style.edge)
            .scrollBounceBehavior(.basedOnSize)
            // with its header, if it is in the first line of a group
            .onChange(of: chosen, initial: true) { old, id in
                if old != id, picker.isPointed { return }
                scroll.scrollTo(groups.first { $0.lines[0].contains { $0.id == id } }?.title ?? id)
            }
        }
        .frame(height: min(all, spot.tallest - spot.strip - Style.gap - 3))
    }

    private func header(_ title: String) -> some View {
        let icon: Solar = switch title { case Side.output.title: .speaker; case Side.input.title: .microphone; default: .window }
        return Heading(title: title, icon: icon)
    }

    private func card(_ row: Row, isBig: Bool, _ view: String) -> some View {
        let isChosen = row.id == picker.highlighted, isInUse = picker.isInUse(row), ink = isChosen ? Style.shell : Style.foreground
        let device: Device? = if case .device(let device) = row { device } else { nil }, status: String? = if case .app(let app) = row { app.status } else { nil }
        let level = device?.isMuted == true ? 0 : device?.volume, filled = stage.filled
        let battery = device.flatMap(picker.battery), hasMore = status != nil || level != nil || battery != nil || isInUse
        let bar = level.map { level in
            GeometryReader { Capsule().frame(width: $0.size.width * Double(level) / 100 * filled) }
                .background(isChosen ? ink.opacity(0.2) : Style.pill).clipShape(.capsule).frame(height: 5)
        }
        let name = Text(row.name).font(.system(size: 14, weight: .semibold)).truncationMode(.middle)
        return Button { picker.click(row) } label: {
            Group {
                if isBig {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack(alignment: .top) {
                            HStack(spacing: 8) {
                                picker.icon(row).view(24).frame(width: 44, height: 44).overlay { if let battery { ring(battery) } }
                                if let battery { Text("\(battery)%").font(.system(size: 13, weight: .semibold)).monospacedDigit() }
                            }
                            Spacer()
                            if isInUse { inUse.padding(.leading, 10).padding(.trailing, 11).frame(height: 26).background(ink.opacity(0.12), in: .capsule) } else if isChosen { Text("↩").font(.system(size: 18)) }
                        }
                        Spacer(minLength: 0)
                        name.lineLimit(1)
                        bar
                    }
                    .padding(14)
                } else {
                    HStack(spacing: 10) {
                        if case .app(let app) = row, let icon = appIcon(app.app.key) {
                            // macOS leaves a margin inside the picture, so this looks as large as the other tiles
                            Image(nsImage: icon).resizable().interpolation(.high).frame(width: 38, height: 38).frame(width: 32, height: 32)
                        } else {
                            picker.icon(row).view(22).frame(width: 32, height: 32)
                        }
                        VStack(alignment: .leading, spacing: 0) {
                            name.lineLimit(hasMore ? 1 : 2).multilineTextAlignment(.leading)
                            if let status { Text(status).font(.system(size: 12)).foregroundStyle(isChosen ? ink.opacity(0.6) : Style.soft).lineLimit(1).truncationMode(.middle) }
                            if status == nil, hasMore {
                                HStack(spacing: 8) {
                                    if isInUse { inUse.padding(.leading, 2) }
                                    bar
                                    if let battery {
                                        // with its icon, because the bar beside it is the volume
                                        HStack(spacing: 3) {
                                            Solar.battery.view(15)
                                            Text("\(battery)%").font(.system(size: 12, weight: .semibold)).monospacedDigit().fixedSize()
                                        }
                                    }
                                }
                                .frame(height: 16).padding(.top, 2)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.leading, 10).padding(.trailing, 14)
                }
            }
            .frame(minWidth: 0, maxWidth: .infinity, maxHeight: .infinity)
            .foregroundStyle(ink).background(Style.card, in: .rect(cornerRadius: 20, style: .circular))
            .contentShape(.rect)
        }
        .buttonStyle(Press { if isChosen || !$0 { isPressed = $0 } })
        .matchedGeometryEffect(id: view + row.id, in: space)
        .id(row.id)
        .onContinuousHover { if case .active = $0 { picker.hover(row) } }
        .accessibilityLabel(row.name)
        .accessibilityValue(picker.details(row).joined(separator: ", "))
        .accessibilityHint(isChosen ? picker.action ?? "" : "")
    }

    private var inUse: some View {
        HStack(spacing: 8) {
            // the ring takes no room
            Ping().padding((1 - Ping.reach) / 2 * Ping.dot)
            Text("In use").font(.system(size: 12, weight: .semibold)).fixedSize()
        }
    }

    private func ring(_ battery: Int) -> some View {
        ZStack {
            Circle().inset(by: 1.5).stroke(lineWidth: 3).opacity(0.2)
            Circle().inset(by: 1.5).trim(from: 0, to: Double(battery) / 100 * stage.filled).stroke(style: StrokeStyle(lineWidth: 3, lineCap: .round)).rotationEffect(.degrees(-90))
        }
    }
}

/// A clear window at the top edge of the screen, over the menu bar and its icons.
class Hanging: NSPanel {
    static let above = NSWindow.Level(NSWindow.Level.mainMenu.rawValue + 3)

    init(_ frame: NSRect) {
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        isOpaque = false
        backgroundColor = .clear
        // the shell draws its own, because macOS's would not keep up with it
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        level = Self.above
        animationBehavior = .none
        collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    }

    // otherwise macOS moves it below the menu bar
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }
}

/// Plays the closing of a window that is already gone, so that the focus need not wait for it.
final class Leaving: Hanging {
    init(_ panel: Panel) {
        super.init(panel.frame)
        (appearance, level) = (panel.appearance, panel.level)
        ignoresMouseEvents = true
        // it stays while the app is hidden, which gives the focus back
        canHide = false
        let view = panel.contentView
        panel.contentView = nil
        view?.setAccessibilityHidden(true)
        contentView = view
    }
    override var canBecomeKey: Bool { false }
}

class Panel: Hanging, NSWindowDelegate {
    let picker: Picker
    /// None in the classic design, which does not move.
    let stage: Stage?
    private let spot: Spot?, resting: NSWindow.Level, done: () -> Void
    /// While the app is still being brought to the front, losing the focus does not mean a click elsewhere.
    /// While it waits for an app's sound the window is lower then, so that it does not cover macOS's question.
    var settling = false { didSet { level = settling && picker.waiting != nil ? .floating : resting } }

    /// When a key last left Settings. A quick second Return must not choose what is highlighted.
    private var left = Date.distantPast

    init(_ picker: Picker, _ frame: NSRect, _ view: some View, at resting: NSWindow.Level = Hanging.above, stage: Stage? = nil, spot: Spot? = nil, done: @escaping () -> Void) {
        (self.picker, self.stage, self.spot, self.resting, self.done) = (picker, stage, spot, resting, done)
        super.init(frame)
        title = "Sound"
        level = resting
        let view = NSHostingView(rootView: view)
        (view.sizingOptions, view.safeAreaRegions) = ([], [])
        contentView = view
        delegate = self
        picker.endComposing = { [weak self] in
            guard let text = self?.firstResponder as? NSTextView, text.hasMarkedText() else { return }
            text.inputContext?.discardMarkedText()
            text.unmarkText()
            text.string = ""
        }
    }

    convenience init(_ picker: Picker, on spot: Spot = .underMouse, done: @escaping () -> Void) {
        // as large as it can get; the shell grows downwards inside, so the cards stay where they are
        let width = spot.width + 2 * Style.margin, height = spot.tallest + Style.margin
        let stage = Stage()
        self.init(picker, NSRect(x: spot.screen.midX - width / 2, y: spot.screen.maxY - height, width: width, height: height),
                  PickerView(picker: picker, stage: stage, spot: spot), stage: stage, spot: spot, done: done)
        // black like the notch it hangs from
        if spot.notch > 0 { appearance = NSAppearance(named: .darkAqua) }
    }

    func show(_ apps: [AppRow]) { picker.show(apps) }

    override var canBecomeKey: Bool { true }
    func windowDidResignKey(_ notification: Notification) { leave() }
    private func leave() { if !settling { done() } }

    /// On the shell, whose ears are only at the top.
    func isInside(_ place: NSPoint) -> Bool {
        guard let stage, let spot else { return true }
        let down = frame.height - place.y
        return down <= stage.height && abs(place.x - frame.width / 2) <= spot.width / 2 + (down <= Style.ear ? Style.ear : 0)
    }

    /// Where the keys go.
    var field: NSView? {
        func field(in view: NSView) -> NSView? { view is NSTextField ? view : view.subviews.lazy.compactMap(field).first }
        contentView?.layoutSubtreeIfNeeded()
        return contentView.flatMap(field)
    }

    // SwiftUI's own focus is lost when it is set before the window is key
    func windowDidBecomeKey(_ notification: Notification) { if let field { makeFirstResponder(field) } }

    // ⌘ keys come here first, and then to the Edit menu. While Settings is open none of them is for the search field
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, let settings = picker.settings else { return super.performKeyEquivalent(with: event) }
        press(event, in: settings)
        return true
    }

    private func press(_ event: NSEvent, in settings: Settings) {
        // a key still held down was for what it has just changed
        if settings.isRecording { if !event.isARepeat { settings.record(event) }; return }
        switch event.keyCode {
        case 48: settings.move(event.modifierFlags.contains(.shift) ? -1 : 1)
        case 125: settings.move(1)
        case 126: settings.move(-1)
        case 36, 49, 76:
            if !event.isARepeat { settings.press() }
            if picker.settings == nil { left = .now }
        case 53: if !event.isARepeat { _ = picker.back() }
        default: break
        }
    }

    // before the search field, which would move its cursor
    override func sendEvent(_ event: NSEvent) {
        if event.type == .leftMouseDown || event.type == .rightMouseDown {
            // on the shadow, which is not clear enough to let it through, it is a click elsewhere
            return isInside(event.locationInWindow) ? super.sendEvent(event) : leave()
        }
        if event.type == .keyDown, let settings = picker.settings { return press(event, in: settings) }
        // a click on a page may have taken the focus from the field
        if event.type == .keyDown, !(firstResponder is NSTextView), let field { makeFirstResponder(field) }
        // while an input method is composing, these keys belong to it
        let composing = (firstResponder as? NSTextView)?.hasMarkedText() == true
        guard event.type == .keyDown, !composing else { return super.sendEvent(event) }
        if event.modifierFlags.contains(.command), event.charactersIgnoringModifiers == "," { return picker.openSettings() }
        switch event.keyCode {
        case 125: picker.move(1, byLine: true)
        case 126: picker.move(-1, byLine: true)
        // with one of these it is for the text or for VoiceOver
        case 123...124 where !picker.isList && event.modifierFlags.isDisjoint(with: [.shift, .option, .command, .control]): picker.move(event.keyCode == 124 ? 1 : -1)
        case 48: picker.move(event.modifierFlags.contains(.shift) ? -1 : 1)
        case 36, 76: if !event.isARepeat, Date.now.timeIntervalSince(left) > NSEvent.doubleClickInterval { picker.confirm() }
        // a key still held down was for the search it has just emptied
        case 51 where picker.message != nil || picker.search.isEmpty: if !event.isARepeat { _ = picker.back() }
        case 53 where picker.message == nil && !picker.search.isEmpty: picker.search = ""
        case 53: if !event.isARepeat, !picker.back() { done() }
        // the search is out of use behind a message, but keeps the focus
        default: if picker.message == nil || event.modifierFlags.contains(.command) { super.sendEvent(event) }
        }
    }
}
