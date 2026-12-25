import AppKit
import Carbon.HIToolbox
import ServiceManagement

/// The menu bar icon, the hotkey, and the window while it is open.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private(set) var panel: Panel?
    private var closed = Date.distantPast
    private var hotkey = false
    // lazy, so that the self-check adds no icon
    private lazy var icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)

    func applicationDidFinishLaunching(_ notification: Notification) {
        registerKey()
        NSApp.mainMenu = editMenu()
        let image = Solar.speaker.image(18)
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
        let login = menu.addItem(withTitle: "Open at Login", action: #selector(toggleLogin), keyEquivalent: "")
        login.state = SMAppService.mainApp.status == .enabled ? .on : .off
        menu.addItem(.separator())
        menu.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate), keyEquivalent: "")
        [open, login].forEach { $0.target = self }
        icon.menu = menu
        icon.button?.performClick(nil)
        icon.menu = nil
    }

    @objc private func toggleLogin() {
        let app = SMAppService.mainApp
        do {
            if app.status == .enabled { try app.unregister() } else { try app.register() }
        } catch where app.status != .requiresApproval {
            let alert = NSAlert(error: error)
            // seen even if macOS does not bring the app to the front
            alert.window.level = .floating
            NSApp.unhideWithoutActivation()
            NSApp.activate()
            alert.runModal()
            NSApp.hide(nil)
        } catch {}
        // turned off in System Settings: only the user can turn it on again, there
        if app.status == .requiresApproval { SMAppService.openSystemSettingsLoginItems() }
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
        NSApp.unhideWithoutActivation()
        panel?.makeKeyAndOrderFront(nil)
    }

    /// For an opening from Finder or Spotlight, which may still pass the focus around for a moment.
    private func showInFront() {
        show()
        guard let panel else { return }
        panel.settling = true
        NSApp.activate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak panel] in
            guard let panel, panel.isVisible else { return }
            if !panel.isKeyWindow { panel.makeKeyAndOrderFront(nil) }
            panel.settling = false
        }
    }

    func build(_ all: [Device]) {
        let picker = Picker(all, hotkey: hotkey) { [weak self] in self?.choose($0) }
        panel = Panel(picker) { [weak self] in self?.hide() }
        // weak: they may arrive after the window has closed
        if all.contains(where: { $0.kind == .bluetooth }) { picker.reader = batteries { [weak picker] in picker?.batteries = $0 } }
    }

    func hide() {
        guard let panel else { return }
        self.panel = nil
        closed = .now
        panel.picker.stop()
        let hadFocus = panel.isKeyWindow
        panel.orderOut(nil)
        // gives the focus back to the app that had it; after a click elsewhere, the focus is already on its way there
        if hadFocus { NSApp.hide(nil) }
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
