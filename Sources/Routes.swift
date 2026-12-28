import AppKit
import CoreAudio

/// Set while any app has a speaker.
@MainActor private var soundChanged: ((_ restarted: Bool) -> Void)?

// plain functions, because a Swift closure given to the block version is never really removed
let soundChangedListener: AudioObjectPropertyListenerProc = { _, _, _, _ in
    DispatchQueue.main.async { soundChanged?(false) }
    return noErr
}
let restartedListener: AudioObjectPropertyListenerProc = { _, _, _, _ in
    DispatchQueue.main.async { soundChanged?(true) }
    return noErr
}

/// Remembers which app has which speaker, and keeps macOS in line with it. Each change macOS reports leads to one look at
/// everything and to `apply`, which starts and stops what differs. With no choice there is no listener, timer or route.
@MainActor final class Routes {
    struct Choice: Codable, Equatable {
        var speaker: String, name: String
        /// To show while it is away. Missing in choices saved by older versions.
        var speakerName: String?
    }
    struct Scene { var apps: [String: SoundApp] = [:], speakers: [String: Speaker] = [:] }
    struct Watch: Hashable { let object: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope }
    /// `later`: the choice is kept, but the app has made no sound yet. `silent`: it is undone.
    enum Outcome { case done, later, silent, failed }
    /// `waiting`: the app is on the Mac's own output until sound arrives here.
    enum State { case fine, waiting, failed }

    static func timer(_ seconds: Double, _ repeats: Bool, _ act: @escaping @MainActor () -> Void) -> Timer {
        let timer = Timer(timeInterval: seconds, repeats: repeats) { _ in MainActor.assumeIsolated(act) }
        // also while a message or a menu is open
        RunLoop.main.add(timer, forMode: .common)
        return timer
    }

    /// What it needs from outside, so that the self-check can replace all of it.
    struct World {
        var load: @MainActor () -> [String: Choice]
        var save: @MainActor ([String: Choice]) -> Void
        /// Whether this app has been allowed to listen. It counts for every version signed with the same certificate.
        var isAllowed: @MainActor () -> Bool
        var allowed: @MainActor () -> Void
        var route: @MainActor (SoundApp, Speaker, _ plays: Bool, _ report: @escaping @MainActor (RouteEvent) -> Void) -> any Playing
        var watch: @MainActor (Watch, Bool) -> Void
        var now: @MainActor () -> Date = { .now }
        var timer: @MainActor (Double, _ repeats: Bool, @escaping @MainActor () -> Void) -> Timer = Routes.timer
        /// Looks at every app and the given speakers, then calls back.
        var look: @MainActor (Set<String>, @escaping @MainActor (Scene) -> Void) -> Void
    }

    private struct Running {
        let number: Int, route: any Playing, app: SoundApp, speaker: Speaker, plays: Bool
        /// Set while the app pauses.
        var ending: Timer?
        /// The route that listened until now. It goes on until this one runs, so the speaker does not stop in between.
        var before: (any Playing)?
    }
    private struct Waiting { let key: String, before: Choice?, since: Date, isFirst: Bool, done: (Outcome) -> Void }

    private let world: World
    private(set) var choices: [String: Choice]
    private var running: [String: Running] = [:]
    private var started = 0
    private var watched: Set<Watch> = []
    private var waiting: Waiting?
    /// Sound has come through since the last silence, so the permission is there.
    private var proven = false
    /// Told after every change of a state.
    var onChange: () -> Void = {}
    private var failures: [String: Int] = [:], rebuilds: [String: Int] = [:], resting: Set<String> = []
    private var looking = false, again = false, timer: Timer?, wake: (any NSObjectProtocol)?

    init(_ world: World) {
        self.world = world
        choices = world.load()
        choicesChanged()
    }

    var isAllowed: Bool { proven || world.isAllowed() }

    // MARK: Choosing

    /// Follows the computer again.
    func clear(_ key: String) {
        set(key, nil)
        choicesChanged()
    }

    /// Keeps the names of the speakers that are here, for when they are away. What plays goes on.
    func remember(_ names: [String: String]) {
        let named = choices.mapValues { Choice(speaker: $0.speaker, name: $0.name, speakerName: names[$0.speaker] ?? $0.speakerName) }
        guard named != choices else { return }
        choices = named
        world.save(choices)
    }

    /// `done` tells when the app is heard on its speaker, or that it is not. An app that is quiet now is only remembered.
    func choose(_ app: SoundApp, name: String, _ speaker: String, speakerName: String? = nil, done: @escaping (Outcome) -> Void) {
        cancel()
        let before = choices[app.key]
        set(app.key, Choice(speaker: speaker, name: name, speakerName: speakerName))
        guard !app.playing.isEmpty else { choicesChanged(); return done(.done) }
        let isFirst = !isAllowed
        waiting = Waiting(key: app.key, before: before, since: world.now(), isFirst: isFirst, done: done)
        choicesChanged()
        settle()
    }

    /// Gives up waiting, and the choice with it.
    func cancel() { finish(nil) }

    /// The window closes. A choice that only waits for sound stays, one that waits for the permission does not.
    func leave() { if waiting?.isFirst == true { cancel() } else { waiting = nil } }

    private func finish(_ outcome: Outcome?) {
        guard let waiting else { return }
        self.waiting = nil
        if outcome != .done, outcome != .later {
            set(waiting.key, waiting.before)
            choicesChanged()
        }
        if let outcome { waiting.done(outcome) }
    }

    private func set(_ key: String, _ choice: Choice?) {
        choices[key] = choice
        forgive(key)
        drop(key)
        world.save(choices)
    }

    private func choicesChanged() {
        if choices.isEmpty {
            stop()
        } else {
            soundChanged = { [weak self] in if $0 { self?.startAgain() } else { self?.update() } }
            // a route can come back from sleep without sound
            if wake == nil {
                wake = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.startAgain() }
                }
            }
            update()
        }
    }

    /// Ends every route and listener. Each app is heard on its own speaker again.
    func stop() {
        running.keys.forEach(drop)
        watch([])
        soundChanged = nil
        wake.map(NSWorkspace.shared.notificationCenter.removeObserver)
        wake = nil
        settle()
    }

    /// After sleep, or when macOS's sound service has restarted and forgotten everything.
    private func startAgain() {
        running.keys.forEach(drop)
        watch([])
        choices.keys.forEach(forgive)
        update()
    }

    /// For the window: how an app's choice is doing.
    func state(_ key: String) -> State {
        if resting.contains(key) { return .failed }
        guard let one = running[key], one.ending == nil else { return .fine }
        return one.plays && one.route.hearing == route_sound ? .fine : .waiting
    }

    /// The window opens, perhaps because the user has just given the permission back. A route from before may stay silent.
    func retry() {
        for (key, one) in running where !one.plays && one.route.begun != nil && one.route.hearing != route_sound && waiting?.key != key {
            start(key, one.app, one.speaker, plays: false)
        }
    }

    // MARK: Keeping up

    func update() {
        guard !choices.isEmpty else { return }
        if looking { again = true; return }
        looking = true
        world.look(Set(choices.values.map(\.speaker))) { [weak self] scene in
            guard let self else { return }
            looking = false
            // something changed meanwhile, so what was seen may be old
            if again { again = false; update() } else { apply(scene) }
        }
    }

    func apply(_ scene: Scene) {
        guard !choices.isEmpty else { return }
        var wanted: Set = [
            Watch(object: system, selector: kAudioHardwarePropertyServiceRestarted, scope: kAudioObjectPropertyScopeGlobal),
            Watch(object: system, selector: kAudioHardwarePropertyProcessObjectList, scope: kAudioObjectPropertyScopeGlobal),
            Watch(object: system, selector: kAudioHardwarePropertyDevices, scope: kAudioObjectPropertyScopeGlobal),
        ]
        for (key, choice) in choices {
            let app = scene.apps[key], speaker = scene.speakers[choice.speaker]
            for object in app?.objects ?? [] {
                wanted.insert(Watch(object: object, selector: kAudioProcessPropertyIsRunningOutput, scope: kAudioObjectPropertyScopeGlobal))
                wanted.insert(Watch(object: object, selector: kAudioProcessPropertyDevices, scope: kAudioObjectPropertyScopeOutput))
            }
            if let speaker {
                wanted.insert(Watch(object: speaker.audio, selector: kAudioDevicePropertyNominalSampleRate, scope: kAudioObjectPropertyScopeGlobal))
                wanted.insert(Watch(object: speaker.audio, selector: kAudioDevicePropertyStreamConfiguration, scope: kAudioObjectPropertyScopeOutput))
                wanted.insert(Watch(object: speaker.audio, selector: kAudioDevicePropertyPreferredChannelsForStereo, scope: kAudioObjectPropertyScopeOutput))
            }
            keep(key, app, speaker)
        }
        // giving up the only choice has just ended everything
        guard !choices.isEmpty else { return }
        // what happened before a listener was there is seen by looking once more
        if watch(wanted) { update() }
        settle()
    }

    private func keep(_ key: String, _ app: SoundApp?, _ speaker: Speaker?) {
        // away or paused, and later back: a new chance for a route that would not start
        if speaker == nil || app?.playing.isEmpty != false { forgive(key) }
        guard let app, let speaker else {
            drop(key)
            return waiting?.key == key ? finish(.failed) : ()
        }
        if let now = running[key], now.route.isStale {
            // built for a rate that has changed; one that keeps changing is not worth it
            let isNew = now.route.begun.map { world.now().timeIntervalSince($0) < 2 } ?? true
            rebuilds[key] = isNew ? rebuilds[key, default: 0] + 1 : 0
            if rebuilds[key]! > 3 { return failed(key) }
        }
        if let now = running[key], now.speaker == speaker, !now.route.isStale, app.playing.isSubset(of: now.app.objects) {
            if !app.playing.isEmpty {
                if app.playsOn == [speaker.audio] {
                    drop(key)
                    return waiting?.key == key ? finish(.done) : ()
                }
                if let ending = now.ending {
                    ending.invalidate()
                    running[key]?.ending = nil
                    now.route.recount()
                }
            } else if now.ending == nil {
                // it played and nothing came: short sounds would be lost one by one, so the next route only listens
                if now.plays, now.route.begun != nil, now.route.hearing != route_sound {
                    doubt(key)
                    return drop(key)
                }
                // kept for a while, so a short pause does not start it anew
                running[key]?.ending = world.timer(30, false) { [weak self] in self?.drop(key) }
            }
            return
        }
        drop(key)
        guard !app.playing.isEmpty else { return }
        // already there by itself: the sound needs no help
        if app.playsOn == [speaker.audio] { return waiting?.key == key ? finish(.done) : () }
        // never without the user: macOS would ask out of the blue
        guard isAllowed || waiting?.key == key, !resting.contains(key) else { return }
        start(key, app, speaker, plays: proven)
    }

    /// With `plays` false, the app stays on its own speaker until sound has come through. Otherwise it would be silenced without the permission.
    private func start(_ key: String, _ app: SoundApp, _ speaker: Speaker, plays: Bool) {
        var before: (any Playing)?
        if plays, let old = running[key], !old.plays {
            old.ending?.invalidate()
            old.before?.stop()
            before = old.route
        } else {
            // first of all, because a start may take long and a route that plays silences the app
            drop(key)
        }
        started += 1
        let route = world.route(app, speaker, plays) { [weak self, started] event in
            // not for one that has been replaced meanwhile
            guard let self, running[key]?.number == started else { return }
            switch event {
            case .failed: failed(key)
            case .changed: settle()
            }
        }
        running[key] = Running(number: started, route: route, app: app, speaker: speaker, plays: plays, before: before)
    }

    private func drop(_ key: String) {
        guard let old = running.removeValue(forKey: key) else { return }
        old.ending?.invalidate()
        old.before?.stop()
        old.route.stop()
    }

    /// Nothing came where sound was due. The app may be quiet or the permission gone: the two look the same, so nobody may
    /// be silenced until sound comes again. Unless another app's does right now.
    private func doubt(_ key: String) {
        proven = running.contains { $0.key != key && $0.value.plays && $0.value.route.hearing == route_sound }
    }

    private func forgive(_ key: String) { (failures[key], rebuilds[key], _) = (nil, nil, resting.remove(key)) }

    private func failed(_ key: String) {
        // one that ran for a while failed for a new reason
        let lasted = running[key]?.route.begun.map { world.now().timeIntervalSince($0) > 10 } ?? false
        drop(key)
        if waiting?.key == key { return finish(.failed) }
        // an output that has just come back may need a moment
        let count = lasted ? 1 : failures[key, default: 0] + 1
        failures[key] = count
        resting.insert(key)
        onChange()
        guard count <= 3 else { return }
        _ = world.timer(Double(2 * count), false) { [weak self] in
            self?.resting.remove(key)
            self?.update()
        }
    }

    /// Follows what the routes hear. The sound thread calls for it on every change.
    func settle() {
        let now = world.now()
        for (key, one) in running where running[key]?.number == one.number {
            guard let begun = one.route.begun else { continue }
            if let before = one.before {
                before.stop()
                running[key]?.before = nil
            }
            let isFirst = waiting?.key == key && waiting?.isFirst == true
            switch one.route.hearing {
            case route_sound:
                if !proven {
                    proven = true
                    if !world.isAllowed() {
                        world.allowed()
                        // others may have waited for the permission
                        update()
                    }
                }
                if !one.plays { start(key, one.app, one.speaker, plays: true) } else if waiting?.key == key { finish(.done) }
            // a paused app loses nothing by being silenced, and comes back without a detour
            case route_silence where one.plays && one.ending == nil:
                doubt(key)
                start(key, one.app, one.speaker, plays: false)
            default:
                // what ran before the user said yes may stay silent
                if isFirst, now.timeIntervalSince(begun) > 4 { start(key, one.app, one.speaker, plays: false) }
            }
        }
        if let waiting, let outcome = overdue(waiting, now) { finish(outcome) }
        // only for as long as the window waits
        if waiting != nil {
            if timer == nil { timer = world.timer(0.5, true) { [weak self] in self?.settle() } }
        } else {
            timer?.invalidate()
            timer = nil
        }
        onChange()
    }

    /// The first time, macOS asks, and the user needs time to read. Later only a speaker that wakes slowly takes long.
    private func overdue(_ waiting: Waiting, _ now: Date) -> Outcome? {
        let route = running[waiting.key]?.route, waited = now.timeIntervalSince(waiting.since)
        let isStarting = route != nil && route?.begun == nil
        if waiting.isFirst { return waited > (isStarting ? 120 : 45) ? .silent : nil }
        if isStarting { return waited > 30 ? .failed : nil }
        return now.timeIntervalSince(max(waiting.since, route?.begun ?? waiting.since)) > 6 ? .later : nil
    }

    /// Whether anything new is watched.
    @discardableResult private func watch(_ wanted: Set<Watch>) -> Bool {
        let new = wanted.subtracting(watched)
        watched.subtracting(wanted).forEach { world.watch($0, false) }
        new.forEach { world.watch($0, true) }
        watched = wanted
        return !new.isEmpty
    }

    /// For the self-check: what exists now.
    var exists: (routes: Int, listeners: Int, timer: Bool) { (running.count, watched.count, timer != nil) }
}

@available(macOS 14.2, *)
@MainActor extension Routes.World {
    static var real: Self {
        let store = UserDefaults.standard
        return Self(
            load: { store.data(forKey: "speakers").flatMap { try? JSONDecoder().decode([String: Routes.Choice].self, from: $0) } ?? [:] },
            save: { choices in
                if choices.isEmpty { store.removeObject(forKey: "speakers") } else { store.set(try? JSONEncoder().encode(choices), forKey: "speakers") }
            },
            isAllowed: { signer != nil && store.data(forKey: "allowed") == signer },
            allowed: { store.set(signer, forKey: "allowed") },
            route: { Route($0, to: $1, plays: $2, report: $3) },
            watch: { watch, on in
                var at = address(watch.selector, watch.scope)
                let listener = watch.selector == kAudioHardwarePropertyServiceRestarted ? restartedListener : soundChangedListener
                _ = on ? AudioObjectAddPropertyListener(watch.object, &at, listener, nil) : AudioObjectRemovePropertyListener(watch.object, &at, listener, nil)
            },
            look: { wanted, done in
                DispatchQueue.global(qos: .userInitiated).async {
                    let speakers = wanted.compactMap(speaker)
                    let scene = Routes.Scene(apps: soundApps(), speakers: Dictionary(uniqueKeysWithValues: speakers.map { ($0.uid, $0) }))
                    DispatchQueue.main.async { done(scene) }
                }
            })
    }

    /// The rule by which macOS ties the permission to this app: its certificate, or this one build if it has none.
    private static let signer: Data? = {
        var code: SecCode?, file: SecStaticCode?, rule: SecRequirement?, data: CFData?
        guard SecCodeCopySelf([], &code) == errSecSuccess, let code, SecCodeCopyStaticCode(code, [], &file) == errSecSuccess, let file,
              SecCodeCopyDesignatedRequirement(file, [], &rule) == errSecSuccess, let rule,
              SecRequirementCopyData(rule, [], &data) == errSecSuccess else { return nil }
        return data as Data?
    }()
}
