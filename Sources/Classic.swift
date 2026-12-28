import AppKit
import SwiftUI

// The design before the one in Picker.swift, for whoever prefers it. Only its look is here; everything else is shared.

/// Raycast's layout: search on top, grouped rows, one action in a bar below, over a blurred backdrop.
enum Classic {
    static let width = 640.0, search = 56.0, row = 40.0, header = 30.0, edge = 8.0, bar = 40.0, radius = 14.0, design = 96.0
    // see-through enough for the blur, solid enough to read on any wallpaper
    static let paper = color(0xf6f6f6, 0x171717), background = paper.opacity(0.86), foreground = color(0x121212, 0xf2f2f2), soft = color(0x5a5a5a, 0xa6a6a6)
    static let chosen = veil(0.07, 0.1), pill = veil(0.06, 0.08), line = veil(0.1, 0.1)

    @MainActor static func heading(_ title: String) -> some View {
        Text(title).font(.system(size: 12, weight: .medium)).foregroundStyle(soft).lineLimit(1).truncationMode(.middle)
            .padding(.horizontal, 10).frame(height: header).accessibilityAddTraits(.isHeader)
    }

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

struct Backdrop: NSViewRepresentable {
    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        (view.material, view.blendingMode, view.state) = (.popover, .behindWindow, .active)
        let side = 2 * Classic.radius + 1
        let mask = NSImage(size: NSSize(width: side, height: side), flipped: false) {
            NSBezierPath(roundedRect: $0, xRadius: Classic.radius, yRadius: Classic.radius).fill()
            return true
        }
        mask.capInsets = NSEdgeInsets(top: Classic.radius, left: Classic.radius, bottom: Classic.radius, right: Classic.radius)
        mask.resizingMode = .stretch
        view.maskImage = mask
        return view
    }
    func updateNSView(_ view: NSVisualEffectView, context: Context) {}
}

struct ClassicView: View {
    @Bindable var picker: Picker

    private var hint: String { picker.picking.map { _ in "Search speakers…" } ?? picker.place ?? "Search sound devices…" }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Classic.radius, style: .continuous)
        let sections = picker.sections
        VStack(spacing: 0) {
            TextField("", text: $picker.search, prompt: Text(hint).foregroundStyle(Classic.soft))
                .textFieldStyle(.plain).font(.system(size: 17)).padding(.horizontal, 18).frame(height: Classic.search)
                .accessibilityLabel(picker.picking.map { "Search speakers for \($0.name)" } ?? picker.place ?? "Search sound devices")
                .modifier(Titled(title: picker.settings == nil ? nil : "Settings", font: .system(size: 17), leading: 18))
            Rectangle().fill(Classic.line).frame(height: 1)
            if let settings = picker.settings {
                SettingsPage(settings: settings, isList: true).frame(maxHeight: .infinity)
            } else if let message = picker.message {
                VStack(spacing: 6) {
                    Text(message.title).font(.system(size: 14, weight: .medium)).multilineTextAlignment(.center)
                    Text(message.text).font(.system(size: 13)).foregroundStyle(Classic.soft).multilineTextAlignment(.center)
                }
                .padding(.horizontal, 60).frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityElement(children: .combine)
            } else if sections.isEmpty {
                Text(picker.search.isEmpty ? "No sound device was found." : "No \(picker.apps.isEmpty || picker.picking != nil ? "device" : "device or app") matches “\(picker.search)”")
                    .font(.system(size: 13)).foregroundStyle(Classic.soft).lineLimit(1).truncationMode(.middle)
                    .padding(.horizontal, 18).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { scroll in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(sections, id: \.title) { section in
                                Classic.heading(section.title)
                                ForEach(section.rows) { row($0) }
                            }
                        }
                        .padding(Classic.edge)
                    }
                    .scrollBounceBehavior(.basedOnSize)
                    .onChange(of: picker.highlighted, initial: true) { old, id in if old == id || !picker.isPointed { scroll.scrollTo(id) } }
                }
                // a new list, so it starts at the top
                .id(picker.picking?.app.key)
            }
            bar
        }
        .foregroundStyle(Classic.foreground)
        .background(Classic.background)
        .clipShape(shape)
        .background(Backdrop())
        .overlay(shape.strokeBorder(Classic.line))
    }

    // one width, so the numbers line up from row to row
    private func level(_ icon: Solar, _ text: String) -> some View {
        HStack(spacing: 5) {
            icon.view(15, line: 1.9)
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
                    picker.icon(row).view(15, line: 1.9).frame(width: 26, height: 26).background(Classic.pill, in: .rect(cornerRadius: 7, style: .continuous))
                }
                Text(row.name).font(.system(size: 14, weight: .medium)).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 12)
                HStack(spacing: 12) {
                    if picker.isInUse(row) { Text("In use").fixedSize() }
                    if case .app(let app) = row { Text(app.status).lineLimit(1).truncationMode(.middle).frame(maxWidth: Classic.width * 0.4, alignment: .trailing) }
                    if case .device(let device) = row {
                        if let battery = picker.battery(device) { level(.battery, "\(battery)%") }
                        if device.isMuted { level(.volume, "Muted") } else if let volume = device.volume { level(.volume, "\(volume)%") }
                    }
                }
                .font(.system(size: 13)).foregroundStyle(Classic.soft)
            }
            .padding(.horizontal, 10).frame(height: Classic.row)
            .background(row.id == picker.highlighted ? Classic.chosen : .clear, in: .rect(cornerRadius: 8, style: .continuous))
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
            Solar.speaker.view(15, line: 1.9).foregroundStyle(Classic.soft)
            if let problem = picker.problem {
                Text(problem).lineLimit(1).truncationMode(.middle)
            } else if let waiting = picker.waiting, picker.message == nil {
                Text("Waiting for sound from \(waiting)…").lineLimit(1).truncationMode(.middle)
            } else if picker.picking != nil || picker.settings != nil {
                Text("Esc goes back").foregroundStyle(Classic.soft).fixedSize()
            } else if picker.message != nil {
                Text("Esc closes").foregroundStyle(Classic.soft).fixedSize()
            } else if let shortcut = picker.shortcut {
                Text("\(shortcut.title) opens this").foregroundStyle(Classic.soft).fixedSize().accessibilityLabel("\(shortcut.spoken) opens this")
            } else {
                Text("Sound").foregroundStyle(Classic.soft)
            }
            Spacer()
            if picker.message?.leave != nil, let other = picker.message?.other {
                Button { picker.clickBack() } label: { Text(other).foregroundStyle(Classic.soft).padding(.horizontal, 8).frame(maxHeight: .infinity).contentShape(.rect) }.buttonStyle(.plain)
            }
            if let action = picker.action {
                Button { picker.click(nil) } label: {
                    HStack(spacing: 8) {
                        Text(action).fontWeight(.medium).lineLimit(1).truncationMode(.middle)
                        // Return does nothing on a button that may only be clicked
                        if picker.message?.onlyClick != true { Text("↩").frame(width: 22, height: 20).background(Classic.pill, in: .rect(cornerRadius: 5, style: .continuous)).accessibilityHidden(true) }
                    }
                    .frame(maxHeight: .infinity).contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
            if let settings = picker.settings {
                key("Back") { picker.clickBack() }.modifier(Focused(isOn: settings.focus == .back, radius: 7))
            } else if picker.place == nil {
                key("Settings", .gear) { picker.clickSettings() }.help("Settings (⌘,)").padding(.leading, 6)
            }
        }
        .font(.system(size: 12)).padding(.leading, 18).padding(.trailing, 10).frame(height: Classic.bar)
        .background(Classic.pill)
        .overlay(alignment: .top) { Rectangle().fill(Classic.line).frame(height: 1) }
    }

    private func key(_ title: String, _ icon: Solar? = nil, press: @escaping () -> Void) -> some View {
        Button(action: press) {
            HStack(spacing: 6) {
                icon?.view(14, line: 1.9)
                Text(title).fontWeight(.medium).fixedSize()
            }
            .foregroundStyle(Classic.soft).padding(.horizontal, 10).frame(height: 26).background(Classic.pill, in: .rect(cornerRadius: 7, style: .continuous))
            .padding(.vertical, 7).contentShape(.rect)
        }
        .buttonStyle(Press()).padding(.vertical, -7).accessibilityLabel(title)
    }
}

extension Picker {
    /// For every device and app, so the window keeps its size while you type; or for Settings.
    fileprivate var height: Double {
        if let settings {
            let apps = settings.apps.map { Classic.header + Double(max($0.count, 1)) * Classic.row } ?? 0
            return Classic.search + Classic.bar + 2 * Classic.edge + Classic.header + 3 * Classic.row + Classic.design + apps
        }
        let headers = Set(all.map(\.side)).count + (apps.isEmpty ? 0 : 1)
        return Classic.search + Classic.bar + 2 * Classic.edge + Double(max(all.count + apps.count, 1)) * Classic.row + Double(headers) * Classic.header
    }
}

final class ClassicPanel: Panel {
    private let tallest: Double

    init(_ picker: Picker, on screen: NSRect? = nil, done: @escaping () -> Void) {
        picker.isList = true
        let screen = screen ?? Spot.screenUnderMouse?.visibleFrame ?? .zero
        tallest = min(480, screen.height * 0.8)
        let height = min(picker.height + 1, tallest)
        super.init(picker, NSRect(x: screen.midX - Classic.width / 2, y: screen.maxY - screen.height * 0.2 - height, width: Classic.width, height: height),
                   ClassicView(picker: picker), at: .floating, done: done)
        hasShadow = true
        picker.resize = { [weak self] in self?.fit() }
    }

    /// The window grows downwards, so the devices stay where they are.
    override func show(_ apps: [AppRow]) {
        super.show(apps)
        fit()
    }
    private func fit() {
        let height = min(picker.height + 1, tallest)
        setFrame(NSRect(x: frame.minX, y: frame.maxY - height, width: frame.width, height: height), display: true)
    }
}
