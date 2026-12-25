import CoreAudio
import Foundation

// An app on its own speaker. macOS has no setting for it, so a process tap (macOS 14.2) takes the app's sound and
// silences it where it was, and a private device plays it on the chosen output. Nothing here exists or runs until the user has
// chosen a speaker for an app.

let routePrefix = "com.bernardyamoah.audio-switch.route."

struct SoundApp: Equatable {
    /// Its bundle identifier.
    let key: String
    var name: String
    /// Everything that can make sound for it, helpers included, and those that do now.
    var objects: Set<AudioObjectID> = [], playing: Set<AudioObjectID> = []
    /// Where macOS plays it by itself.
    var playsOn: Set<AudioDeviceID> = []
    /// The others are worth a row only while they play.
    var inDock = true
}

/// Calls remove their own echo by knowing what the speaker plays; taking the sound away breaks that.
private let callApps: Set = [
    "com.apple.FaceTime", "com.apple.mobilephone", "com.apple.InCallService", "us.zoom.xos", "com.microsoft.teams", "com.microsoft.teams2",
    "com.cisco.webexmeetingsapp", "com.cisco.webex.meetings", "com.webex.meetingmanager", "Cisco-Systems.Spark", "com.skype.skype",
    "com.tinyspeck.slackmacgap", "com.hnc.Discord", "com.hnc.DiscordPTB", "com.hnc.DiscordCanary", "net.whatsapp.WhatsApp", "ru.keepcoder.Telegram", "org.telegram.desktop",
    "org.whispersystems.signal-desktop", "com.viber.osx", "com.logmein.GoToMeeting", "com.ringcentral.glip",
]

// Safari's sound comes from a process of macOS itself, and only this undocumented call says it is Safari's. Without it, Safari is left out.
private let responsible = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_get_pid_responsible_for_pid").map { unsafeBitCast($0, to: (@convention(c) (pid_t) -> pid_t).self) }

private func list(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> [AudioObjectID] {
    var size: UInt32 = 0, at = address(selector, scope)
    guard AudioObjectGetPropertyDataSize(object, &at, 0, nil, &size) == noErr, size > 0 else { return [] }
    var all = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(object, &at, 0, nil, &size, &all) == noErr else { return [] }
    return Array(all.prefix(Int(size) / MemoryLayout<AudioObjectID>.size))
}

/// The outermost app a program file belongs to: a helper lives inside the app it helps.
func appBundle(of file: String) -> Bundle? {
    let parts = file.split(separator: "/")
    return parts.indices.lazy.filter { parts[$0].hasSuffix(".app") }
        .compactMap { Bundle(path: "/" + parts[...$0].joined(separator: "/")) }.first { $0.bundleIdentifier != nil }
}

/// The app behind a process. The undocumented call can give an error, or a process that has ended or is no app.
func owner(of pid: pid_t, responsible: ((pid_t) -> pid_t)? = responsible.map { call in { call($0) } }) -> Bundle? {
    [responsible?(pid) ?? pid, pid].lazy.filter { $0 > 0 }.compactMap { pid in
        var path = [UInt8](repeating: 0, count: 4 * Int(MAXPATHLEN))
        let length = proc_pidpath(pid, &path, UInt32(path.count))
        return length > 0 ? appBundle(of: String(decoding: path.prefix(Int(length)), as: UTF8.self)) : nil
    }.first
}

/// Every app that macOS has a sound client for, playing or not. Can take a while, so not on the main thread.
func soundApps() -> [String: SoundApp] {
    var found: [String: SoundApp] = [:]
    for object in list(system, kAudioHardwarePropertyProcessObjectList) {
        let pid = pid_t(bitPattern: number(object, kAudioProcessPropertyPID))
        guard pid > 0, pid != getpid() else { continue }
        guard let bundle = owner(of: pid), let key = bundle.bundleIdentifier, !callApps.contains(key), key != "com.apple.finder" else { continue }
        let playing = number(object, kAudioProcessPropertyIsRunningOutput) == 1
        let hidden = ["LSUIElement", "LSBackgroundOnly"].contains { (bundle.object(forInfoDictionaryKey: $0) as? NSObject).map { "\($0)" != "0" } ?? false }
        var app = found[key] ?? SoundApp(key: key, name: name(of: bundle), inDock: !hidden)
        app.objects.insert(object)
        if playing {
            app.playing.insert(object)
            app.playsOn.formUnion(list(object, kAudioProcessPropertyDevices, kAudioObjectPropertyScopeOutput))
        }
        found[key] = app
    }
    return found
}

private func name(of bundle: Bundle) -> String {
    let name = FileManager.default.displayName(atPath: bundle.bundlePath)
    // some names start with an unseen mark for the writing direction
    return (name.hasSuffix(".app") ? String(name.dropLast(4)) : name).trimmingCharacters(in: .controlCharacters)
}

/// An output that is connected now. A changed rate or layout makes it another one, because a route is built for one.
struct Speaker: Equatable {
    let audio: AudioDeviceID, uid: String, rate: Double, kind: Device.Kind
    var channels = 2, left: UInt32 = 0, right: UInt32 = 1
}

func speaker(_ uid: String) -> Speaker? {
    var audio: AudioDeviceID = 0, size = UInt32(MemoryLayout<AudioDeviceID>.size), at = address(kAudioHardwarePropertyTranslateUIDToDevice)
    let found = withExtendedLifetime(uid as CFString) { name in
        var name = Unmanaged.passUnretained(name)
        return AudioObjectGetPropertyData(system, &at, UInt32(MemoryLayout.size(ofValue: name)), &name, &size, &audio)
    }
    guard found == noErr, audio != 0,
          number(audio, kAudioDevicePropertyDeviceIsAlive) == 1 else { return nil }
    let (left, right) = stereo(audio)
    return Speaker(audio: audio, uid: uid, rate: rate(audio), kind: kind(audio), channels: channels(audio), left: left, right: right)
}

private func rate(_ device: AudioDeviceID) -> Double {
    var rate = 0.0, size = UInt32(MemoryLayout<Double>.size), at = address(kAudioDevicePropertyNominalSampleRate)
    return AudioObjectGetPropertyData(device, &at, 0, nil, &size, &rate) == noErr ? rate : 0
}

private func tapRate(_ tap: AudioObjectID) -> Double {
    var format = AudioStreamBasicDescription(), size = UInt32(MemoryLayout<AudioStreamBasicDescription>.size), at = address(kAudioTapPropertyFormat)
    return AudioObjectGetPropertyData(tap, &at, 0, nil, &size, &format) == noErr ? format.mSampleRate : 0
}

/// One app on its way to one output, as long as it exists.
@MainActor protocol Playing: AnyObject {
    /// When it began to run. Unset while macOS waits for the user's answer.
    var begun: Date? { get }
    var hearing: Hearing { get }
    /// The app's own sound now has another rate than the route was built for.
    var isStale: Bool { get }
    /// The app begins again after a pause, whose silence says nothing.
    func recount()
    /// Works at any time. A route that is still starting ends as soon as it can, and never silences the app.
    func stop()
}

enum RouteEvent { case failed, changed }

/// The real one. Everything is private to this process, so macOS removes it when the process ends, however it ends.
@available(macOS 14.2, *)
@MainActor final class Route: Playing {
    private(set) var begun: Date?
    private var tapped: (id: AudioObjectID, rate: Double)?
    private let parts: Parts
    var hearing: Hearing { parts.hearing }
    var isStale: Bool { tapped.map { tapRate($0.id) != $0.rate } ?? false }

    /// `plays` false leaves the app as it is and only listens for sound.
    init(_ app: SoundApp, to speaker: Speaker, plays: Bool, report: @escaping @MainActor (RouteEvent) -> Void) {
        parts = Parts(speaker, plays: plays, changed: { report(.changed) })
        // starting can take a second, and waits for the user when macOS asks for the permission; so nobody else is in this queue
        parts.queue.async { [parts, weak self] in
            let tapped = parts.start(app, speaker)
            DispatchQueue.main.async {
                guard let tapped else { return report(.failed) }
                self?.tapped = tapped
                self?.begun = .now
                report(.changed)
            }
        }
    }

    func recount() { parts.recount() }
    func stop() { parts.queue.async(group: Parts.stopping) { [parts] in parts.stop() } }

    /// Waits for every stop so far, but never long: macOS removes the rest when the process ends.
    static func finish() { _ = Parts.stopping.wait(timeout: .now() + 1) }
}

/// What a route has in macOS. Its variables are used on its queue only.
@available(macOS 14.2, *)
private final class Parts: @unchecked Sendable {
    static let stopping = DispatchGroup()
    let queue = DispatchQueue(label: "route", qos: .userInitiated)
    private let sound: OpaquePointer?, plays: Bool, changed: @MainActor () -> Void
    private var tap: AudioObjectID = 0, device: AudioObjectID = 0, proc: AudioDeviceIOProcID?
    private var tapUID: String?, deviceUID: String?
    var hearing: Hearing { sound.map(route_hearing) ?? route_nothing_yet }

    init(_ speaker: Speaker, plays: Bool, changed: @escaping @MainActor () -> Void) {
        (self.plays, self.changed) = (plays, changed)
        sound = route_new(speaker.rate, speaker.left, speaker.right, plays)
    }
    deinit { sound.map(route_free) }

    func start(_ app: SoundApp, _ speaker: Speaker) -> (AudioObjectID, Double)? {
        let wanted = CATapDescription(stereoMixdownOfProcesses: Array(app.objects))
        wanted.name = "Audio Switch"
        wanted.isPrivate = true
        // silent on its own speaker only while this really reads it, so if this hangs, the app is heard there again
        wanted.muteBehavior = plays ? .mutedWhenTapped : .unmuted
        guard sound != nil, AudioHardwareCreateProcessTap(wanted, &tap) == noErr else { return end() }
        tapUID = text(tap, kAudioTapPropertyUID)
        let fromVirtual = app.playsOn.contains { kind($0) == .virtual }
        let parts: [String: Any] = [
            kAudioAggregateDeviceNameKey: "Audio Switch",
            kAudioAggregateDeviceUIDKey: routePrefix + UUID().uuidString,
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false,
            kAudioAggregateDeviceMainSubDeviceKey: speaker.uid,
            kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: speaker.uid]],
            kAudioAggregateDeviceTapListKey: [[
                kAudioSubTapUIDKey: wanted.uuid.uuidString,
                // macOS matches the two clocks, except where that is known to crackle
                kAudioSubTapDriftCompensationKey: !fromVirtual && speaker.kind != .bluetooth,
            ]],
        ]
        guard AudioHardwareCreateAggregateDevice(parts as CFDictionary, &device) == noErr else { return end() }
        deviceUID = text(device, kAudioDevicePropertyDeviceUID)
        // it can take a moment to get its inputs: the output's own, if it has any, and then the tap
        let inputs = list(speaker.audio, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput).count + 1
        for _ in 0..<100 where list(device, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput).count < inputs { usleep(10_000) }
        var frames: UInt32 = 256, at = address(kAudioDevicePropertyBufferFrameSize)
        AudioObjectSetPropertyData(device, &at, 0, nil, 4, &frames)
        guard list(device, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput).count == inputs,
              AudioDeviceCreateIOProcID(device, route_play, sound.map(UnsafeMutableRawPointer.init), &proc) == noErr, let proc,
              useOnlyLastInput(of: inputs, proc), AudioDeviceStart(device, proc) == noErr else { return end() }
        // asleep until the sound thread wakes it; ends with the route
        Thread.detachNewThread { [self] in
            while let sound, route_wait(sound) { DispatchQueue.main.async { self.changed() } }
        }
        // gone with the tap itself
        var format = address(kAudioTapPropertyFormat)
        AudioObjectAddPropertyListener(tap, &format, soundChangedListener, nil)
        return (tap, tapRate(tap))
    }

    /// Without this, a headset's own microphone would start too, and macOS would ask for the microphone.
    private func useOnlyLastInput(of count: Int, _ proc: AudioDeviceIOProcID) -> Bool {
        guard count > 1 else { return true }
        let start = MemoryLayout<AudioHardwareIOProcStreamUsage>.offset(of: \.mStreamIsOn)!
        let usage = UnsafeMutableRawPointer.allocate(byteCount: start + count * 4, alignment: 8)
        defer { usage.deallocate() }
        usage.storeBytes(of: unsafeBitCast(proc, to: UnsafeMutableRawPointer.self), as: UnsafeMutableRawPointer.self)
        usage.storeBytes(of: UInt32(count), toByteOffset: start - 4, as: UInt32.self)
        for i in 0..<count { usage.storeBytes(of: i == count - 1 ? 1 : 0, toByteOffset: start + i * 4, as: UInt32.self) }
        var at = address(kAudioDevicePropertyIOProcStreamUsage, kAudioObjectPropertyScopeInput)
        return AudioObjectSetPropertyData(device, &at, 0, nil, UInt32(start + count * 4), usage) == noErr
    }

    func recount() { sound.map(route_recount) }

    private func end() -> (AudioObjectID, Double)? { stop(); return nil }

    /// The tap goes last: that gives the app its own speaker back. After a restart of macOS's sound service the numbers may
    /// belong to others, so only what still has this route's name is touched.
    func stop() {
        let isMine = device != 0 && text(device, kAudioDevicePropertyDeviceUID) == deviceUID
        if let proc {
            if isMine { AudioDeviceStop(device, proc); AudioDeviceDestroyIOProcID(device, proc) }
            // an old sound thread may still have `sound`, so these few bytes stay for good
            else { _ = Unmanaged.passRetained(self) }
        }
        if isMine { AudioHardwareDestroyAggregateDevice(device) }
        if tap != 0, text(tap, kAudioTapPropertyUID) == tapUID { AudioHardwareDestroyProcessTap(tap) }
        (proc, device, tap) = (nil, 0, 0)
        sound.map(route_end)
        // the sound thread may just be leaving
        queue.asyncAfter(deadline: .now() + 1) { [self] in _ = sound }
    }
}

/// How many channels an output has.
private func channels(_ device: AudioDeviceID) -> Int {
    var size: UInt32 = 0, at = address(kAudioDevicePropertyStreamConfiguration, kAudioObjectPropertyScopeOutput)
    guard AudioObjectGetPropertyDataSize(device, &at, 0, nil, &size) == noErr, size > 0 else { return 0 }
    let buffers = UnsafeMutableRawPointer.allocate(byteCount: Int(size), alignment: MemoryLayout<AudioBufferList>.alignment)
    defer { buffers.deallocate() }
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, buffers) == noErr else { return 0 }
    return UnsafeMutableAudioBufferListPointer(buffers.assumingMemoryBound(to: AudioBufferList.self)).reduce(0) { $0 + Int($1.mNumberChannels) }
}

/// The two channels, from 0, that an output with more of them uses for stereo.
private func stereo(_ device: AudioDeviceID) -> (UInt32, UInt32) {
    var pair: (UInt32, UInt32) = (1, 2), size: UInt32 = 8, at = address(kAudioDevicePropertyPreferredChannelsForStereo, kAudioObjectPropertyScopeOutput)
    guard AudioObjectGetPropertyData(device, &at, 0, nil, &size, &pair) == noErr, pair.0 > 0, pair.1 > 0 else { return (0, 1) }
    return (pair.0 - 1, pair.1 - 1)
}
