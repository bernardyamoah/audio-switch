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
    // a headset is both an output and an input under one number
    var id: String { "\(side.rawValue) \(audio)" }
}

private let system = AudioObjectID(kAudioObjectSystemObject)

private func address(_ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}

private func number(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> UInt32 {
    var value: UInt32 = 0, size = UInt32(MemoryLayout<UInt32>.size), at = address(selector, scope)
    return AudioObjectGetPropertyData(object, &at, 0, nil, &size, &value) == noErr ? value : 0
}

private func mainVolume(_ device: AudioDeviceID) -> Int? {
    var value: Float32 = 0, size = UInt32(MemoryLayout<Float32>.size), at = address(kAudioHardwareServiceDeviceProperty_VirtualMainVolume, kAudioObjectPropertyScopeOutput)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &value) == noErr else { return nil }
    return Int((value * 100).rounded())
}

private func text(_ device: AudioDeviceID, _ selector: AudioObjectPropertySelector) -> String? {
    var value: Unmanaged<CFString>?, size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size), at = address(selector)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &value) == noErr, let value else { return nil }
    return value.takeRetainedValue() as String
}

private func kind(_ device: AudioDeviceID) -> Device.Kind {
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

    /// Calls back on the main queue each time the volume or mute changes, until the program ends.
    func onVolumeChange(_ changed: @escaping @MainActor () -> Void) {
        guard hasVolume else { return }
        for selector in [kAudioHardwareServiceDeviceProperty_VirtualMainVolume, kAudioDevicePropertyMute] {
            var at = address(selector, side.scope)
            AudioObjectAddPropertyListenerBlock(audio, &at, .main) { _, _ in MainActor.assumeIsolated(changed) }
        }
    }
}

/// Every device on one side, by name, with virtual ones such as BlackHole last.
func devices(_ side: Side) -> [Device] {
    var size: UInt32 = 0, at = address(kAudioHardwarePropertyDevices)
    guard AudioObjectGetPropertyDataSize(system, &at, 0, nil, &size) == noErr else { return [] }
    var all = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
    guard AudioObjectGetPropertyData(system, &at, 0, nil, &size, &all) == noErr else { return [] }
    let current = number(system, side.selector)
    return all.filter { device in
        var streams: UInt32 = 0, at = address(kAudioDevicePropertyStreams, side.scope)
        return AudioObjectGetPropertyDataSize(device, &at, 0, nil, &streams) == noErr && streams > 0
    }
    .map { audio in
        let kind = kind(audio)
        var device = Device(side: side, audio: audio, name: text(audio, kAudioObjectPropertyName) ?? "Unknown device", kind: kind, isCurrent: audio == current)
        device.readVolume()
        // its identifier is "AA-BB-CC-DD-EE-FF:output"
        if kind == .bluetooth { device.bluetooth = text(audio, kAudioDevicePropertyDeviceUID).map { $0.prefix(17).replacing("-", with: ":").uppercased() } }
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
    var audio = device.audio, at = address(device.side.selector)
    return AudioObjectSetPropertyData(system, &at, 0, nil, UInt32(MemoryLayout<AudioDeviceID>.size), &audio) == noErr
}

/// Battery percentages by Bluetooth address, for connected devices that report one. Takes about a third of a second.
func batteries() async -> [String: Int] {
    await Task.detached {
        let profiler = Process(), out = Pipe()
        profiler.executableURL = URL(filePath: "/usr/sbin/system_profiler")
        profiler.arguments = ["SPBluetoothDataType", "-json"]
        profiler.standardOutput = out
        guard (try? profiler.run()) != nil else { return [:] }
        return batteries(in: out.fileHandleForReading.readDataToEndOfFile())
    }.value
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
