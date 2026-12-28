import AppKit
import Carbon.HIToolbox
import ServiceManagement

/// How the window looks. The menu of the icon has the choice.
enum Design: String, CaseIterable {
    case new, classic
    var title: String { self == .new ? "New" : "Classic" }
}

/// The menu bar icon, the hotkey, and the window while it is open.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private(set) var panel: Panel? { didSet { if panel != nil { endLeaving() } } }
    /// The last window, while its closing is still to be seen.
    private(set) var leaving: Leaving?
    private var closed = Date.distantPast
    private var hotkey = false
    /// Apps with their own speaker. macOS before 14.2 cannot do it, and then the window has no apps.
    var routes: Routes?
    var findApps: (@escaping @MainActor ([String: SoundApp]) -> Void) -> Void = { done in
        DispatchQueue.global(qos: .userInitiated).async {
            let apps = soundApps()
            DispatchQueue.main.async { done(apps) }
        }
    }
    var findNewest: (@escaping @MainActor ([Int]?) -> Void) -> Void = { done in Task { await done(newestVersion()) } }
    // the self-check leaves the user's settings alone, puts nothing on the screen and opens no page
    var readDesign: () -> String? = { UserDefaults.standard.string(forKey: "design") }
    var writeDesign: (String) -> Void = { UserDefaults.standard.set($0, forKey: "design") }
    var design: Design { readDesign().flatMap(Design.init) ?? .new }
    var present: (Panel) -> Void = { panel in
        NSApp.unhideWithoutActivation()
        panel.makeKeyAndOrderFront(nil)
        panel.stage?.open()
    }
    var isOnScreen: (Panel) -> Bool = { $0.isVisible }
    /// The focus may still be passed around for a moment, after an opening from Finder or Spotlight or a click in another app.
    var settle: (Panel) -> Void = { panel in
        // macOS's question has the focus then, and the window is protected until it is answered
        guard panel.picker.waiting == nil else { return }
        panel.settling = true
        NSApp.activate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak panel] in
            guard let panel, panel.isVisible, panel.picker.waiting == nil else { return }
            if !panel.isKeyWindow { panel.makeKeyAndOrderFront(nil) }
            panel.settling = false
        }
    }
    var browse: (URL) -> Void = { NSWorkspace.shared.open($0) }
    private var isChecking = false, answer: UpdateAnswer?
    // lazy, so that the self-check adds no icon
    private lazy var icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)

    func applicationDidFinishLaunching(_ notification: Notification) {
        registerKey()
        if #available(macOS 14.2, *) { routes = Routes(.real) }
        NSApp.mainMenu = editMenu()
        let image = Solar.speaker.image(18, line: 1.9)
        image.accessibilityDescription = "Audio Switch"
        icon.button?.image = image
        icon.button?.toolTip = hotkey ? "Audio Switch (⌃⌥O)" : "Audio Switch (another app uses ⌃⌥O)"
        icon.button?.target = self
        icon.button?.action = #selector(iconClicked)
        icon.button?.sendAction(on: [.leftMouseDown, .rightMouseDown])
        let launch = NSAppleEventManager.shared().currentAppleEvent
        if launch?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue != keyAELaunchedAsLogInItem { showInFront() }
    }

    /// Never seen, but the editing keys only work through a menu.
    private func editMenu() -> NSMenu {
        let edit = NSMenu(title: "Edit"), menu = NSMenu()
        edit.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(withTitle: "Cut", action: #selector(NSText.cut), keyEquivalent: "x")
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy), keyEquivalent: "c")
        edit.addItem(withTitle: "Paste", action: #selector(NSText.paste), keyEquivalent: "v")
        edit.addItem(withTitle: "Select All", action: #selector(NSText.selectAll), keyEquivalent: "a")
        menu.addItem(withTitle: "Edit", action: nil, keyEquivalent: "").submenu = edit
        return menu
    }

    /// Control-Option-O from any app. This old call is the one that needs no Accessibility permission.
    private func registerKey() {
        var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
            MainActor.assumeIsolated { (NSApp.delegate as? AppDelegate)?.toggle() }
            return noErr
        }, 1, &pressed, nil, nil)
        var key: EventHotKeyRef?
        let id = EventHotKeyID(signature: 0x4153_5754, id: 1)
        // exclusive: otherwise it succeeds even when another app holds the keys and we would never hear them
        hotkey = RegisterEventHotKey(UInt32(kVK_ANSI_O), UInt32(controlKey | optionKey), id, GetApplicationEventTarget(), OptionBits(kEventHotKeyExclusive), &key) == noErr
    }

    @objc private func iconClicked() {
        let event = NSApp.currentEvent
        guard event?.type == .rightMouseDown || event?.modifierFlags.contains(.control) == true else {
            // this click has just closed the window by taking its focus
            if Date.now.timeIntervalSince(closed) > 0.3 { toggle() }
            return
        }
        let menu = NSMenu()
        let open = menu.addItem(withTitle: "Open", action: #selector(show), keyEquivalent: hotkey ? "o" : "")
        open.keyEquivalentModifierMask = [.control, .option]
        menu.addItem(designItem())
        let login = menu.addItem(withTitle: "Open at Login", action: #selector(toggleLogin), keyEquivalent: "")
        login.state = SMAppService.mainApp.status == .enabled ? .on : .off
        let update = menu.addItem(withTitle: "Check for Updates…", action: #selector(checkForUpdates), keyEquivalent: "")
        menu.addItem(.separator())
        menu.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate), keyEquivalent: "")
        [open, login, update].forEach { $0.target = self }
        icon.menu = menu
        icon.button?.performClick(nil)
        icon.menu = nil
    }

    func designItem() -> NSMenuItem {
        let item = NSMenuItem(title: "Design", action: nil, keyEquivalent: ""), choices = NSMenu()
        for one in Design.allCases {
            let choice = choices.addItem(withTitle: one.title, action: #selector(chooseDesign), keyEquivalent: "")
            (choice.target, choice.representedObject, choice.state) = (self, one.rawValue, one == design ? .on : .off)
        }
        item.submenu = choices
        return item
    }
    /// For the next opening. The one already ticked changes nothing.
    @objc func chooseDesign(_ choice: NSMenuItem) {
        guard let name = choice.representedObject as? String, name != design.rawValue else { return }
        writeDesign(name)
        hide()
    }

    @objc private func toggleLogin() {
        let app = SMAppService.mainApp
        do {
            if app.status == .enabled { try app.unregister() } else { try app.register() }
        } catch where app.status != .requiresApproval {
            let alert = NSAlert(error: error)
            // seen even if macOS does not bring the app to the front
            alert.window.level = .floating
            alert.window.preventsApplicationTerminationWhenModal = false
            NSApp.unhideWithoutActivation()
            NSApp.activate()
            alert.runModal()
            NSApp.hide(nil)
        } catch {}
        // turned off in System Settings: only the user can turn it on again, there
        if app.status == .requiresApproval { SMAppService.openSystemSettingsLoginItems() }
    }

    /// The only thing that goes online, and only when pressed.
    @objc func checkForUpdates() {
        guard !isChecking else { return }
        isChecking = true
        findNewest { [weak self] newest in
            let own = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
            self?.answer = UpdateAnswer(newest: newest, own: own.flatMap { versionNumbers($0) })
            self?.tellAnswer()
        }
    }

    /// Not while the window is open: it would take the place of the cards.
    private func tellAnswer() {
        // in a turn of its own, after any menu or other message
        RunLoop.main.perform(inModes: [.default]) { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.panel == nil, let answer = self.answer else { return }
                self.answer = nil
                self.tell(answer)
                self.isChecking = false
            }
        }
    }

    /// In a window without devices, so that nothing is looked for. It closes with the message.
    private func tell(_ answer: UpdateAnswer) {
        let panel = window(Picker([]) { _ in })
        let leave: () -> Void = { [weak self] in self?.hide() }
        panel.picker.message = if answer.isNewer {
            Message(title: answer.title, text: answer.text, action: "Download", run: { [weak self] in
                self?.hide()
                self?.browse(newestRelease)
            }, other: "Later", onlyClick: true, leave: leave)
        } else { Message(title: answer.title, text: answer.text, action: "OK", run: leave, other: nil, leave: leave) }
        self.panel = panel
        present(panel)
        settle(panel)
    }

    func toggle() { if panel == nil { show() } else { hide() } }

    @objc func show() {
        if let message = NSApp.modalWindow {
            // it waits for an answer first
            NSApp.unhideWithoutActivation()
            NSApp.activate()
            return message.makeKeyAndOrderFront(nil)
        }
        guard panel == nil else { return }
        build(Side.allCases.flatMap(devices))
        if let panel { present(panel) }
    }

    /// For an opening from Finder or Spotlight.
    private func showInFront() {
        show()
        if let panel { settle(panel) }
    }

    private func window(_ picker: Picker) -> Panel {
        let done: () -> Void = { [weak self] in self?.hide() }
        return design == .classic ? ClassicPanel(picker, hotkey: hotkey, done: done) : Panel(picker, done: done)
    }

    func build(_ all: [Device]) {
        let picker = Picker(all) { [weak self] in self?.choose($0) }
        panel = window(picker)
        if all.contains(where: { $0.kind == .bluetooth }) { picker.readBluetooth() }
        guard routes != nil else { return }
        picker.assign = { [weak self] in self?.assign($0, $1) }
        picker.cancel = { [weak self] closing in
            self?.panel?.settling = false
            if closing { self?.routes?.leave() } else { self?.routes?.cancel() }
        }
        picker.isFinding = true
        routes?.retry()
        findApps { [weak self, weak panel] apps in
            guard let self, let panel else { return }
            panel.show(rows(apps, all))
            routes?.onChange = { [weak self, weak panel] in
                if let self, let panel { panel.picker.refresh(rows(apps, all)) }
            }
        }
    }

    /// Those with sound, and any the user has set, so that each choice can be undone.
    private func rows(_ apps: [String: SoundApp], _ devices: [Device]) -> [AppRow] {
        guard let routes else { return [] }
        let listed = apps.values.filter { $0.inDock || !$0.playing.isEmpty }.map(\.key)
        return Set(listed).union(routes.choices.keys).map { key in
            let choice = routes.choices[key], app = apps[key] ?? SoundApp(key: key, name: choice?.name ?? key)
            var row = AppRow(app: app, name: app.name, speaker: choice?.speaker)
            if let choice {
                let device = devices.first { $0.side == .output && $0.uid == choice.speaker }
                row.status = if let device {
                    if !routes.isAllowed, app.playsOn != [device.audio] { "Needs permission" } else {
                        switch routes.state(key) { case .fine: device.name; case .waiting: "Waiting for sound"; case .failed: "Could not switch" }
                    }
                } else { "Not connected" }
            }
            return row
        }
        .sorted { ($0.name.localizedLowercase, $0.app.key) < ($1.name.localizedLowercase, $1.app.key) }
    }

    private func assign(_ row: AppRow, _ device: Device?) {
        guard let routes, let picker = panel?.picker else { return }
        guard let device else {
            routes.clear(row.app.key)
            return hide()
        }
        // already there by itself needs no permission
        guard !routes.isAllowed, row.app.playsOn != [device.audio] else { return send(row, to: device, first: false) }
        guard !row.app.playing.isEmpty else { return picker.problem = "Play something in \(row.name), then open this again." }
        picker.message = Message(
            title: "Play \(row.name) on another speaker?",
            text: "Audio Switch has to receive its sound. macOS calls this recording audio. Nothing is saved or sent.",
            action: "Continue") { [weak self] in self?.send(row, to: device, first: true) }
    }

    private func send(_ row: AppRow, to device: Device, first: Bool) {
        guard let routes, let panel else { return }
        let picker = panel.picker
        if first { picker.message = Message(title: "Waiting for sound from \(row.name)", text: "If macOS asks, choose Allow. Keep \(row.name) playing.", other: "Cancel") }
        picker.waiting = row.name
        // macOS's question takes the focus, which must not close the window
        panel.settling = first
        routes.choose(row.app, name: row.name, device.uid) { [weak self, weak panel] outcome in
            guard let self, let panel, self.panel === panel else { return }
            picker.waiting = nil
            panel.settling = false
            if panel.isVisible, first, outcome != .done { panel.makeKeyAndOrderFront(nil) }
            switch outcome {
            case .done: hide()
            case .failed:
                picker.message = nil
                picker.problem = "Could not switch \(row.name) to \(device.name)."
            case .later:
                picker.message = Message(
                    title: "\(row.name) is quiet now",
                    text: "It moves to \(device.name) when it plays. If you hear it now, allow Audio Switch in Privacy & Security, Screen & System Audio Recording.",
                    action: "Open Settings", run: openSettings)
            case .silent:
                picker.message = Message(
                    title: "No sound came from \(row.name)",
                    text: "Check that it is playing. Then allow Audio Switch in Privacy & Security, Screen & System Audio Recording, and try again.",
                    action: "Open Settings", run: openSettings)
            }
        }
    }

    private func openSettings() {
        hide()
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")!)
    }

    func applicationWillTerminate(_ notification: Notification) {
        // macOS gives every app its own speaker back when this program ends, so it ends even if a sound call hangs
        DispatchQueue.global().asyncAfter(deadline: .now() + 1.5) { _exit(0) }
        routes?.stop()
        if #available(macOS 14.2, *) { Route.finish() }
    }

    func hide() {
        guard let panel else { return }
        self.panel = nil
        closed = .now
        panel.picker.stop()
        routes?.onChange = {}
        let hadFocus = panel.isKeyWindow
        if panel.stage != nil, isOnScreen(panel) { leave(panel) }
        panel.orderOut(nil)
        // gives the focus back to the app that had it; after a click elsewhere, the focus is already on its way there
        if hadFocus { NSApp.hide(nil) }
        if answer != nil { tellAnswer() }
    }

    private func leave(_ panel: Panel) {
        let leaving = Leaving(panel)
        self.leaving = leaving
        if panel.isVisible { leaving.orderFrontRegardless() }
        panel.stage?.close()
        DispatchQueue.main.asyncAfter(deadline: .now() + Motion.closing) { [weak self, weak leaving] in
            if let self, let leaving, self.leaving === leaving { endLeaving() }
        }
    }
    private func endLeaving() {
        leaving?.orderOut(nil)
        leaving?.contentView = nil
        leaving = nil
    }

    private func choose(_ device: Device) {
        if use(device) { hide() } else { panel?.picker.problem = "Could not switch to \(device.name)." }
    }

    // opened again from Finder or Spotlight
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        showInFront()
        return false
    }
}
