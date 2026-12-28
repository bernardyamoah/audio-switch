import AppKit
import Carbon.HIToolbox
import ServiceManagement
import SwiftUI

/// The keys that open the window from any app.
struct Shortcut: Equatable {
    static let standard = Shortcut(code: kVK_ANSI_O, flags: [.control, .option], key: "O")
    private static let modifiers: [(flag: NSEvent.ModifierFlags, title: String, spoken: String, carbon: Int)] = [
        (.control, "⌃", "Control", controlKey), (.option, "⌥", "Option", optionKey), (.shift, "⇧", "Shift", shiftKey), (.command, "⌘", "Command", cmdKey)]
    /// Keys without a character to show: what to print, what to say, and how a menu knows them.
    private static let named: [Int: (title: String, spoken: String, menu: String)] = {
        var keys = [kVK_Space: ("Space", "Space", " "), kVK_Return: ("↩", "Return", "\r"), kVK_ANSI_KeypadEnter: ("⌤", "Enter", "\u{3}"), kVK_Tab: ("⇥", "Tab", "\t"),
                    kVK_UpArrow: ("↑", "Up Arrow", "\u{F700}"), kVK_DownArrow: ("↓", "Down Arrow", "\u{F701}"), kVK_LeftArrow: ("←", "Left Arrow", "\u{F702}"), kVK_RightArrow: ("→", "Right Arrow", "\u{F703}"),
                    kVK_Home: ("↖", "Home", "\u{F729}"), kVK_End: ("↘", "End", "\u{F72B}"), kVK_PageUp: ("⇞", "Page Up", "\u{F72C}"), kVK_PageDown: ("⇟", "Page Down", "\u{F72D}")]
        let functions = [kVK_F1, kVK_F2, kVK_F3, kVK_F4, kVK_F5, kVK_F6, kVK_F7, kVK_F8, kVK_F9, kVK_F10, kVK_F11, kVK_F12, kVK_F13, kVK_F14, kVK_F15, kVK_F16, kVK_F17, kVK_F18, kVK_F19, kVK_F20]
        for (place, code) in functions.enumerated() { keys[code] = ("F\(place + 1)", "F\(place + 1)", String(Character(UnicodeScalar(0xF704 + place)!))) }
        return keys
    }()

    let code: Int, flags: NSEvent.ModifierFlags
    // shortcut: the name is the one from when it was recorded, until the keys are recorded again after a change of keyboard layout
    let key: String

    /// The name may differ after a change of keyboard layout; the keys are still the same.
    static func == (one: Self, other: Self) -> Bool { one.code == other.code && one.flags == other.flags }

    var title: String { Self.modifiers.filter { flags.contains($0.flag) }.map(\.title).joined() + key }
    var spoken: String { (Self.modifiers.filter { flags.contains($0.flag) }.map(\.spoken) + [spokenKey]).joined(separator: " ") }
    /// VoiceOver may leave out a comma or a full stop.
    private var spokenKey: String {
        if let named = Self.named[code] { return named.spoken }
        guard key.count == 1, let sign = key.unicodeScalars.first, !sign.properties.isAlphabetic, sign.properties.numericType == nil else { return key }
        return ["/": "Slash", "\\": "Backslash", "-": "Minus"][key] ?? sign.properties.name?.capitalized ?? key
    }
    var menuKey: String { Self.named[code]?.menu ?? (key.count == 1 ? key.lowercased() : "") }
    var carbonFlags: Int { Self.modifiers.reduce(0) { $0 | (flags.contains($1.flag) ? $1.carbon : 0) } }

    /// As it is saved. No text at all is the standard one, and an empty text none.
    var text: String { "\(code) \(flags.rawValue) \(key)" }
    static func read(_ text: String?) -> Shortcut? {
        guard text != "" else { return nil }
        let parts = (text ?? "").split(separator: " ", maxSplits: 2)
        guard parts.count == 3, let code = Int(parts[0]), (0...127).contains(code), let flags = UInt(parts[1]) else { return .standard }
        return Shortcut(code, NSEvent.ModifierFlags(rawValue: flags), String(parts[2])) ?? .standard
    }

    /// None without ⌃, ⌥ or ⌘: it would take a plain key from every app.
    init?(_ code: Int, _ flags: NSEvent.ModifierFlags, _ key: String) {
        guard !flags.isDisjoint(with: [.control, .option, .command]) else { return nil }
        self.init(code: code, flags: flags.intersection([.control, .option, .shift, .command]), key: key)
    }
    init?(_ event: NSEvent) {
        let code = Int(event.keyCode), typed = event.characters(byApplyingModifiers: []) ?? ""
        // "ß" would become two letters; a dead key types nothing
        let large = typed.uppercased().count == 1 ? typed.uppercased() : typed
        let isSeen = large.count == 1 && large.unicodeScalars.allSatisfy { $0.properties.generalCategory != .control && $0.properties.generalCategory != .privateUse }
        let key = Self.named[code]?.title ?? (isSeen ? (event.modifierFlags.contains(.numericPad) ? "Num \(large)" : large) : "Key \(code)")
        self.init(code, event.modifierFlags, key)
    }
    private init(code: Int, flags: NSEvent.ModifierFlags, key: String) { (self.code, self.flags, self.key) = (code, flags, key) }
}

/// What the Settings page shows and does. The search field keeps the focus here too, so this has its own for Tab.
@MainActor @Observable
final class Settings {
    enum Control: Hashable { case resetKeys, keys, login, design(Design), update, app(String), back }
    /// An app and the speaker it is set to, or none after Reset.
    struct Choice: Identifiable { let id: String, name: String; var speaker: String? }
    private enum Problem { case modifier, taken(Shortcut) }

    private(set) var shortcut: Shortcut?
    private(set) var isRecording = false
    /// Not while another app has the keys.
    private var isHeld: Bool
    private var problem: Problem?
    private(set) var design: Design
    private(set) var login: SMAppService.Status
    private(set) var loginProblem = ""
    private(set) var update: String
    private(set) var isNewer = false
    private var isChecking = false
    /// None hides the group: this macOS cannot do it.
    private(set) var apps: [Choice]?
    private(set) var focus: Control?
    /// When a button became another one.
    @ObservationIgnored private var changed: [Control: Date] = [:]

    // what it does outside of this page; nothing in the pictures
    /// Whether the new keys could be had.
    @ObservationIgnored var changeKeys: (Shortcut?) -> Bool = { _ in true }
    @ObservationIgnored var switchLogin: (Bool) throws -> Void = { _ in }
    @ObservationIgnored var readLogin: () -> SMAppService.Status = { .enabled }
    @ObservationIgnored var openLogin: () -> Void = {}
    @ObservationIgnored var chooseDesign: (Design) -> Void = { _ in }
    @ObservationIgnored var findUpdate: (@escaping @MainActor (UpdateAnswer) -> Void) -> Void = { _ in }
    @ObservationIgnored var download: () -> Void = {}
    @ObservationIgnored var resetApp: (String) -> Void = { _ in }
    @ObservationIgnored var leave: () -> Void = {}

    init(_ shortcut: Shortcut?, isHeld: Bool = true, design: Design, login: SMAppService.Status = .enabled, own: String?, apps: [Choice]?) {
        (self.shortcut, self.isHeld, self.design, self.login, self.apps) = (shortcut, isHeld, design, login, apps)
        update = own.map { "You have \($0)" } ?? ""
    }

    var canResetKeys: Bool { !isRecording && shortcut != .standard }
    var keys: String { isRecording ? "Press keys" : shortcut?.title ?? "None" }
    /// The line below Shortcut, as it is read and as it is said.
    var keysText: (seen: String, spoken: String) {
        func both(_ text: String) -> (String, String) { (text, text) }
        func taken(_ keys: Shortcut) -> (String, String) { ("Another app uses \(keys.title)", "Another app uses \(keys.spoken)") }
        return switch problem {
        case .modifier: ("Add ⌃, ⌥ or ⌘.", "Add Control, Option or Command.")
        case .taken(let keys): taken(keys)
        case nil:
            if isRecording { both("Esc cancels, Delete turns it off") } else if let shortcut { isHeld ? both("Opens the window") : taken(shortcut) } else { both("Use the menu bar icon") }
        }
    }
    var hasKeysProblem: Bool { problem != nil || !isRecording && shortcut != nil && !isHeld }
    var loginText: String { login == .requiresApproval ? "Turned off in System Settings" : loginProblem }

    /// In the order of Tab.
    var controls: [Control] {
        (canResetKeys ? [.resetKeys] : []) + [.keys, .login] + Design.allCases.map(Control.design) + [.update] + (apps ?? []).filter { $0.speaker != nil }.map { .app($0.id) } + [.back]
    }
    func label(_ control: Control) -> String {
        switch control {
        case .resetKeys: "Reset the shortcut"
        case .keys: isRecording ? "Press the new keys" : "Change the shortcut, now \(shortcut?.spoken ?? "none")"
        case .login: login == .requiresApproval ? "Open System Settings for Open at login" : "Open at login"
        case .design(let design): "\(design.title) design"
        case .update: isNewer ? "Download the update" : "Check for updates"
        case .app(let key): "Reset \(apps?.first { $0.id == key }?.name ?? "")"
        case .back: "Back"
        }
    }
    /// What VoiceOver says after the label.
    private func value(_ control: Control) -> String {
        switch control {
        case .resetKeys, .back: ""
        case .keys: keysText.spoken
        case .login: login == .requiresApproval ? loginText : "\(login == .enabled ? "on" : "off") \(loginText)"
        case .design(let design): design == self.design ? "selected" : ""
        case .update: update
        case .app(let key): apps?.first { $0.id == key }?.speaker ?? ""
        }
    }

    func move(_ step: Int) {
        let controls = controls
        let now = focus.flatMap(controls.firstIndex) ?? (step > 0 ? -1 : controls.count)
        focus = controls[(now + step + controls.count) % controls.count]
        tell(focus!)
    }
    private func tell(_ control: Control) { say("\(label(control)), \(value(control))") }

    /// The one Tab has reached.
    func press() { if let focus { press(focus) } }
    func press(_ control: Control) {
        // the second half of a double click was for the button that was there before
        if let date = changed[control], Date.now.timeIntervalSince(date) <= NSEvent.doubleClickInterval { return }
        let place = controls.firstIndex(of: control)
        if control != .keys { stopRecording() }
        switch control {
        case .resetKeys: change(to: .standard)
        case .keys:
            if isRecording { stopRecording() } else {
                (isRecording, problem) = (true, nil)
                changed[.keys] = .now
            }
            tell(.keys)
        case .login:
            if login == .requiresApproval { return openLogin() }
            let turnsOn = login != .enabled
            loginProblem = ""
            do { try switchLogin(turnsOn) } catch { loginProblem = "Could not turn it \(turnsOn ? "on" : "off")" }
            login = readLogin()
            if login == .requiresApproval { changed[.login] = .now }
            tell(.login)
        case .design(let new):
            guard new != design else { return }
            design = new
            chooseDesign(new)
            tell(control)
        case .update:
            guard !isNewer else { return download() }
            guard !isChecking else { return }
            (isChecking, update) = (true, "Checking…")
            say(update)
            findUpdate { [weak self] answer in
                guard let self else { return }
                (isChecking, update, isNewer) = (false, answer.short, answer.isNewer)
                changed[.update] = .now
                say(update)
            }
        case .app(let key):
            guard let place = apps?.firstIndex(where: { $0.id == key && $0.speaker != nil }) else { return }
            apps?[place].speaker = nil
            resetApp(key)
            say("\(apps?[place].name ?? ""), Default")
        case .back: return leave()
        }
        guard !controls.contains(control), let place else { return }
        // its button has gone, so Tab goes on from there; the wider one of the keys is also where Reset was
        let next = controls[min(place, controls.count - 1)]
        if focus == control { focus = next } else if control != .resetKeys { return }
        // a second quick press was not for that one
        changed[next] = .now
    }

    func stopRecording() { if isRecording { (isRecording, problem) = (false, nil) } }

    /// Every key goes here while recording.
    func record(_ event: NSEvent) {
        switch Int(event.keyCode) {
        case kVK_Escape: stopRecording()
        case kVK_Delete, kVK_ForwardDelete: change(to: nil)
        default:
            if let new = Shortcut(event) { return change(to: new) }
            problem = .modifier
        }
        say(isRecording ? keysText.spoken : "\(label(.keys)), \(keysText.spoken)")
    }

    private func change(to new: Shortcut?) {
        isRecording = false
        if changeKeys(new) { (shortcut, isHeld, problem) = (new, true, nil) } else { problem = new.map(Problem.taken) }
        tell(.keys)
    }
}

/// As high as what it scrolls, up to a limit.
struct Capped: Layout {
    let height: Double
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let size = subviews[0].sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        return CGSize(width: size.width, height: min(size.height, height))
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) { subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size)) }
}

/// The ring of the control that Tab has reached.
struct Focused: ViewModifier {
    let isOn: Bool, radius: Double
    func body(content: Content) -> some View {
        content.overlay { if isOn { RoundedRectangle(cornerRadius: radius + 5, style: .circular).stroke(lineWidth: 2).foregroundStyle(Style.foreground).padding(-5).allowsHitTesting(false).accessibilityHidden(true) } }
    }
}

/// One page in both designs: cards in two columns, or rows in a list.
struct SettingsPage: View {
    let settings: Settings, isList: Bool
    @Environment(\.colorScheme) private var scheme

    private var soft: Color { isList ? Classic.soft : Style.soft }
    private var slide: Animation? { isList ? nil : Motion.slide }

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView {
                Group {
                    if isList {
                        VStack(alignment: .leading, spacing: 0) {
                            heading("General", .gear)
                            general
                            if let apps = settings.apps { heading("Apps with their own speaker", .window); choices(apps) }
                        }
                        .padding(Classic.edge)
                    } else {
                        HStack(alignment: .top, spacing: 20) {
                            VStack(alignment: .leading, spacing: 8) { heading("General", .gear); general }
                            if let apps = settings.apps { VStack(alignment: .leading, spacing: 8) { heading("Apps with their own speaker", .window); choices(apps) } }
                        }
                        .padding(.horizontal, Style.edge).padding(.bottom, Style.edge)
                    }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            .onChange(of: settings.focus) { if let focus = settings.focus { scroll.scrollTo(focus, anchor: .center) } }
        }
    }

    @ViewBuilder private func heading(_ title: String, _ icon: Solar) -> some View {
        if isList { Classic.heading(title) } else { Heading(title: title, icon: icon).padding(.top, 4).padding(.bottom, 1) }
    }

    @ViewBuilder private var general: some View {
        let keys = settings.keysText
        row("Shortcut", keys.seen, spoken: keys.spoken, isProblem: settings.hasKeysProblem) {
            if settings.canResetKeys { button(.resetKeys, "Reset") }
            button(.keys, settings.keys, isMain: settings.isRecording, isKeys: !settings.isRecording && settings.shortcut != nil)
        }
        row("Open at login", settings.loginText, isProblem: !settings.loginProblem.isEmpty) {
            if settings.login == .requiresApproval { button(.login, "Open Settings") } else { login }
        }
        designs
        row("Updates", settings.update) { button(.update, settings.isNewer ? "Download" : "Check", isMain: settings.isNewer && !isList) }
    }

    @ViewBuilder private func choices(_ apps: [Settings.Choice]) -> some View {
        ForEach(apps) { app in
            row(app.name, app.speaker ?? "Default", key: app.id) { if app.speaker != nil { button(.app(app.id), "Reset") } }
        }
        if apps.isEmpty {
            let none = Text("None yet. Open the window and click an app to choose its speaker.").font(.system(size: 13))
            if isList {
                none.foregroundStyle(soft).padding(.horizontal, 10).frame(height: Classic.row)
            } else {
                none.lineSpacing(3).multilineTextAlignment(.center).foregroundStyle(Style.foreground.opacity(0.82)).frame(maxWidth: 215)
                    .frame(maxWidth: .infinity, minHeight: 120).background(Style.card, in: .rect(cornerRadius: 20, style: .circular))
            }
        }
    }

    @ViewBuilder private func row(_ name: String, _ text: String, spoken: String? = nil, isProblem: Bool = false, key: String? = nil, @ViewBuilder _ buttons: () -> some View) -> some View {
        let title = Text(name).font(.system(size: 14, weight: isList ? .medium : .semibold)).lineLimit(1).truncationMode(.middle)
        HStack(spacing: 10) {
            if let key { picture(key) }
            Group {
                if isList {
                    HStack(spacing: 0) {
                        title
                        Spacer(minLength: 12)
                        Text(text).font(.system(size: 13)).foregroundStyle(isProblem ? Classic.foreground : soft).lineLimit(1).truncationMode(.middle).frame(maxWidth: Classic.width * 0.45, alignment: .trailing)
                    }
                } else {
                    VStack(alignment: .leading, spacing: 0) {
                        title
                        // a problem may need a second line beside two buttons
                        if !text.isEmpty { Text(text).font(.system(size: 12)).foregroundStyle(isProblem ? Style.foreground.opacity(0.82) : soft).lineLimit(isProblem ? 2 : 1).truncationMode(.middle).fixedSize(horizontal: false, vertical: true) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .accessibilityElement(children: .ignore).accessibilityLabel(name).accessibilityValue(spoken ?? text)
            buttons().fixedSize()
        }
        .modifier(Box(isList: isList, leading: key == nil ? 14 : 10))
    }

    private struct Box: ViewModifier {
        let isList: Bool, leading: Double
        func body(content: Content) -> some View {
            if isList { content.padding(.horizontal, 10).frame(height: Classic.row) } else {
                content.padding(EdgeInsets(top: 8, leading: leading, bottom: 8, trailing: 10)).frame(minHeight: Style.small).background(Style.card, in: .rect(cornerRadius: 20, style: .circular))
            }
        }
    }

    @ViewBuilder private func picture(_ key: String) -> some View {
        let size = isList ? 26.0 : 32
        if let icon = appIcon(key) {
            // macOS leaves a margin inside the picture
            Image(nsImage: icon).resizable().interpolation(.high).frame(width: size + (isList ? 4 : 6), height: size + (isList ? 4 : 6)).frame(width: size, height: size).accessibilityHidden(true)
        } else if isList {
            Solar.window.view(15, line: 1.9).frame(width: size, height: size).background(Classic.pill, in: .rect(cornerRadius: 7, style: .continuous))
        } else {
            Solar.window.view(22).frame(width: size, height: size)
        }
    }

    private func button(_ control: Settings.Control, _ title: String, isMain: Bool = false, isKeys: Bool = false) -> some View {
        let radius = isList ? 7.0 : 16, reach = isList ? 7.0 : 6
        return Button { settings.press(control) } label: {
            Text(title).font(.system(size: isList ? 12 : isKeys ? 14 : 13, weight: isList ? .medium : .semibold)).tracking(isKeys && !isList ? 0.8 : 0)
                .padding(.horizontal, isList ? 10 : 14).frame(minWidth: isList ? 34 : control == .keys ? 72 : 36).frame(height: isList ? 26 : 32)
                .foregroundStyle(isMain ? (isList ? Classic.paper : Style.shell) : (isList ? Classic.foreground : Style.foreground))
                .background(isMain ? (isList ? Classic.foreground : Style.foreground) : (isList ? Classic.pill : Style.pill), in: .rect(cornerRadius: radius, style: isList ? .continuous : .circular))
                // easier to hit than it looks
                .padding(.vertical, reach).contentShape(.rect)
        }
        .buttonStyle(Press()).padding(.vertical, -reach)
        .modifier(Focused(isOn: settings.focus == control, radius: radius))
        .accessibilityLabel(settings.label(control)).id(control)
    }

    private var login: some View {
        let isOn = settings.login == .enabled
        return Button { settings.press(.login) } label: {
            Circle().fill(.white).frame(width: 20, height: 20).padding(3).frame(width: 44, height: 26, alignment: isOn ? .trailing : .leading)
                .background(isOn ? Style.orange : scheme == .dark ? Style.pill : .black.opacity(0.25), in: .capsule)
                .padding(.vertical, 7).contentShape(.rect).animation(slide, value: isOn)
        }
        .buttonStyle(Press()).padding(.vertical, -7)
        .modifier(Focused(isOn: settings.focus == .login, radius: 13))
        .accessibilityRepresentation { Toggle(settings.label(.login), isOn: Binding { isOn } set: { _ in settings.press(.login) }) }
        .id(Settings.Control.login)
    }

    @ViewBuilder private var designs: some View {
        let title = Text("Design").font(.system(size: 14, weight: isList ? .medium : .semibold)).accessibilityHidden(true)
        let looks = HStack(spacing: 10) { ForEach(Design.allCases, id: \.self, content: look) }
        if isList {
            HStack {
                title
                Spacer()
                looks
            }
            .padding(.horizontal, 10).frame(height: Classic.design)
        } else {
            VStack(alignment: .leading, spacing: 8) {
                title.frame(height: 18)
                looks
            }
            .padding(.vertical, 12).padding(.horizontal, 14).frame(maxWidth: .infinity, alignment: .leading).background(Style.card, in: .rect(cornerRadius: 20, style: .circular))
        }
    }

    private func look(_ design: Design) -> some View {
        let isChosen = settings.design == design, ink = isList ? Classic.foreground : Style.foreground, width = isList ? 111.0 : 154
        return Button { settings.press(.design(design)) } label: {
            VStack(spacing: 6) {
                Miniature(design: design, isDark: scheme == .dark).frame(width: width, height: width * 84 / 160).clipShape(.rect(cornerRadius: 10, style: .circular))
                    .overlay { RoundedRectangle(cornerRadius: 11, style: .circular).stroke(ink, lineWidth: 2).padding(-1).opacity(isChosen ? 1 : 0) }
                Text(design.title).font(.system(size: 12, weight: .semibold)).foregroundStyle(isChosen ? ink : isList ? soft : ink.opacity(0.82)).frame(height: 16)
            }
            .contentShape(.rect).animation(slide, value: isChosen)
        }
        .buttonStyle(Press())
        .modifier(Focused(isOn: settings.focus == .design(design), radius: 10))
        .accessibilityLabel(settings.label(.design(design))).accessibilityAddTraits(isChosen ? .isSelected : [])
        .id(Settings.Control.design(design))
    }
}

/// A small picture of the window in one of its designs, on the desktop behind it. Drawn 160 wide and 84 high.
private struct Miniature: View {
    let design: Design, isDark: Bool

    var body: some View {
        Canvas { context, size in
            func color(_ hex: Int) -> Color { Color(red: Double(hex >> 16) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255) }
            let card = isDark ? Color.white.opacity(0.18) : .black.opacity(0.11), text = isDark ? Color.white.opacity(0.5) : .black.opacity(0.44)
            func box(_ x: Double, _ y: Double, _ width: Double, _ height: Double, _ radius: Double, _ color: Color) {
                context.fill(Path(roundedRect: CGRect(x: x, y: y, width: width, height: height), cornerRadius: radius), with: .color(color))
            }
            context.scaleBy(x: size.width / 160, y: size.height / 84)
            box(0, 0, 160, 84, 0, color(isDark ? 0x4b6b7c : 0xa9c3cd))
            context.fill(Path(ellipseIn: CGRect(x: -42, y: 52, width: 176, height: 176)), with: .color(color(isDark ? 0x3c5867 : 0x8fb0bc)))
            box(0, 0, 160, 6, 0, isDark ? .black.opacity(0.2) : .white.opacity(0.36))
            if design == .new {
                var shell = Path()
                shell.move(to: CGPoint(x: 30, y: 0))
                shell.addLine(to: CGPoint(x: 130, y: 0))
                shell.addQuadCurve(to: CGPoint(x: 125, y: 5), control: CGPoint(x: 125, y: 0))
                shell.addLine(to: CGPoint(x: 125, y: 42))
                shell.addQuadCurve(to: CGPoint(x: 117, y: 50), control: CGPoint(x: 125, y: 50))
                shell.addLine(to: CGPoint(x: 43, y: 50))
                shell.addQuadCurve(to: CGPoint(x: 35, y: 42), control: CGPoint(x: 35, y: 50))
                shell.addLine(to: CGPoint(x: 35, y: 5))
                shell.addQuadCurve(to: CGPoint(x: 30, y: 0), control: CGPoint(x: 35, y: 0))
                context.fill(shell, with: .color(isDark ? .black : .white))
                for (place, x) in [41.0, 68, 95].enumerated() {
                    box(x, 9, 24, 18, 4, place == 1 ? (isDark ? .white : .black) : card)
                    box(x, 32, 24, 11, 3.5, card)
                }
            } else {
                box(41, 17, 78, 54, 4, color(isDark ? 0x171717 : 0xf6f6f6))
                box(46, 22, 26, 3, 1.5, text)
                box(41, 29, 78, 0.7, 0, card)
                box(44, 33, 72, 8, 2, card)
                for y in [35.5, 45.5, 55.5] {
                    box(47, y, 3, 3, 1, text)
                    box(53, y, 30, 3, 1.5, text)
                    box(104, y, 9, 3, 1.5, card)
                }
                box(41, 64, 78, 7, 3, card)
            }
        }
        .accessibilityHidden(true)
    }
}
