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
    // a headset is both an output and an input under one number
    var id: String { "\(side.rawValue) \(audio)" }
}

private let system = AudioObjectID(kAudioObjectSystemObject)

private func address(_ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}

private func number(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector) -> UInt32 {
    var value: UInt32 = 0, size = UInt32(MemoryLayout<UInt32>.size), at = address(selector)
    return AudioObjectGetPropertyData(object, &at, 0, nil, &size, &value) == noErr ? value : 0
}

private func name(_ device: AudioDeviceID) -> String {
    var value: Unmanaged<CFString>?, size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size), at = address(kAudioObjectPropertyName)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &value) == noErr, let value else { return "Unknown device" }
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
    .map { Device(side: side, audio: $0, name: name($0), kind: kind($0), isCurrent: $0 == current) }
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
