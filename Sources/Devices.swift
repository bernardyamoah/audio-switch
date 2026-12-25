import AudioToolbox
import CoreAudio
import Foundation

enum Side: String, CaseIterable {
    case output, input
    var title: String { self == .output ? "Output" : "Input" }
    var selector: AudioObjectPropertySelector { self == .output ? kAudioHardwarePropertyDefaultOutputDevice : kAudioHardwarePropertyDefaultInputDevice }
    var scope: AudioObjectPropertyScope { self == .output ? kAudioObjectPropertyScopeOutput : kAudioObjectPropertyScopeInput }
}

struct Device: Identifiable, Equatable {
    enum Kind { case builtIn, bluetooth, virtual, other }
    let side: Side
    let audio: AudioDeviceID
    let name: String
    let kind: Kind
    let isCurrent: Bool
    /// In percent, for an output that has one.
    var volume: Int? = nil
    var isMuted = false
    /// The Bluetooth address, which finds its battery.
    var bluetooth: String? = nil
    /// Stays the same when it is unplugged and comes back.
    var uid = ""
    /// Made of several devices, such as a Multi-Output Device.
    var isCombined = false
    // a headset is both an output and an input under one number
    var id: String { "\(side.rawValue) \(audio)" }
}

let system = AudioObjectID(kAudioObjectSystemObject)

func address(_ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}

func number(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> UInt32 {
    var value: UInt32 = 0, size = UInt32(MemoryLayout<UInt32>.size), at = address(selector, scope)
    return AudioObjectGetPropertyData(object, &at, 0, nil, &size, &value) == noErr ? value : 0
}

private func mainVolume(_ device: AudioDeviceID) -> Int? {
    var value: Float32 = 0, size = UInt32(MemoryLayout<Float32>.size), at = address(kAudioHardwareServiceDeviceProperty_VirtualMainVolume, kAudioObjectPropertyScopeOutput)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &value) == noErr else { return nil }
    return Int((value * 100).rounded())
}

func text(_ device: AudioObjectID, _ selector: AudioObjectPropertySelector) -> String? {
    var value: Unmanaged<CFString>?, size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size), at = address(selector)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &value) == noErr, let value else { return nil }
    return value.takeRetainedValue() as String
}

func kind(_ device: AudioDeviceID) -> Device.Kind {
    switch number(device, kAudioDevicePropertyTransportType) {
    case kAudioDeviceTransportTypeBuiltIn: .builtIn
    case kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE: .bluetooth
    case kAudioDeviceTransportTypeVirtual, kAudioDeviceTransportTypeAggregate: .virtual
    default: .other
    }
}

extension Device {
    // a virtual device's volume says nothing about what is heard
    private var hasVolume: Bool { side == .output && kind != .virtual }

    mutating func readVolume() {
        if hasVolume { (volume, isMuted) = (mainVolume(audio), number(audio, kAudioDevicePropertyMute, side.scope) == 1) }
    }

    /// Starts or stops telling `volumeChanged` when this device's volume or mute changes.
    func followVolume(_ on: Bool) {
        guard hasVolume else { return }
        for selector in [kAudioHardwareServiceDeviceProperty_VirtualMainVolume, kAudioDevicePropertyMute] {
            var at = address(selector, side.scope)
            _ = on ? AudioObjectAddPropertyListener(audio, &at, listener, nil) : AudioObjectRemovePropertyListener(audio, &at, listener, nil)
        }
    }
}

/// Set while the window is open.
@MainActor var volumeChanged: ((AudioDeviceID) -> Void)?

// a plain function, because a Swift closure given to the block version is never really removed
private let listener: AudioObjectPropertyListenerProc = { audio, _, _, _ in
    DispatchQueue.main.async { volumeChanged?(audio) }
    return noErr
}

/// Every device on one side, by name, with virtual ones such as BlackHole last.
func devices(_ side: Side) -> [Device] {
    var size: UInt32 = 0, at = address(kAudioHardwarePropertyDevices)
    guard AudioObjectGetPropertyDataSize(system, &at, 0, nil, &size) == noErr else { return [] }
    var all = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
    guard AudioObjectGetPropertyData(system, &at, 0, nil, &size, &all) == noErr else { return [] }
    let current = number(system, side.selector)
    return all.filter { device in
        // the private ones that carry an app to its speaker
        if text(device, kAudioDevicePropertyDeviceUID)?.hasPrefix(routePrefix) == true { return false }
        var streams: UInt32 = 0, at = address(kAudioDevicePropertyStreams, side.scope)
        return AudioObjectGetPropertyDataSize(device, &at, 0, nil, &streams) == noErr && streams > 0
    }
    .map { audio in
        let kind = kind(audio)
        var device = Device(side: side, audio: audio, name: text(audio, kAudioObjectPropertyName) ?? "Unknown device", kind: kind, isCurrent: audio == current)
        device.uid = text(audio, kAudioDevicePropertyDeviceUID) ?? ""
        device.isCombined = number(audio, kAudioDevicePropertyTransportType) == kAudioDeviceTransportTypeAggregate
        device.readVolume()
        // its identifier is "AA-BB-CC-DD-EE-FF:output"
        if kind == .bluetooth { device.bluetooth = device.uid.prefix(17).replacing("-", with: ":").uppercased() }
        return device
    }
    .sorted { ($0.kind == .virtual ? 1 : 0, $0.name, $0.audio) < ($1.kind == .virtual ? 1 : 0, $1.name, $1.audio) }
}

/// The device most likely wanted: the next real one after the current, so opening the window and pressing Return switches.
func likely(_ devices: [Device]) -> Device? {
    let real = devices.filter { $0.kind != .virtual }
    guard let place = real.firstIndex(where: \.isCurrent) else { return real.first ?? devices.first }
    return real[(place + 1) % real.count]
}

func use(_ device: Device) -> Bool {
    // setting one that has just been unplugged does nothing, yet reports success
    guard number(device.audio, kAudioDevicePropertyDeviceIsAlive) == 1 else { return false }
    var audio = device.audio, at = address(device.side.selector)
    return AudioObjectSetPropertyData(system, &at, 0, nil, UInt32(MemoryLayout<AudioDeviceID>.size), &audio) == noErr
}

/// Finds battery percentages by Bluetooth address, for connected devices that report one. Takes about a third of a second.
/// Ending the returned program early gives none.
func batteries(from tool: String = "/usr/sbin/system_profiler", _ arguments: [String] = ["SPBluetoothDataType", "-json", "-timeout", "5"], then done: @escaping @MainActor ([String: Int]) -> Void) -> Process? {
    let program = Process(), out = Pipe()
    program.executableURL = URL(filePath: tool)
    program.arguments = arguments
    program.standardOutput = out
    guard (try? program.run()) != nil else { return nil }
    let report = out.fileHandleForReading
    DispatchQueue.global().async {
        let found = batteries(in: report.readDataToEndOfFile())
        DispatchQueue.main.async { done(found) }
    }
    return program
}

func batteries(in report: Data) -> [String: Int] {
    let root = try? JSONSerialization.jsonObject(with: report) as? [String: Any]
    var found: [String: Int] = [:]
    for part in root?["SPBluetoothDataType"] as? [[String: Any]] ?? [] {
        for device in (part["device_connected"] as? [[String: [String: Any]]] ?? []).flatMap(\.values) {
            func level(_ name: String) -> Int? { (device["device_batteryLevel" + name] as? String).flatMap { Int($0.filter(\.isNumber)) } }
            // of two earbuds, the one that runs out first
            guard let address = device["device_address"] as? String, let level = level("Main") ?? [level("Left"), level("Right")].compactMap(\.self).min() else { continue }
            found[address.uppercased()] = level
        }
    }
    return found
}
