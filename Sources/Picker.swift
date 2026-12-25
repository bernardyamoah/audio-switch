import AppKit
import CoreAudio
import SwiftUI

/// Raycast's layout: search on top, grouped rows, one action in a bar below, over a blurred backdrop.
enum Style {
    static let width = 640.0, search = 56.0, row = 40.0, header = 30.0, edge = 8.0, bar = 40.0, radius = 14.0
    // see-through enough for the blur, solid enough to read on any wallpaper
    static let background = color(0xf6f6f6, 0x171717).opacity(0.86), foreground = color(0x121212, 0xf2f2f2), soft = color(0x5a5a5a, 0xa6a6a6)
    static let chosen = veil(0.07, 0.1), pill = veil(0.06, 0.08), line = veil(0.1, 0.1)

    private static func color(_ light: Int, _ dark: Int) -> Color {
        dynamic { isDark in
            let hex = isDark ? dark : light
            return NSColor(srgbRed: Double(hex >> 16) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255, alpha: 1)
        }
    }
    private static func veil(_ light: Double, _ dark: Double) -> Color { dynamic { NSColor(white: $0 ? 1 : 0, alpha: $0 ? dark : light) } }
    private static func dynamic(_ pick: @escaping @Sendable (Bool) -> NSColor) -> Color {
        Color(nsColor: NSColor(name: nil) { pick($0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua) })
    }
}

/// Solar icons (Line Duotone) by 480 Design, CC BY 4.0: the main line, then the paler one after "|".
enum Solar: String {
    case headphones = "M5.56129 21.8728C6.20632 21.9793 6.52883 22.0326 6.78984 21.9788C7.30414 21.8729 7.72826 21.4938 7.90852 20.9791C8 20.7178 8 20.3763 8 19.6934V15.1871C8 14.6088 8 14.3196 7.93097 14.0899C7.77135 13.5588 7.35457 13.156 6.83579 13.0313C6.61143 12.9775 6.33578 13.0002 5.78447 13.0457C4.82772 13.1247 4.34935 13.1642 3.95934 13.3151C3.06004 13.6629 2.3739 14.4394 2.1131 15.4044C2 15.8229 2 16.3248 2 17.3285V17.514C2 18.5431 2 19.0577 2.12305 19.493C2.36454 20.3475 2.942 21.0543 3.71133 21.437C4.10333 21.632 4.58932 21.7123 5.56129 21.8728ZM18.4387 21.8728C17.7937 21.9793 17.4712 22.0326 17.2102 21.9788C16.6959 21.8729 16.2717 21.4938 16.0915 20.9791C16 20.7178 16 20.3763 16 19.6934V15.1871C16 14.6088 16 14.3196 16.069 14.0899C16.2286 13.5588 16.6454 13.156 17.1642 13.0313C17.3886 12.9775 17.6642 13.0002 18.2155 13.0457C19.1723 13.1247 19.6506 13.1642 20.0407 13.3151C20.94 13.6629 21.6261 14.4394 21.8869 15.4044C22 15.8229 22 16.3248 22 17.3285V17.514C22 18.5431 22 19.0577 21.877 19.493C21.6355 20.3475 21.058 21.0543 20.2887 21.437C19.8967 21.632 19.4107 21.7123 18.4387 21.8728Z|M22 17V12C22 6.47715 17.5228 2 12 2C6.47715 2 2 6.47715 2 12V18"
    case laptop = "M7 18H17C18.8856 18 19.8284 18 20.4142 17.4142C21 16.8284 21 15.8856 21 14V9C21 6.17157 21 4.75736 20.1213 3.87868C19.2426 3 17.8284 3 15 3H9C6.17157 3 4.75736 3 3.87868 3.87868C3 4.75736 3 6.17157 3 9V14C3 15.8856 3 16.8284 3.58579 17.4142C4.17157 18 5.11438 18 7 18Z|M22 21H2M15 15H9"
    case microphone = "M12 16C9.23858 16 7 13.7614 7 11V8C7 5.23858 9.23858 3 12 3C14.7614 3 17 5.23858 17 8V11C17 13.7614 14.7614 16 12 16Z|M13 8L17 8M13 11L17 11M20 10V11C20 15.4183 16.4183 19 12 19M4 10V11C4 15.4183 7.58172 19 12 19M12 19V22"
    case speaker = "M16 14C16 16.2091 14.2091 18 12 18C9.79086 18 8 16.2091 8 14C8 11.7909 9.79086 10 12 10C14.2091 10 16 11.7909 16 14ZM10 6H14|M12 22C8.22876 22 6.34315 22 5.17157 20.8284C4 19.6569 4 17.7712 4 14V10C4 6.22876 4 4.34315 5.17157 3.17157C6.34315 2 8.22876 2 12 2C15.7712 2 17.6569 2 18.8284 3.17157C20 4.34315 20 6.22876 20 10V14C20 17.7712 20 19.6569 18.8284 20.8284C17.6569 22 15.7712 22 12 22Z"
    case volume = "M1.5 11.9998C1.5 12.3222 1.51299 12.6706 1.53479 13.0282C1.60847 14.237 1.64531 14.8414 1.95854 15.4228C2.24473 15.9539 2.7923 16.4692 3.33988 16.7225C3.93921 16.9998 4.62617 16.9998 6.00008 16.9998C6.51215 16.9998 6.76819 16.9998 7.0162 17.0417C7.26138 17.0831 7.50046 17.1548 7.72795 17.2552C7.95806 17.3567 8.17181 17.4977 8.59932 17.7796L8.81825 17.9239C11.3612 19.6006 12.6327 20.4389 13.7001 20.0747C13.9047 20.0049 14.1028 19.9041 14.2797 19.7797C15.2024 19.1313 15.2725 17.6226 15.4127 14.6052C15.4646 13.4879 15.5 12.5317 15.5 11.9998C15.5 11.4679 15.4646 10.5117 15.4127 9.3944C15.2725 6.37699 15.2024 4.86829 14.2797 4.21984C14.1028 4.09551 13.9047 3.9947 13.7001 3.92487C12.6327 3.56063 11.3612 4.39898 8.81825 6.07566L8.59932 6.22002C8.17181 6.50189 7.95806 6.64283 7.72795 6.74438C7.50046 6.84478 7.26138 6.9165 7.0162 6.95791C6.76819 6.99979 6.51215 6.99979 6.00008 6.99979C4.62617 6.99979 3.93921 6.99979 3.33988 7.27707C2.7923 7.53042 2.24473 8.04563 1.95854 8.57679C1.64531 9.15814 1.60847 9.76255 1.53479 10.9714C1.51299 11.329 1.5 11.6774 1.5 11.9998Z|M20 6C20 6 21.5 7.8 21.5 12C21.5 16.2 20 18 20 18M18 9C18 9 18.5 9.9 18.5 12C18.5 14.1 18 15 18 15"
    case battery = "M10 20H11.5C15.2712 20 17.1569 20 18.3284 18.8284C19.5 17.6569 19.5 15.7712 19.5 12C19.5 8.22876 19.5 6.34315 18.3284 5.17157C17.1569 4 15.2712 4 11.5 4H10C6.22876 4 4.34315 4 3.17157 5.17157C2 6.34315 2 8.22876 2 12C2 15.7712 2 17.6569 3.17157 18.8284C4.34315 20 6.22876 20 10 20ZM7 9C7 9 7.5 9.9 7.5 12C7.5 14.1 7 15 7 15M14 9C14 9 14.5 9.9 14.5 12C14.5 14.1 14 15 14 15|M10.5 9C10.5 9 11 9.9 11 12C11 14.1 10.5 15 10.5 15M20 10V14C20.9428 14 21.4142 14 21.7071 13.7071C22 13.4142 22 12.9428 22 12C22 11.0572 22 10.5858 21.7071 10.2929C21.4142 10 20.9428 10 20 10Z"

    case window = "M2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12ZM12 6H12.0001|M2 9.5H9M9 9.5H22M9 9.5V21.9799M9 6H9.0001M6 6H6.0001"

    func image(_ size: Double) -> NSImage {
        let lines = rawValue.split(separator: "|")
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24'><g fill='none' stroke='black' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'><path d='\(lines[0])'/><path opacity='0.5' d='\(lines[1])'/></g></svg>"
        let image = NSImage(data: Data(svg.utf8)) ?? NSImage()
        image.isTemplate = true
        image.size = NSSize(width: size, height: size)
        return image
    }

    func view(_ size: Double) -> some View {
        Image(nsImage: image(size)).resizable().interpolation(.high).frame(width: size, height: size).accessibilityHidden(true)
    }
}

extension Device {
    var icon: Solar {
        if side == .input { return .microphone }
        return switch kind { case .builtIn: .laptop; case .bluetooth: .headphones; case .virtual, .other: .speaker }
    }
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
    var icon: Solar { switch self { case .device(let device): device.icon; case .app: .window; case .follow: .speaker } }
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

/// Something to read in place of the list.
struct Message {
    let title: String, text: String
    var action: String?, run: () -> Void = {}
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
    private(set) var highlighted: Row.ID?
    /// By Bluetooth address; they arrive just after the window opens.
    var batteries: [String: Int] = [:]
    /// What went wrong, shown in the bar until the next move.
    var problem: String? { didSet { if let problem { say(problem) } } }
    /// Reads the batteries; ended with the window, so a stuck one cannot pile up.
    var reader: Process?
    private var all: [Device]
    /// They come after the devices, because finding them takes longer.
    private(set) var apps: [AppRow] = []
    /// Until then, a search without a match may still get one.
    @ObservationIgnored var isFinding = false
    /// The app a speaker is being chosen for, in the second view.
    private(set) var picking: AppRow?
    var message: Message? { didSet { turned = .now; if let message { say("\(message.title) \(message.text)") } } }
    /// The app whose sound is on its way to its speaker.
    var waiting: String? { didSet { if let waiting { say("Waiting for sound from \(waiting)") } } }
    /// Whether ⌃⌥O opens the window; another app may hold it.
    let hotkey: Bool
    let choose: (Device) -> Void
    /// Gives an app a speaker, or with none lets it follow the computer.
    @ObservationIgnored var assign: (AppRow, Device?) -> Void = { _, _ in }
    /// Ends the wait: the user went back, or the window is closing.
    @ObservationIgnored var cancel: (_ closing: Bool) -> Void = { _ in }
    // the pointer may already rest where the window opens; only a moved one picks a row
    private var pointer = NSEvent.mouseLocation
    /// When the view turned, and when apps moved the bar.
    @ObservationIgnored private var turned = Date.distantPast
    @ObservationIgnored private var grown = Date.distantPast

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
    /// For every device and app, so the window keeps its size while you type.
    var height: Double {
        let headers = Set(all.map(\.side)).count + (apps.isEmpty ? 0 : 1)
        return Style.search + Style.bar + 2 * Style.edge + Double(max(all.count + apps.count, 1)) * Style.row + Double(headers) * Style.header
    }
    /// What Return does, for the bar.
    var action: String? {
        if waiting != nil { return nil }
        if let message { return message.action }
        return switch (current, picking) {
        case (nil, _): nil
        case (_, let app?): "Use for \(app.name)"
        case (.device(let device), nil): "Use for \(device.side.title)"
        default: "Choose speaker"
        }
    }

    init(_ all: [Device], hotkey: Bool, choose: @escaping (Device) -> Void) {
        (self.all, self.hotkey, self.choose) = (all, hotkey, choose)
        highlighted = (likely(all.filter { $0.side == .output }) ?? all.first)?.id
        volumeChanged = { [weak self] in self?.readVolume($0) }
        all.forEach { $0.followVolume(true) }
    }

    /// Stops everything still running, once the window has closed.
    func stop() {
        reader?.terminate()
        volumeChanged = nil
        all.forEach { $0.followVolume(false) }
        if waiting != nil { cancel(true) }
    }

    private func readVolume(_ audio: AudioDeviceID) {
        if let place = all.firstIndex(where: { $0.audio == audio && $0.side == .output }) { all[place].readVolume() }
    }

    /// Adds the apps below the devices; the highlight stays where it is.
    func show(_ apps: [AppRow]) {
        self.apps = apps
        (isFinding, grown) = (false, .now)
        if current == nil {
            highlighted = rows.first?.id
            announce(or: "No match")
        }
    }

    /// How the choices are doing may change while the window is open.
    func refresh(_ apps: [AppRow]) {
        if apps != self.apps { self.apps = apps }
        if let now = apps.first(where: { $0.app.key == picking?.app.key }), now != picking { picking = now }
    }

    func move(_ step: Int) {
        let rows = rows
        guard !rows.isEmpty, message == nil, waiting == nil else { return }
        problem = nil
        let place = rows.firstIndex { $0.id == highlighted } ?? 0
        highlighted = rows[(place + step + rows.count) % rows.count].id
        announce(or: "")
    }

    func hover(_ row: Row) { if NSEvent.mouseLocation != pointer { highlighted = row.id } }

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
    func battery(_ device: Device) -> Int? { device.bluetooth.flatMap { batteries[$0] } }

    func confirm() {
        guard waiting == nil else { return }
        if let message { message.run() } else if let current { use(current) }
    }

    /// A click soon after things have moved may be the second half of a double click on what was there before.
    func click(_ row: Row?) {
        let limit = NSEvent.doubleClickInterval, isNew = if case .app = row { true } else { row == nil }
        guard Date.now.timeIntervalSince(turned) > limit, !isNew || Date.now.timeIntervalSince(grown) > limit else { return }
        if let row { if waiting == nil { use(row) } } else { confirm() }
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
        if waiting != nil {
            waiting = nil
            message = nil
            cancel(false)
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
        (turned, pointer) = (.now, NSEvent.mouseLocation)
        let rows = rows
        highlighted = (rows.first { row in if let before, app == nil, case .app(let one) = row { one.app.key == before.app.key } else { false } }
            ?? rows.first { app != nil && !isInUse($0) } ?? rows.first)?.id
        announce(or: "", after: app.map { "Speaker for \($0.name). " } ?? "")
    }

    // the search field keeps the focus, so VoiceOver has to be told
    private func announce(or none: String, after start: String = "") {
        let kind = switch current { case .device(let device): ", \(device.side.title)"; case .app: ", App"; default: "" }
        say(start + (current.map { row in "\(row.name)\(kind)\(details(row).map { ", \($0)" }.joined())" } ?? none))
    }
    private func say(_ text: String) { if !text.isEmpty { AccessibilityNotification.Announcement(text).post() } }
}

struct Backdrop: NSViewRepresentable {
    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        (view.material, view.blendingMode, view.state) = (.popover, .behindWindow, .active)
        let side = 2 * Style.radius + 1
        let mask = NSImage(size: NSSize(width: side, height: side), flipped: false) {
            NSBezierPath(roundedRect: $0, xRadius: Style.radius, yRadius: Style.radius).fill()
            return true
        }
        mask.capInsets = NSEdgeInsets(top: Style.radius, left: Style.radius, bottom: Style.radius, right: Style.radius)
        mask.resizingMode = .stretch
        view.maskImage = mask
        return view
    }
    func updateNSView(_ view: NSVisualEffectView, context: Context) {}
}

struct PickerView: View {
    @Bindable var picker: Picker

    private var hint: String { picker.picking.map { _ in "Search speakers…" } ?? "Search sound devices…" }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Style.radius, style: .continuous)
        let sections = picker.sections
        VStack(spacing: 0) {
            TextField("", text: $picker.search, prompt: Text(hint).foregroundStyle(Style.soft))
                .textFieldStyle(.plain).font(.system(size: 17)).padding(.horizontal, 18).frame(height: Style.search)
                .accessibilityLabel(picker.picking.map { "Search speakers for \($0.name)" } ?? "Search sound devices")
            Rectangle().fill(Style.line).frame(height: 1)
            if let message = picker.message {
                VStack(spacing: 6) {
                    Text(message.title).font(.system(size: 14, weight: .medium)).multilineTextAlignment(.center)
                    Text(message.text).font(.system(size: 13)).foregroundStyle(Style.soft).multilineTextAlignment(.center)
                }
                .padding(.horizontal, 60).frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityElement(children: .combine)
            } else if sections.isEmpty {
                Text(picker.search.isEmpty ? "No sound device was found." : "No \(picker.apps.isEmpty || picker.picking != nil ? "device" : "device or app") matches “\(picker.search)”")
                    .font(.system(size: 13)).foregroundStyle(Style.soft).lineLimit(1).truncationMode(.middle)
                    .padding(.horizontal, 18).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { scroll in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(sections, id: \.title) { section in
                                Text(section.title).font(.system(size: 12, weight: .medium)).foregroundStyle(Style.soft).lineLimit(1).truncationMode(.middle)
                                    .padding(.horizontal, 10).frame(height: Style.header).accessibilityAddTraits(.isHeader)
                                ForEach(section.rows) { row($0) }
                            }
                        }
                        .padding(Style.edge)
                    }
                    .scrollBounceBehavior(.basedOnSize)
                    .onChange(of: picker.highlighted, initial: true) { _, id in scroll.scrollTo(id) }
                }
                // a new list, so it starts at the top
                .id(picker.picking?.app.key)
            }
            bar
        }
        .foregroundStyle(Style.foreground)
        .background(Style.background)
        .clipShape(shape)
        .background(Backdrop())
        .overlay(shape.strokeBorder(Style.line))
    }

    // one width, so the numbers line up from row to row
    private func level(_ icon: Solar, _ text: String) -> some View {
        HStack(spacing: 5) {
            icon.view(15)
            Text(text).monospacedDigit().fixedSize()
        }
        .frame(width: 60, alignment: .trailing)
    }

    private func row(_ row: Row) -> some View {
        Button { picker.click(row) } label: {
            HStack(spacing: 10) {
                if case .app(let app) = row, let icon = appIcon(app.app.key) {
                    // macOS leaves a margin inside the picture, so this looks as large as the other tiles
                    Image(nsImage: icon).resizable().interpolation(.high).frame(width: 30, height: 30).frame(width: 26, height: 26).accessibilityHidden(true)
                } else {
                    row.icon.view(15).frame(width: 26, height: 26).background(Style.pill, in: .rect(cornerRadius: 7, style: .continuous))
                }
                Text(row.name).font(.system(size: 14, weight: .medium)).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 12)
                HStack(spacing: 12) {
                    if picker.isInUse(row) { Text("In use").fixedSize() }
                    if case .app(let app) = row { Text(app.status).lineLimit(1).truncationMode(.middle).frame(maxWidth: Style.width * 0.4, alignment: .trailing) }
                    if case .device(let device) = row {
                        if let battery = picker.battery(device) { level(.battery, "\(battery)%") }
                        if device.isMuted { level(.volume, "Muted") } else if let volume = device.volume { level(.volume, "\(volume)%") }
                    }
                }
                .font(.system(size: 13)).foregroundStyle(Style.soft)
            }
            .padding(.horizontal, 10).frame(height: Style.row)
            .background(row.id == picker.highlighted ? Style.chosen : .clear, in: .rect(cornerRadius: 8, style: .continuous))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .id(row.id)
        .onContinuousHover { if case .active = $0 { picker.hover(row) } }
        .accessibilityLabel(row.name)
        .accessibilityValue(picker.details(row).joined(separator: ", "))
    }

    private var bar: some View {
        HStack(spacing: 8) {
            Solar.speaker.view(15).foregroundStyle(Style.soft)
            if let problem = picker.problem {
                Text(problem).lineLimit(1).truncationMode(.middle)
            } else if let waiting = picker.waiting, picker.message == nil {
                Text("Waiting for sound from \(waiting)…").lineLimit(1).truncationMode(.middle)
            } else if picker.picking != nil {
                Text("Esc goes back").foregroundStyle(Style.soft).fixedSize()
            } else if picker.hotkey {
                Text("⌃⌥O opens this").foregroundStyle(Style.soft).accessibilityLabel("Control Option O opens this")
            } else {
                Text("Sound").foregroundStyle(Style.soft)
            }
            Spacer()
            if let action = picker.action {
                Button { picker.click(nil) } label: {
                    HStack(spacing: 8) {
                        Text(action).fontWeight(.medium).lineLimit(1).truncationMode(.middle)
                        Text("↩").frame(width: 22, height: 20).background(Style.pill, in: .rect(cornerRadius: 5, style: .continuous)).accessibilityHidden(true)
                    }
                    .frame(maxHeight: .infinity).contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
        .font(.system(size: 12)).padding(.leading, 18).padding(.trailing, 10).frame(height: Style.bar)
        .background(Style.pill)
        .overlay(alignment: .top) { Rectangle().fill(Style.line).frame(height: 1) }
    }
}

final class Panel: NSPanel, NSWindowDelegate {
    let picker: Picker
    private let done: () -> Void
    /// While the app is still being brought to the front, losing the focus does not mean a click elsewhere.
    var settling = false
    private let tallest: Double

    init(_ picker: Picker, done: @escaping () -> Void) {
        (self.picker, self.done) = (picker, done)
        let mouse = NSEvent.mouseLocation
        let screen = (NSScreen.screens.first { NSMouseInRect(mouse, $0.frame, false) } ?? NSScreen.main)?.visibleFrame ?? .zero
        tallest = min(480, screen.height * 0.8)
        let height = min(picker.height + 1, tallest)
        super.init(contentRect: NSRect(x: screen.midX - Style.width / 2, y: screen.maxY - screen.height * 0.2 - height, width: Style.width, height: height),
                   styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        title = "Sound"
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        level = .floating
        // a key opens it many times a day, so it appears at once
        animationBehavior = .none
        collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        contentView = NSHostingView(rootView: PickerView(picker: picker))
        delegate = self
    }

    /// The window grows downwards, so the devices stay where they are.
    func show(_ apps: [AppRow]) {
        picker.show(apps)
        let height = min(picker.height + 1, tallest)
        setFrame(NSRect(x: frame.minX, y: frame.maxY - height, width: frame.width, height: height), display: true)
    }

    override var canBecomeKey: Bool { true }
    func windowDidResignKey(_ notification: Notification) { if !settling { done() } }

    // SwiftUI's own focus is lost when it is set before the window is key
    func windowDidBecomeKey(_ notification: Notification) {
        func field(in view: NSView) -> NSView? { view is NSTextField ? view : view.subviews.lazy.compactMap(field).first }
        contentView?.layoutSubtreeIfNeeded()
        if let search = contentView.flatMap(field) { makeFirstResponder(search) }
    }

    // before the search field, which would move its cursor
    override func sendEvent(_ event: NSEvent) {
        // while an input method is composing, these keys belong to it
        let composing = (firstResponder as? NSTextView)?.hasMarkedText() == true
        guard event.type == .keyDown, !composing else { return super.sendEvent(event) }
        switch event.keyCode {
        case 125: picker.move(1)
        case 126: picker.move(-1)
        case 48: picker.move(event.modifierFlags.contains(.shift) ? -1 : 1)
        case 36, 76: if !event.isARepeat { picker.confirm() }
        // a key still held down was for the search it has just emptied
        case 51 where picker.message != nil || picker.search.isEmpty: if !event.isARepeat { _ = picker.back() }
        case 53 where picker.message == nil && !picker.search.isEmpty: picker.search = ""
        case 53: if !event.isARepeat, !picker.back() { done() }
        // the search is out of use behind a message, but keeps the focus
        default: if picker.message == nil || event.modifierFlags.contains(.command) { super.sendEvent(event) }
        }
    }
}
