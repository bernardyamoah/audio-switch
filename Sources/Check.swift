import AppKit
import Carbon.HIToolbox
import CoreAudio
import ServiceManagement

// The self-check for apps on their own speaker. It uses made-up apps and outputs: no tap, sound or permission.

/// Which channels get the sound, and that listening alone plays nothing.
@MainActor func checkRoute() {
    func play(_ route: OpaquePointer, inputs: [[Float]?], wide: UInt32, outputs: [UInt32]) -> [[Float]] {
        let frames = 1000
        let take = AudioBufferList.allocate(maximumBuffers: max(inputs.count, 1)), give = AudioBufferList.allocate(maximumBuffers: outputs.count)
        take.count = inputs.count
        for (i, input) in inputs.enumerated() {
            let data = input.map { samples in
                let data = UnsafeMutablePointer<Float>.allocate(capacity: frames * Int(wide))
                for f in 0..<frames * Int(wide) { data[f] = samples[f % Int(wide)] }
                return data
            }
            take[i] = AudioBuffer(mNumberChannels: wide, mDataByteSize: UInt32(frames * 4) * wide, mData: data)
        }
        for (i, channels) in outputs.enumerated() {
            let data = UnsafeMutablePointer<Float>.allocate(capacity: frames * Int(channels))
            data.initialize(repeating: 9, count: frames * Int(channels))
            give[i] = AudioBuffer(mNumberChannels: channels, mDataByteSize: UInt32(frames * 4) * channels, mData: data)
        }
        var time = AudioTimeStamp()
        _ = route_play(0, &time, take.unsafePointer, &time, give.unsafeMutablePointer, &time, UnsafeMutableRawPointer(route))
        // the last frame, after the fade
        let last = give.map { buffer in Array(UnsafeBufferPointer<Float>(buffer).suffix(Int(buffer.mNumberChannels))) }
        for buffer in Array(take) + Array(give) { buffer.mData?.deallocate() }
        free(take.unsafeMutablePointer)
        free(give.unsafeMutablePointer)
        return last
    }
    let stereo = route_new(48000, 0, 1, true)!, third = route_new(48000, 2, 3, true)!, ear = route_new(48000, 0, 1, false)!
    precondition(play(stereo, inputs: [[0.25, 0.75]], wide: 2, outputs: [2]) == [[0.25, 0.75]])
    precondition(play(stereo, inputs: [[0.5]], wide: 1, outputs: [2]) == [[0.5, 0.5]])
    precondition(play(stereo, inputs: [[0.25, 0.75]], wide: 2, outputs: [1]) == [[0.5]])
    // each channel in a buffer of its own; and the output's own input comes first and is switched off
    precondition(play(stereo, inputs: [nil, [0.25, 0.75]], wide: 2, outputs: [1, 1]) == [[0.25], [0.75]])
    precondition(play(third, inputs: [[0.25, 0.75]], wide: 2, outputs: [4]) == [[0, 0, 0.25, 0.75]])
    precondition(play(third, inputs: [[0.25, 0.75]], wide: 2, outputs: [2, 2]) == [[0, 0], [0.25, 0.75]])
    precondition(play(stereo, inputs: [nil], wide: 2, outputs: [2]) == [[0, 0]] && play(stereo, inputs: [], wide: 2, outputs: [2]) == [[0, 0]])
    // channels that the output no longer has
    precondition(play(third, inputs: [[0.25, 0.75]], wide: 2, outputs: [2]) == [[0.25, 0.75]] && play(third, inputs: [[0.25, 0.75]], wide: 2, outputs: [1, 1, 1]) == [[0.25], [0.75], [0]])
    precondition(play(ear, inputs: [[0, 0.1]], wide: 2, outputs: [2]) == [[0, 0]] && route_hearing(ear) == route_sound)

    // silence: 2 s before any sound, 5 s after it, also when nothing is delivered at all; sound ends it at once
    let quiet = route_new(48000, 0, 1, true)!
    func silence(_ thousands: Int, missing: Bool = false) { for _ in 0..<thousands { _ = play(quiet, inputs: [missing ? nil : [0, 0]], wide: 2, outputs: [2]) } }
    var news = 0
    // every change wakes the waiting thread once
    func expect(_ hearing: Hearing, changes: Int) {
        precondition(route_hearing(quiet) == hearing)
        news += changes
    }
    silence(95); expect(route_nothing_yet, changes: 0)
    silence(1); expect(route_silence, changes: 1)
    _ = play(quiet, inputs: [[0, 0.001]], wide: 2, outputs: [2]); expect(route_sound, changes: 1)
    silence(239); expect(route_sound, changes: 0)
    silence(1, missing: true); expect(route_silence, changes: 1)
    _ = play(quiet, inputs: [[0.5, 0]], wide: 2, outputs: [2]); expect(route_sound, changes: 1)
    silence(200)
    route_recount(quiet)
    silence(95); expect(route_nothing_yet, changes: 0)
    for _ in 0..<news { precondition(route_wait(quiet)) }
    route_end(quiet)
    precondition(!route_wait(quiet))
    route_free(quiet)
    [stereo, third, ear].forEach(route_free)
}

/// Stands in for macOS, on a made-up clock. Its routes run the real sound code of route.c. Reports, stops and looks come
/// at once, or with `isSlow` up to a second later and in any order.
@MainActor final class FakeWorld {
    final class FakeRoute: Playing {
        let world: FakeWorld, app: SoundApp, speaker: Speaker, plays: Bool, report: @MainActor (RouteEvent) -> Void
        private(set) var begun: Date?
        var isStale = false, stops = 0, hangs: Bool
        /// It takes the app's sound now, and if it plays, silences the app elsewhere.
        private(set) var runs = false
        private var told = route_nothing_yet
        nonisolated(unsafe) private let sound = route_new(100, 0, 1, true)!

        init(_ world: FakeWorld, _ app: SoundApp, _ speaker: Speaker, _ plays: Bool, _ report: @escaping @MainActor (RouteEvent) -> Void) {
            (self.world, self.app, self.speaker, self.plays, self.report) = (world, app, speaker, plays, report)
            hangs = world.hanging.contains(app.key)
            if !hangs { world.later { self.begin() } }
        }
        deinit { route_free(sound) }

        /// A start that hangs goes on when it is let go. The real one stops right after, if it was told to meanwhile.
        func begin() {
            hangs = false
            guard stops == 0, begun == nil else { return }
            (begun, runs) = (world.date, true)
            report(.changed)
        }
        var hearing: Hearing { route_hearing(sound) }
        func recount() { route_recount(sound) }
        func stop() {
            stops += 1
            world.later { self.runs = false }
        }
        /// Half a second in the sound thread.
        func hear(_ sounds: Bool) {
            guard runs else { return }
            var samples = [Float](repeating: sounds ? 0.5 : 0, count: 100), out = samples, time = AudioTimeStamp()
            samples.withUnsafeMutableBytes { samples in
                out.withUnsafeMutableBytes { out in
                    var take = AudioBufferList(mNumberBuffers: 1, mBuffers: AudioBuffer(mNumberChannels: 2, mDataByteSize: 400, mData: samples.baseAddress))
                    var give = AudioBufferList(mNumberBuffers: 1, mBuffers: AudioBuffer(mNumberChannels: 2, mDataByteSize: 400, mData: out.baseAddress))
                    _ = route_play(0, &time, &take, &time, &give, &time, UnsafeMutableRawPointer(sound))
                }
            }
            if hearing != told {
                told = hearing
                world.later { self.report(.changed) }
            }
        }
    }
    var scene = Routes.Scene(), permitted = true, allowed = false, saved: [String: Routes.Choice] = [:]
    var made: [FakeRoute] = [], watched: Set<Routes.Watch> = [], looks = 0
    /// Not told to stop yet.
    var live: [FakeRoute] { made.filter { $0.stops == 0 } }
    /// `quiet` apps hold their sound open and play nothing. For `hanging` ones, no start comes to its end.
    var quiet: Set<String> = [], hanging: Set<String> = [], isSlow = false
    /// Gets the notifications, and only those it watches.
    weak var routes: Routes?
    private(set) var clock = 0.0
    private var events: [(at: Double, act: @MainActor () -> Void)] = [], timers: [(at: Double, timer: Timer)] = []
    /// For how long each app's sound has now been heard nowhere, and twice.
    private var lost: [String: Double] = [:], doubled: [String: Double] = [:]
    var date: Date { Date(timeIntervalSinceReferenceDate: clock) }

    func later(_ act: @escaping @MainActor () -> Void) { events.append((clock + (isSlow ? Double.random(in: 0...1) : 0), act)) }
    func isHeard(_ key: String) -> Bool { !(scene.apps[key]?.playing.isEmpty ?? true) && !quiet.contains(key) }

    var world: Routes.World {
        .init(load: { self.saved }, save: { self.saved = $0 }, isAllowed: { self.allowed }, allowed: { self.allowed = true },
              route: { self.made.append(FakeRoute(self, $0, $1, $2, $3)); return self.made.last! },
              watch: { if $1 { precondition(self.watched.insert($0).inserted) } else { precondition(self.watched.remove($0) != nil) } },
              now: { self.date },
              timer: { seconds, repeats, act in
                  let timer = Timer(timeInterval: seconds, repeats: repeats) { _ in MainActor.assumeIsolated(act) }
                  self.timers.append((self.clock + seconds, timer))
                  return timer
              },
              look: { wanted, done in
                  self.looks += 1
                  let seen = Routes.Scene(apps: self.scene.apps, speakers: self.scene.speakers.filter { wanted.contains($0.key) })
                  if self.isSlow { self.later { done(seen) } } else { done(seen) }
              })
    }
    func play(_ key: String, _ objects: Set<AudioObjectID>, playing: Bool = true, on speaker: AudioDeviceID = 1) {
        let old = scene.apps[key]
        scene.apps[key] = SoundApp(key: key, name: key, objects: objects, playing: playing ? objects : [], playsOn: playing ? [speaker] : [])
        if old?.objects != objects { notify(system, kAudioHardwarePropertyProcessObjectList) }
        for object in objects where old?.playing.contains(object) != playing { notify(object, kAudioProcessPropertyIsRunningOutput) }
        for object in objects where old?.playsOn != scene.apps[key]?.playsOn { notify(object, kAudioProcessPropertyDevices) }
    }
    func end(_ key: String) {
        scene.apps[key] = nil
        notify(system, kAudioHardwarePropertyProcessObjectList)
    }
    func plug(_ audio: AudioDeviceID, rate: Double = 48000, channels: Int = 2) {
        let old = scene.speakers["\(audio)"]
        scene.speakers["\(audio)"] = Speaker(audio: audio, uid: "\(audio)", rate: rate, kind: .other, channels: channels)
        if old == nil { notify(system, kAudioHardwarePropertyDevices) }
        if old?.rate != rate { notify(audio, kAudioDevicePropertyNominalSampleRate) }
        if old?.channels != channels { notify(audio, kAudioDevicePropertyStreamConfiguration) }
    }
    func unplug(_ audio: AudioDeviceID) {
        scene.speakers["\(audio)"] = nil
        notify(system, kAudioHardwarePropertyDevices)
    }
    private func notify(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector) {
        if watched.contains(where: { $0.object == object && $0.selector == selector }) { later { self.routes?.update() } }
    }

    /// Time passes in steps of half a second, one at least.
    func pass(_ seconds: Double) {
        for _ in 0...Int(seconds * 2) {
            catchUp()
            for one in made { one.hear(permitted && isHeard(one.app.key) && !scene.apps[one.app.key]!.playing.isDisjoint(with: one.app.objects)) }
            catchUp()
            for key in scene.apps.keys {
                let silencing = made.filter { $0.runs && $0.plays && $0.app.key == key && !scene.apps[key]!.playing.isDisjoint(with: $0.app.objects) }
                let heard = silencing.filter { permitted && scene.speakers[$0.speaker.uid] != nil }.count
                lost[key] = isHeard(key) && !silencing.isEmpty && heard == 0 ? lost[key, default: 0] + 0.5 : 0
                doubled[key] = isHeard(key) && heard > 1 ? doubled[key, default: 0] + 0.5 : 0
                // 5 s of silence, and three things that each may come a second late
                precondition(lost[key]! <= 8.5 && doubled[key]! <= 1.5, "\(key): heard nowhere for \(lost[key]!) s, twice for \(doubled[key]!) s")
            }
            made.removeAll { $0.stops > 0 && !$0.runs && !$0.hangs }
            clock += 0.5
        }
    }
    /// Everything that is due by now, also what that leads to.
    private func catchUp() {
        while true {
            timers.removeAll { !$0.timer.isValid }
            if let place = events.indices.filter({ events[$0].at <= clock }).min(by: { events[$0].at < events[$1].at }) {
                events.remove(at: place).act()
            } else if let place = timers.firstIndex(where: { $0.at <= clock }) {
                timers[place].at += max(timers[place].timer.timeInterval, 0.5)
                timers[place].timer.fire()
            } else { return }
        }
    }
}

@MainActor func checkRoutes() {
    precondition(appBundle(of: "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder")?.bundleIdentifier == "com.apple.finder" && appBundle(of: "/usr/bin/true") == nil)
    // the undocumented call gives an error, nothing, or a process that is no app: the process itself decides
    if let finder = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder").first?.processIdentifier {
        for answer: pid_t in [-1, 0, 1, .max, finder] { precondition(owner(of: finder) { _ in answer }?.bundleIdentifier == "com.apple.finder") }
        precondition(owner(of: getpid()) { _ in finder }?.bundleIdentifier == "com.apple.finder" && owner(of: finder, responsible: nil) != nil)
    }

    // no choice: nothing exists and nobody looks
    var fake = FakeWorld()
    var routes = Routes(fake.world)
    routes.update()
    precondition(routes.exists == (0, 0, false) && fake.looks == 0)

    func settle(_ seconds: Double = 2) { fake.pass(seconds) }
    var outcome: Routes.Outcome?
    func choose(_ key: String, _ speaker: String) {
        outcome = nil
        routes.choose(fake.scene.apps[key]!, name: key, speaker) { outcome = $0 }
    }

    // the first choice only listens until sound comes, then takes over
    [1, 2, 3].forEach { fake.plug($0) }
    fake.play("music", [10, 11])
    choose("music", "2")
    precondition(fake.live.count == 1 && !fake.live[0].plays && outcome == nil && !fake.allowed)
    settle()
    precondition(fake.live.count == 1 && fake.live[0].plays && fake.allowed)
    precondition(outcome == .done && routes.exists == (1, fake.watched.count, false) && fake.saved["music"]?.speaker == "2")

    // unplugged: the app is let go at once; back again: the choice resumes
    fake.scene.speakers["2"] = nil
    routes.update()
    precondition(fake.live.isEmpty && routes.choices["music"] != nil)
    fake.plug(2)
    routes.update()
    precondition(fake.live.count == 1 && fake.live[0].plays)
    settle()

    // another rate, a helper that was not there, or a tap of another rate: a new route, and never two
    fake.plug(2, rate: 44100)
    routes.update()
    precondition(fake.live.count == 1 && fake.live[0].speaker.rate == 44100)
    fake.play("music", [12])
    routes.update()
    precondition(fake.live.count == 1 && fake.live[0].app.objects == [12])
    fake.live[0].isStale = true
    routes.update()
    precondition(fake.live.count == 1 && !fake.live[0].isStale)

    fake.plug(2, channels: 6)
    routes.update()
    precondition(fake.live.count == 1 && fake.live[0].speaker.channels == 6)
    // a rate that never settles is given up, and the window says so; a new start of the app is a new chance
    settle(0)
    for _ in 0..<4 {
        fake.live.first?.isStale = true
        routes.update()
    }
    precondition(fake.live.isEmpty && routes.state("music") == .failed)
    fake.play("music", [12], playing: false)
    routes.update()
    fake.play("music", [12])
    routes.update()
    settle()
    precondition(fake.live.count == 1 && routes.state("music") == .fine)

    // a second app; the first follows the computer again; an app that plays there already needs no help
    fake.play("game", [20])
    choose("game", "3")
    settle()
    precondition(fake.live.count == 2 && outcome == .done)
    fake.play("music", [12], on: 2)
    routes.update()
    precondition(fake.live.map(\.app.key) == ["game"])
    fake.play("music", [12], on: 1)
    routes.update()
    precondition(fake.live.count == 2)
    routes.clear("music")
    precondition(fake.live.map(\.app.key) == ["game"] && fake.saved.keys.sorted() == ["game"])

    // a pause keeps the route for a while, the end of the app does not
    fake.play("game", [20], playing: false)
    routes.update()
    precondition(fake.live.count == 1)
    fake.scene.apps["game"] = nil
    routes.update()
    precondition(fake.live.isEmpty)

    // only silence: the app gets its own speaker back while this listens on
    fake.permitted = false
    fake.play("game", [21])
    routes.update()
    precondition(fake.live.count == 1 && fake.live[0].plays)
    settle(3)
    precondition(fake.live.count == 1 && !fake.live[0].plays && routes.state("game") == .waiting)
    fake.permitted = true
    settle()
    precondition(fake.live.count == 1 && fake.live[0].plays && routes.state("game") == .fine)

    // the permission is taken away in the middle of the music: not silent for longer than 5 s, and nothing starts muted after that
    fake.permitted = false
    settle(4)
    precondition(fake.live[0].plays)
    settle(2)
    precondition(fake.live.count == 1 && !fake.live[0].plays && routes.state("game") == .waiting)
    let before = fake.made.count
    fake.play("other", [40])
    fake.saved["other"] = nil
    routes.choose(fake.scene.apps["other"]!, name: "other", "3") { _ in }
    precondition(fake.made.count == before + 1 && !fake.made[before].plays)
    routes.cancel()
    // the window opens after it was given back
    fake.permitted = true
    routes.retry()
    settle()
    precondition(fake.live.map(\.app.key) == ["game"] && fake.live[0].plays)

    // quiet for a while: it only listens, and takes over again with the next sound; the new route starts before the old one ends
    fake.quiet = ["game"]
    settle(6)
    precondition(!fake.live[0].plays)
    fake.quiet = []
    settle()
    precondition(fake.live.count == 1 && fake.live[0].plays)
    // a pause is no silence: the same route goes on, and its count starts anew
    let same = fake.live[0]
    fake.play("game", [21], playing: false)
    routes.update()
    settle(20)
    precondition(fake.live.first === same)
    fake.quiet = ["game"]
    fake.play("game", [21])
    routes.update()
    settle(1)
    fake.quiet = []
    settle()
    precondition(fake.live.first === same && routes.state("game") == .fine)

    // macOS's sound service restarts, but the news that the devices changed comes first: also the route made in between ends
    fake.plug(3, rate: 44100)
    routes.update()
    let newer = fake.live[0]
    precondition(newer !== same && same.stops == 1)
    var nothing = address(kAudioHardwarePropertyServiceRestarted)
    _ = restartedListener(system, 1, &nothing, nil)
    let limit = Date(timeIntervalSinceNow: 5)
    while same.stops == 0 || newer.stops == 0, limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
    settle()
    precondition(same.stops == 1 && newer.stops == 1 && fake.live.count == 1 && fake.live[0].plays && fake.made.count == 1)

    // choosing for an app that holds its sound open: kept
    fake.quiet = ["late"]
    fake.play("late", [30])
    choose("late", "3")
    settle(8)
    precondition(outcome == .later && routes.choices["late"] != nil && routes.state("late") == .waiting && !routes.exists.timer)
    fake.quiet = []
    settle()
    precondition(routes.state("late") == .fine)
    // the Mac's own output becomes the chosen one during the wait
    fake.quiet = ["late"]
    choose("late", "2")
    fake.play("late", [30], on: 2)
    routes.update()
    precondition(outcome == .done && !fake.live.contains { $0.app.key == "late" })
    routes.clear("late")
    fake.quiet = []

    // closing the window keeps a choice that only waits for sound
    fake.quiet = ["late"]
    fake.play("late", [30])
    choose("late", "3")
    routes.leave()
    settle(60)
    precondition(outcome == nil && routes.choices["late"] != nil)
    routes.clear("late")
    settle()

    // failing starts are tried again a few times, not for ever
    let failing = fake.live.first { $0.app.key == "game" }!, count = fake.made.count
    failing.report(.failed)
    routes.update()
    precondition(fake.live.isEmpty && fake.made.count == count && routes.state("game") == .failed)
    // its speaker goes and comes back: a new chance
    fake.scene.speakers["3"] = nil
    routes.update()
    fake.plug(3)
    routes.update()
    precondition(fake.live.count == 1 && routes.state("game") != .failed)
    routes.clear("game")
    precondition(routes.exists == (0, 0, false) && fake.watched.isEmpty && fake.saved.isEmpty)

    // permission refused: the choice is undone and the app was never silenced
    fake = FakeWorld()
    routes = Routes(fake.world)
    (fake.permitted, fake.allowed) = (false, false)
    [1, 2].forEach { fake.plug($0) }
    fake.play("music", [10])
    choose("music", "2")
    settle(5)
    precondition(outcome == nil && fake.live.count == 1)
    settle(60)
    precondition(outcome == .silent && fake.live.isEmpty && !fake.made.contains(where: \.plays) && fake.saved.isEmpty && fake.watched.isEmpty)
    // an output that fails says so
    choose("music", "2")
    fake.live[0].report(.failed)
    precondition(outcome == .failed && fake.live.isEmpty && fake.saved.isEmpty)

    // after an update, remembered choices wait for the user and ask nothing
    fake.saved = ["music": .init(speaker: "2", name: "music")]
    routes = Routes(fake.world)
    precondition(fake.live.isEmpty && !routes.isAllowed)
    routes.stop()
    fake.allowed = true
    routes = Routes(fake.world)
    precondition(fake.live.count == 1 && !fake.live[0].plays)
    routes.stop()

    // a start that hangs, such as one that waits for macOS's question, keeps nobody silenced and stops nobody else
    fake = FakeWorld()
    routes = Routes(fake.world)
    [1, 2, 3].forEach { fake.plug($0) }
    fake.play("music", [10])
    choose("music", "2")
    settle()
    fake.play("game", [20])
    choose("game", "3")
    settle()
    fake.hanging = ["music"]
    fake.permitted = false
    settle(6)
    precondition(fake.live.first { $0.app.key == "music" }?.hangs == true && !fake.made.contains { $0.plays && $0.runs })
    fake.permitted = true
    settle(4)
    precondition(routes.state("game") == .fine && routes.state("music") == .waiting)
    fake.unplug(3)
    routes.update()
    settle(0)
    precondition(!fake.made.contains(where: \.runs))
    let hung = fake.made.first(where: \.hangs)!
    routes.clear("music")
    hung.begin()
    settle(0)
    precondition(!hung.runs && routes.state("music") == .fine)
    // a speaker that needs long to wake is no quiet app; one that never wakes has failed
    choose("music", "2")
    settle(20)
    precondition(outcome == nil)
    fake.live[0].begin()
    settle()
    fake.hanging = []
    settle()
    precondition(outcome != .later)
    fake.made.filter(\.hangs).forEach { $0.begin() }
    settle()
    precondition(outcome == .done && routes.state("music") == .fine)
    fake.hanging = ["music"]
    fake.plug(3)
    choose("music", "3")
    settle(32)
    precondition(outcome == .failed && routes.choices["music"]?.speaker == "2")
    routes.stop()

    // the permission goes while nothing plays: of many short sounds, the first may be lost, no later one
    for pause in [10.0, 40] {
        fake = FakeWorld()
        routes = Routes(fake.world)
        fake.routes = routes
        [1, 2].forEach { fake.plug($0) }
        fake.play("alert", [10])
        choose("alert", "2")
        settle()
        // it resumes on the same route, without a detour, and the silence of the pause does not count
        fake.play("alert", [10], playing: false)
        settle(pause)
        let made = fake.live.first
        fake.play("alert", [10])
        settle(0)
        precondition(fake.live.count == 1 && fake.live[0].plays && (pause > 30 || fake.live[0] === made))
        settle()
        precondition(routes.state("alert") == .fine)
        fake.play("alert", [10], playing: false)
        settle(pause)
        fake.permitted = false
        for sound in 0..<5 {
            fake.play("alert", [10])
            settle(1)
            precondition(sound == 0 || !fake.made.contains(where: \.plays), "sound \(sound)")
            fake.play("alert", [10], playing: false)
            settle(pause)
        }
        routes.stop()
    }

    // a build whose fingerprint cannot be read never counts as allowed; that must not go round in circles
    fake = FakeWorld()
    var unreadable = fake.world
    unreadable.isAllowed = { false }
    routes = Routes(unreadable)
    [1, 2].forEach { fake.plug($0) }
    fake.play("music", [10])
    choose("music", "2")
    settle(4)
    precondition(outcome == .done && fake.looks < 10)
    routes.stop()

    // the app begins to play while a look is under way: what that look saw is old, so there is another one
    fake = FakeWorld()
    var answers: [() -> Void] = []
    var slow = fake.world
    let look = slow.look
    slow.look = { wanted, done in look(wanted) { scene in answers.append { done(scene) } } }
    [1, 2].forEach { fake.plug($0) }
    fake.play("music", [10], playing: false)
    (fake.allowed, fake.saved) = (true, ["music": .init(speaker: "2", name: "music")])
    routes = Routes(slow)
    // the listeners are there after the first look, and lead to a second one
    answers.removeFirst()()
    precondition(answers.count == 1)
    fake.play("music", [10])
    routes.update()
    while !answers.isEmpty { answers.removeFirst()() }
    precondition(fake.live.count == 1)
    routes.stop()

    // whatever happens, in any order, late or never: the clock above stops at any app that is heard nowhere or twice.
    // Once it is calm, there is one route for an app at most, and what should be on its speaker is there.
    var dice = SystemRandomNumberGenerator()
    fake = FakeWorld()
    routes = Routes(fake.world)
    (fake.routes, fake.isSlow) = (routes, true)
    let keys = ["a", "b", "c"]
    for step in 0..<8000 {
        let place = Int.random(in: 0...2, using: &dice), key = keys[place], speaker = AudioDeviceID.random(in: 1...3, using: &dice)
        // helpers come and go, but no two apps share one
        let helper = AudioObjectID(10 * (place + 1) + Int.random(in: 0...2, using: &dice)), old = fake.scene.apps[key]
        switch Int.random(in: 0..<16, using: &dice) {
        case 0: fake.play(key, [helper], playing: Bool.random(using: &dice), on: speaker)
        case 1, 2, 3: if let old { fake.play(key, old.objects, playing: old.playing.isEmpty, on: old.playsOn.first ?? speaker) }
        case 4: fake.end(key)
        case 5, 6: fake.plug(speaker, rate: Bool.random(using: &dice) ? 48000 : 44100, channels: Bool.random(using: &dice) ? 2 : 6)
        case 7: fake.unplug(speaker)
        case 8: if old != nil { choose(key, "\(speaker)") }
        case 9: routes.clear(key)
        case 10: fake.permitted.toggle()
        case 11: if let one = fake.live.randomElement(using: &dice) { fake.later { one.report(.failed) } }
        case 12: if fake.quiet.remove(key) == nil { fake.quiet.insert(key) }
        case 13: if fake.hanging.remove(key) == nil { fake.hanging.insert(key) }
        case 14: fake.made.filter(\.hangs).randomElement(using: &dice)?.begin()
        default: Bool.random(using: &dice) ? routes.cancel() : routes.leave()
        }
        guard Int.random(in: 0..<5, using: &dice) == 0 else {
            fake.pass(Double.random(in: 0...3, using: &dice))
            continue
        }
        fake.pass(16)
        for one in fake.live {
            precondition(fake.scene.speakers[one.speaker.uid] == one.speaker && routes.choices[one.app.key]?.speaker == one.speaker.uid, "step \(step)")
        }
        for (key, choice) in routes.choices {
            guard fake.permitted, fake.allowed, fake.isHeard(key), !fake.made.contains(where: { $0.hangs && $0.app.key == key }), let app = fake.scene.apps[key],
                  let speaker = fake.scene.speakers[choice.speaker], app.playsOn != [speaker.audio], routes.state(key) != .failed else { continue }
            precondition(fake.live.contains { $0.app.key == key && $0.plays } && routes.state(key) == .fine, "step \(step)")
        }
        let calm = fake.live.filter { !$0.hangs }
        precondition(Set(calm.map(\.app.key)).count == calm.count && fake.made.allSatisfy { $0.stops <= 1 }, "step \(step)")
        if routes.choices.isEmpty { precondition(fake.watched.isEmpty && fake.live.isEmpty, "step \(step)") }
    }
    routes.stop()
    precondition(fake.live.isEmpty && fake.watched.isEmpty)
}

/// The icon says what a device is, not how it is connected.
@MainActor func checkIcons() {
    let headphones = kAudioStreamTerminalTypeHeadphones, speaker = kAudioStreamTerminalTypeSpeaker, screen = kAudioStreamTerminalTypeHDMI
    // the Mac's own speakers ("ispk"), and its headphone socket on newer and on older Macs ("hdpn", or "espk" for speakers in it)
    precondition(!isHeadphones(.builtIn, source: 0x6973_706B, ends: [0x0301]) && isHeadphones(.builtIn, source: 0, ends: [0x0302]))
    precondition(isHeadphones(.builtIn, source: 0x6864_706E, ends: [0x0301]) && !isHeadphones(.builtIn, source: 0x6573_706B, ends: [0x0302]))
    // USB headphones and headsets; speakers, a screen, and one that says nothing
    for end in [headphones, 0x0302, 0x0402] { precondition(isHeadphones(.other, source: 0, ends: [end])) }
    for ends in [[speaker], [0x0301], [screen], [0], []] { precondition(!isHeadphones(.other, source: 0, ends: ends)) }
    // over Bluetooth, one that says nothing is worn
    for ends in [[headphones], [0], []] { precondition(isHeadphones(.bluetooth, source: 0, ends: ends)) }
    precondition(!isHeadphones(.bluetooth, source: 0, ends: [speaker]))

    // the report comes later, and turns only the output it names into a speaker
    let worn = Device(side: .output, audio: 1, name: "A", kind: .bluetooth, isCurrent: true, isHeadphones: true, bluetooth: "A")
    let microphone = Device(side: .input, audio: 1, name: "A", kind: .bluetooth, isCurrent: true, bluetooth: "A"), picker = Picker([worn, microphone]) { _ in }
    func icons() -> [Solar] { picker.rows.map(picker.icon) }
    precondition(icons() == [.headphones, .microphone])
    picker.speakers = ["B"]
    precondition(icons() == [.headphones, .microphone])
    picker.speakers = ["A"]
    precondition(icons() == [.speaker, .microphone] && picker.icon(.follow) == .volume)
    precondition(Device(side: .output, audio: 2, name: "B", kind: .builtIn, isCurrent: false).icon == .laptop)
    precondition(Device(side: .output, audio: 2, name: "B", kind: .builtIn, isCurrent: false, isHeadphones: true).icon == .headphones)
    precondition(Device(side: .output, audio: 2, name: "B", kind: .other, isCurrent: false).icon == .speaker)
}

/// Batteries from the Bluetooth report, and from the list of accessories where the report has none.
@MainActor func checkBatteries() {
    func part(_ name: String, _ level: Int, _ part: String = "Single", of full: Int = 100, by way: String = "Bluetooth", isPresent: Bool = true) -> String {
        let source: [String: Any] = ["Name": name, "Current Capacity": level, "Max Capacity": full, "Part Identifier": part, "Transport Type": way, "Is Present": isPresent]
        return String(decoding: try! PropertyListSerialization.data(fromPropertyList: source, format: .xml, options: 0), as: UTF8.self)
    }
    func levels(_ parts: String...) -> [String: Int] { accessories(in: Data(parts.joined().utf8)) }
    precondition(levels(part("Mac", 100, by: "Internal"), part("A", 70), part("B & <C>", 30, of: 60)) == ["A": 70, "B & <C>": 50])
    // the lower earbud, never the case
    precondition(levels(part("A", 60, "Left"), part("A", 55, "Right"), part("A", 10, "Case")) == ["A": 55] && levels(part("A", 10, "Case")).isEmpty)
    // two of one name, impossible values, and one that is away
    precondition(levels(part("A", 60), part("A", 20)).isEmpty && levels(part("A", 101), part("B", -1), part("C", 5, of: 0), part("D", 5, isPresent: false)).isEmpty)
    // nothing, nonsense, and a list that breaks off
    precondition(levels().isEmpty && levels("</plist></plist>no").isEmpty && levels(part("A", 70), String(part("B", 60).dropLast(60))) == ["A": 70])

    func report(_ devices: String...) -> String { #"{"SPBluetoothDataType":[{"device_connected":[\#(devices.joined(separator: ","))]}]}"# }
    let own = #"{"A":{"device_address":"a1","device_batteryLevelMain":"80%"}}"#, none = #"{"B":{"device_address":"b1"}}"#, same = #"{"B":{"device_address":"b2","device_batteryLevelMain":"40%"}}"#
    precondition(unmeasured(in: Data(report(own, none).utf8)) == ["B": "B1"] && unmeasured(in: Data(report(none, same).utf8)).isEmpty && unmeasured(in: Data()).isEmpty)
    precondition(batteries(in: Data(report(#"{"A":{"device_address":"a1","device_batteryLevelMain":"101%"}}"#).utf8)).isEmpty)

    func picker(_ addresses: String...) -> Picker {
        Picker(addresses.map { Device(side: .output, audio: 4_000_000_000, name: $0, kind: .virtual, isCurrent: false, bluetooth: $0) }) { _ in }
    }
    /// What the window shows once `isDone`, with these two tools.
    func read(_ report: [String], _ list: [String], until isDone: (Picker) -> Bool) -> [String: Int] {
        let picker = picker("A1", "B1"), limit = Date(timeIntervalSinceNow: 5)
        picker.readBluetooth(report, list)
        while !isDone(picker), limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        precondition(isDone(picker))
        // closing ends a stuck one, and nothing comes after it
        let (tool, shown) = (picker.reader, picker.batteries)
        picker.stop()
        while tool?.isRunning == true, limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        precondition(tool?.isRunning != true && picker.reader == nil && picker.batteries == shown)
        return shown
    }
    let both = ["/bin/echo", report(own, none)], list = ["/bin/echo", part("A", 10) + part("B", 70)], stuck = ["/bin/sleep", "60"]
    // the report's own level wins
    precondition(read(both, list) { $0.batteries.count == 2 } == ["A1": 80, "B1": 70])
    // a second tool that is stuck, fails or is missing leaves the first one's result
    for bad in [stuck, ["/usr/bin/false"], ["/no/such/tool"]] { precondition(read(both, bad) { !$0.batteries.isEmpty } == ["A1": 80]) }
    precondition(read(stuck, list) { $0.reader?.isRunning == true }.isEmpty)
    // one without a level that is not in the window, such as a keyboard, does not start the second tool
    let alone = picker("A1"), limit = Date(timeIntervalSinceNow: 5)
    alone.readBluetooth(both, stuck)
    let first = alone.reader
    while alone.batteries.isEmpty, limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
    precondition(alone.batteries == ["A1": 80] && first != nil && alone.reader === first)
    alone.stop()
}

/// An app that never reads or writes the user's own choices, and takes no keys.
@MainActor func appToCheck(_ design: Design) -> AppDelegate {
    let app = AppDelegate()
    (app.readDesign, app.writeDesign) = ({ design.rawValue }, { _ in })
    (app.readShortcut, app.writeShortcut, app.register) = ({ nil }, { _ in }, { _ in {} })
    (app.readLogin, app.switchLogin, app.openLogin) = ({ .notRegistered }, { _ in }, {})
    app.isDown = { _ in false }
    return app
}

/// The choice of the design: what is stored, the tick in the menu, and the next window.
@MainActor func checkDesign() {
    let app = AppDelegate()
    var stored: String?
    (app.readDesign, app.writeDesign) = ({ stored }, { stored = $0 })
    func ticked() -> [String] { app.designItem().submenu!.items.filter { $0.state == .on }.map(\.title) }
    precondition(app.design == .new && ticked() == ["New"] && app.designItem().submenu!.items.map(\.title) == ["New", "Classic"])
    stored = "from a later version"
    precondition(app.design == .new && ticked() == ["New"])
    app.build([])
    // the ticked one again: the window stays, and nothing is stored
    app.chooseDesign(app.designItem().submenu!.items[0])
    precondition(app.panel != nil && !(app.panel is ClassicPanel) && stored == "from a later version")
    // it closes the open window, and the next one has the other look
    app.chooseDesign(app.designItem().submenu!.items[1])
    precondition(app.panel == nil && stored == "classic" && app.design == .classic && ticked() == ["Classic"])
    app.build([])
    precondition(app.panel is ClassicPanel && app.panel?.stage == nil && app.panel?.hasShadow == true)
    app.chooseDesign(app.designItem().submenu!.items[0])
    precondition(app.panel == nil && stored == "new" && app.design == .new)

    // batteries and apps in the same turn: the list shows both, whichever came first
    func seen(_ changes: [(Panel) -> Void]) -> Data? {
        let picker = Picker([Device(side: .output, audio: 1, name: "A", kind: .virtual, isCurrent: true, bluetooth: "A")]) { _ in }
        let panel = ClassicPanel(picker, on: NSRect(x: 0, y: 0, width: 1440, height: 900)) {}, view = panel.contentView!
        changes.forEach { $0(panel) }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.3))
        guard let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
        view.cacheDisplay(in: view.bounds, to: picture)
        picker.stop()
        return picture.tiffRepresentation
    }
    let battery: (Panel) -> Void = { $0.picker.batteries = ["A": 80] }, apps: (Panel) -> Void = { $0.show([AppRow(app: SoundApp(key: "a", name: "A"), name: "A")]) }
    let both = seen([apps, battery])
    precondition(both != nil && seen([battery, apps]) == both && seen([apps]) != both)
}

/// Both views, driven by keys and clicks.
@MainActor func checkWindow(_ design: Design) {
    let isList = design == .classic
    // Finder is on every Mac; an app that isn't there gets the drawn icon
    precondition(appIcon("com.apple.finder") != nil && appIcon("no.such.app") == nil)
    func output(_ audio: UInt32, _ name: String, current: Bool = false, combined: Bool = false) -> Device {
        Device(side: .output, audio: audio, name: name, kind: .other, isCurrent: current, uid: "\(audio)", isCombined: combined)
    }
    let all = [output(1, "Desk", current: true), output(2, "Phones"), output(4, "Both", combined: true),
               Device(side: .input, audio: 5, name: "Mic", kind: .other, isCurrent: true, uid: "5")]
    let fake = FakeWorld(), app = appToCheck(design)
    [1, 2].forEach { fake.plug($0) }
    fake.play("Music", [10])
    fake.play("Quiet", [11], playing: false)
    fake.saved = ["Gone": .init(speaker: "9", name: "Gone")]
    app.routes = Routes(fake.world)
    app.findApps = { $0(fake.scene.apps) }
    func open() -> (Panel, Picker) { app.build(all); return (app.panel!, app.panel!.picker) }
    func press(_ keys: UInt16..., held: Bool = false) {
        for key in keys {
            app.panel?.sendEvent(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: held, keyCode: key)!)
        }
    }
    let up: UInt16 = 126, down: UInt16 = 125, left: UInt16 = 123, right: UInt16 = 124, enter: UInt16 = 36, esc: UInt16 = 53, delete: UInt16 = 51
    let next = isList ? down : right, before = isList ? up : left
    // the new one hangs over the menu bar
    func isAtRest(_ panel: Panel) -> Bool { isList ? panel.level == .floating : panel.level > .statusBar }

    var (panel, picker) = open()
    // also while it is brought to the front
    panel.settling = true
    precondition(isAtRest(panel))
    panel.settling = false
    precondition(isAtRest(panel) && picker.isList == isList)
    precondition(picker.sections.map(\.title) == ["Output", "Input", "Apps"] && picker.current?.name == "Phones" && picker.action == "Use for Output")
    precondition(picker.sections[2].rows.map(\.name) == ["Gone", "Music", "Quiet"] && picker.details(picker.sections[2].rows[0]) == ["set to Not connected"])
    picker.search = "app mus"
    precondition(picker.rows.map(\.name) == ["Music"] && picker.action == "Choose speaker")
    press(enter)
    precondition(picker.picking?.name == "Music" && picker.search.isEmpty && picker.action == "Use for Music")
    precondition(picker.rows.map(\.name) == ["Default", "Desk", "Phones"] && picker.isInUse(.follow) && picker.current?.name == "Desk")
    // the second half of a double click does nothing
    picker.click(picker.rows[2])
    precondition(picker.message == nil && app.panel === panel)
    press(delete, held: true)
    precondition(picker.picking != nil)
    press(delete)
    precondition(picker.picking == nil && picker.current?.name == "Music")
    press(before, before, before, before)
    precondition(picker.current?.name == "Phones")
    if isList {
        // one below the other, and left and right are for the text
        press(left, right, right)
        precondition(picker.current?.name == "Phones")
        press(down)
        precondition(picker.current?.name == "Both")
        press(up, up, up)
        precondition(picker.current?.name == "Quiet")
        press(down, down)
    } else {
        // the grid: up and down keep the column as far as the line goes, and go round at the ends
        precondition(picker.lines.map { $0.map(\.name) } == [["Desk", "Phones", "Both"], ["Mic"], ["Gone", "Music", "Quiet"]])
        precondition(picker.sections.map { Picker.lines($0.rows).count } == [1, 1, 1])
        press(down)
        precondition(picker.current?.name == "Mic")
        press(down)
        precondition(picker.current?.name == "Gone")
        press(right, down)
        precondition(picker.current?.name == "Phones")
        press(up)
        precondition(picker.current?.name == "Music")
        press(down)
    }

    // the first time, macOS's question is explained before anything exists
    let field = panel.field
    func turn() { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05)) }
    picker.search = "music"
    press(enter)
    turn()
    // the keys go to the same field in every view
    precondition(field != nil && picker.picking != nil && panel.field === field)
    picker.search = "phones"
    // long after the view turned, so that only the message can stop the click below
    RunLoop.main.run(until: Date(timeIntervalSinceNow: NSEvent.doubleClickInterval + 0.05))
    press(enter)
    precondition(picker.message?.action == "Continue" && fake.live.isEmpty && fake.saved.count == 1)
    turn()
    precondition(panel.field === field)
    // the second half of a double click may not skip the explanation, nor take it away
    picker.click(nil)
    picker.clickBack()
    precondition(picker.message?.action == "Continue" && fake.live.isEmpty)
    press(esc)
    precondition(picker.message == nil && picker.picking != nil)
    press(enter, enter)
    // lower, so that macOS's question is not behind it
    precondition(panel.level == .floating)
    precondition(picker.waiting == "Music" && panel.settling && fake.live.count == 1 && !fake.live[0].plays && picker.action == nil)
    press(esc)
    precondition(picker.waiting == nil && fake.live.isEmpty && fake.saved["Music"] == nil && app.panel === panel && isAtRest(panel))
    press(enter, enter)
    fake.pass(2)
    precondition(app.panel == nil && fake.live.count == 1 && fake.live[0].plays && fake.saved["Music"]?.speaker == "2")

    // rows tell the truth while the window is open
    (panel, picker) = open()
    func status() -> String? { picker.apps.first { $0.name == "Music" }?.status }
    precondition(status() == "Phones")
    fake.permitted = false
    fake.pass(6)
    precondition(status() == "Waiting for sound" && !fake.live[0].plays)
    fake.permitted = true
    fake.pass(2)
    precondition(status() == "Phones")
    app.hide()

    // now it says so, and Default undoes it
    (panel, picker) = open()
    // cards that come back under a resting pointer are not picked by it, only once it moves
    var mouse = NSPoint(x: -5000, y: 0)
    picker.mouse = { mouse }
    let chosen = picker.highlighted
    picker.problem = "Something"
    // in the list Return would use the row, which is still there
    if isList { press(down, up) } else { press(enter) }
    precondition(picker.problem == nil)
    picker.hover(picker.rows[0])
    precondition(picker.highlighted == chosen && picker.rows[0].id != chosen)
    mouse.x += 1
    picker.hover(picker.rows[0])
    // only the keys scroll to a card
    precondition(picker.highlighted == picker.rows[0].id && picker.isPointed)
    press(next)
    // nor may a card take it by moving under a resting pointer
    let byKey = picker.highlighted
    picker.hover(picker.rows[0])
    precondition(picker.highlighted == byKey && picker.rows[0].id != byKey)
    precondition(!picker.isPointed)
    press(before)
    precondition(picker.sections[2].rows.map { picker.details($0) } == [["set to Not connected"], ["set to Phones"], ["set to Default"]])
    picker.search = "music"
    press(enter)
    precondition(picker.isInUse(picker.rows[2]) && picker.current?.name == "Default")
    press(enter)
    precondition(app.panel == nil && fake.live.isEmpty && fake.saved["Music"] == nil)

    // refused: it says where to allow it
    (fake.permitted, fake.allowed) = (false, false)
    app.routes!.clear("Gone")
    app.routes = Routes(fake.world)
    (panel, picker) = open()
    picker.search = "quiet"
    press(enter, enter)
    precondition(picker.problem?.contains("Play something") == true && fake.live.isEmpty)
    // nor may it take away what went wrong
    picker.click(nil)
    precondition(picker.problem != nil)
    press(esc)
    picker.search = "music"
    press(enter)
    picker.search = "phones"
    press(enter, enter)
    fake.pass(60)
    precondition(picker.message?.action == "Open Settings" && fake.live.isEmpty && fake.saved.isEmpty)
    press(esc, esc, esc, esc)
    precondition(app.panel == nil && app.routes!.exists == (0, 0, false))
    // the hotkey closes it while macOS still asks: nothing is left
    (panel, picker) = open()
    picker.search = "music"
    press(enter)
    picker.search = "phones"
    press(enter, enter)
    precondition(fake.live.count == 1 && panel.settling)
    app.hide()
    precondition(fake.live.isEmpty && fake.saved.isEmpty && app.routes!.exists == (0, 0, false))
}

/// How keys are read, shown, said and saved.
@MainActor func checkShortcut() {
    let standard = Shortcut.standard
    precondition(standard.title == "⌃⌥O" && standard.spoken == "Control Option O" && standard.menuKey == "o" && standard.carbonFlags == controlKey | optionKey)
    func event(_ code: Int, _ flags: NSEvent.ModifierFlags) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: UInt16(code))!
    }
    let all: NSEvent.ModifierFlags = [.command, .shift, .option, .control]
    for (code, title, spoken) in [(kVK_F12, "F12", "F12"), (kVK_F20, "F20", "F20"), (kVK_Space, "Space", "Space"), (kVK_LeftArrow, "←", "Left Arrow"), (kVK_RightArrow, "→", "Right Arrow"),
                                  (kVK_UpArrow, "↑", "Up Arrow"), (kVK_DownArrow, "↓", "Down Arrow"), (kVK_Return, "↩", "Return"), (kVK_Tab, "⇥", "Tab")] {
        // macOS adds these to arrows and F-keys
        let keys = Shortcut(event(code, all.union([.function, .numericPad, .capsLock])))!
        precondition(keys.title == "⌃⌥⇧⌘" + title && keys.spoken == "Control Option Shift Command " + spoken && keys.flags == all && !keys.menuKey.isEmpty, title)
        precondition(Shortcut.read(keys.text) == keys && Shortcut.read(keys.text)?.title == keys.title)
    }
    // whatever the keyboard layout is, a key that types a letter or a sign is named after it
    for code in [kVK_ANSI_S, kVK_ANSI_7, kVK_ANSI_Comma, kVK_ANSI_Slash, kVK_ANSI_LeftBracket, kVK_ANSI_Semicolon] {
        let typed = event(code, [.control, .shift]).characters(byApplyingModifiers: [])!
        if typed.count == 1, typed != "ß" { precondition(Shortcut(event(code, [.control, .shift]))?.title == "⌃⇧" + typed.uppercased()) }
    }
    func spoken(_ key: String) -> String { Shortcut(kVK_ANSI_Comma, .command, key)!.spoken }
    precondition(["S", "7", ",", ".", "/", "[", "Ö", "-"].map(spoken) == ["S", "7", "Comma", "Full Stop", "Slash", "Left Square Bracket", "Ö", "Minus"].map { "Command " + $0 })
    // a plain key, or one with only Shift, would be taken from every app
    precondition(Shortcut(event(kVK_ANSI_S, [])) == nil && Shortcut(event(kVK_F5, [.shift, .function])) == nil)
    precondition(Shortcut.read(nil) == standard && Shortcut.read("") == nil)
    for bad in ["x", "31", "31 0 O", "999 786432 O", "31 -1 O", "31 786432 "] { precondition(Shortcut.read(bad)?.title == standard.title, bad) }
}

/// The Settings page, driven by keys, and what it does outside.
@MainActor func checkSettings(_ design: Design) {
    let isList = design == .classic, app = appToCheck(design), fake = FakeWorld()
    func output(_ audio: UInt32, _ name: String) -> Device { Device(side: .output, audio: audio, name: name, kind: .other, isCurrent: audio == 1, uid: "\(audio)") }
    let all = [output(1, "Desk"), output(2, "Phones")]
    var stored: String?, look = design.rawValue, taken: Set<String> = [], held: [String] = [], tries = 0
    (app.readShortcut, app.writeShortcut) = ({ stored }, { stored = $0 })
    (app.readDesign, app.writeDesign) = ({ look }, { look = $0 })
    app.register = { keys in
        tries += 1
        // like macOS, which does not give the same keys out twice
        guard !taken.contains(keys.title), !held.contains(keys.title) else { return nil }
        held.append(keys.title)
        return { held.removeAll { $0 == keys.title } }
    }
    var login = SMAppService.Status.notRegistered, refuses = false, opened = 0
    app.readLogin = { login }
    app.switchLogin = { on in
        if refuses { throw CocoaError(.featureUnsupported) }
        login = on ? .enabled : .notRegistered
    }
    app.openLogin = { opened += 1 }
    var questions: [([Int]?) -> Void] = [], pages: [URL] = []
    app.findNewest = { questions.append($0) }
    app.browse = { pages.append($0) }
    app.own = "1.3"
    app.present = { _ in }
    fake.plug(1)
    fake.saved = ["a": .init(speaker: "1", name: "Atlas"), "b": .init(speaker: "9", name: "Bell", speakerName: "Kitchen"), "c": .init(speaker: "8", name: "Chess")]
    app.routes = Routes(fake.world)
    app.findApps = { $0([:]) }

    var picker: Picker { app.panel!.picker }
    var page: Settings { picker.settings! }
    func event(_ code: Int, _ flags: NSEvent.ModifierFlags = [], held: Bool = false, _ text: String = "") -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: held, keyCode: UInt16(code))!
    }
    func press(_ codes: Int..., flags: NSEvent.ModifierFlags = [], held: Bool = false) { for code in codes { app.panel!.sendEvent(event(code, flags, held: held)) } }
    func turn(_ seconds: Double = 0.05) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }
    func pause() { turn(NSEvent.doubleClickInterval + 0.05) }
    /// Tab until it is there, then Space.
    func use(_ control: Settings.Control) {
        for _ in page.controls where page.focus != control { press(kVK_Tab) }
        precondition(page.focus == control, "\(control)")
        press(kVK_Space)
    }
    func height() -> Double {
        app.panel!.contentView!.layoutSubtreeIfNeeded()
        return app.panel!.stage?.height ?? app.panel!.frame.height
    }

    // in and out: the height comes back, and the keys go to the search field and the cards as before
    app.takeKeys()
    app.build(all)
    app.panel!.stage?.open()
    turn(0.5)
    let field = app.panel!.field, full = height(), top = app.panel!.frame.maxY
    precondition(app.panel!.makeFirstResponder(field) && picker.shortcut == .standard && held == ["⌃⌥O"])
    picker.search = "des"
    app.panel!.sendEvent(event(kVK_ANSI_Comma, .command, ","))
    turn(0.5)
    precondition(picker.settings != nil && picker.search.isEmpty && picker.place == "Settings" && picker.action == nil)
    precondition(app.panel!.field === field && height() != full && app.panel!.frame.maxY == top)
    // apps found late do not change the page
    let tall = height()
    app.panel!.show(picker.apps)
    precondition(height() == tall)
    // nothing is typed, chosen or pasted meanwhile
    app.panel!.sendEvent(event(kVK_ANSI_X, [], "x"))
    precondition(app.panel!.performKeyEquivalent(with: event(kVK_ANSI_V, .command, "v")) && picker.search.isEmpty && app.panel != nil)
    press(kVK_Escape, held: true)
    precondition(picker.settings != nil)
    // a click may take the focus
    app.panel!.makeFirstResponder(nil)
    press(kVK_Escape)
    turn(0.5)
    precondition(picker.settings == nil && height() == full && app.panel!.frame.maxY == top, "back: \(picker.settings == nil) \(height()), not \(full)")
    app.panel!.sendEvent(event(kVK_ANSI_D, [], "d"))
    precondition(picker.search == "d" && app.panel!.field === field && (field as? NSTextField)?.currentEditor() != nil)
    press(kVK_Escape)
    let first = picker.highlighted
    press(kVK_DownArrow)
    precondition(picker.highlighted != first && picker.current != nil)

    // the second half of a double click on the gear, or on Back
    pause()
    picker.clickSettings()
    picker.clickBack()
    precondition(picker.settings != nil)
    pause()
    picker.clickBack()
    picker.clickSettings()
    precondition(picker.settings == nil)
    picker.openSettings()

    // Tab goes round, also backwards, and every control has a name
    precondition(page.focus == nil && page.controls == [.keys, .login, .design(.new), .design(.classic), .update, .app("a"), .app("b"), .app("c"), .back])
    precondition(page.controls.map(page.label) == ["Change the shortcut, now Control Option O", "Open at login", "New design", "Classic design", "Check for updates", "Reset Atlas", "Reset Bell", "Reset Chess", "Back"])
    press(kVK_Tab, flags: .shift)
    precondition(page.focus == .back)
    press(kVK_Tab)
    precondition(page.focus == .keys)

    // the shortcut: Esc leaves it, a plain key is not enough, and the same keys end it too
    let controlOption: NSEvent.ModifierFlags = [.control, .option]
    precondition(page.keys == "⌃⌥O" && page.keysText.seen == "Opens the window" && !page.canResetKeys)
    use(.keys)
    precondition(page.isRecording && page.keys == "Press keys" && page.keysText.seen == "Esc cancels, Delete turns it off")
    press(kVK_Space, held: true)
    precondition(page.keysText.seen == "Esc cancels, Delete turns it off")
    press(kVK_ANSI_S)
    precondition(page.isRecording && page.keysText == ("Add ⌃, ⌥ or ⌘.", "Add Control, Option or Command."))
    press(kVK_Escape)
    precondition(!page.isRecording && page.keys == "⌃⌥O" && page.keysText.seen == "Opens the window" && tries == 1 && picker.settings != nil)
    pause()
    use(.keys)
    app.keysPressed()
    precondition(app.panel != nil && !page.isRecording && page.shortcut == .standard && held == ["⌃⌥O"])
    pause()
    use(.keys)
    press(kVK_ANSI_O, flags: controlOption)
    precondition(!page.isRecording && tries == 1 && held == ["⌃⌥O"] && stored == nil)

    // still held down after recording: it may count as pressed, but closes nothing until it is let go
    var isDown = true
    app.isDown = { _ in isDown }
    pause()
    use(.keys)
    press(kVK_ANSI_O, flags: controlOption)
    app.keysPressed()
    precondition(app.panel != nil, "the held keys closed it")
    turn(0.1)
    app.keysPressed()
    precondition(app.panel != nil, "the held keys closed it")
    pause()
    isDown = false
    turn(0.1)
    app.keysPressed()
    precondition(app.panel == nil)
    app.build(all)
    picker.openSettings()

    // taken: the old ones stay
    let sKey = Shortcut(event(kVK_ANSI_S, controlOption))!, cKey = Shortcut(event(kVK_ANSI_C, .command))!
    taken = [sKey.title]
    pause()
    use(.keys)
    press(kVK_ANSI_S, flags: controlOption)
    precondition(!page.isRecording && page.keysText == ("Another app uses \(sKey.title)", "Another app uses \(sKey.spoken)") && page.keys == "⌃⌥O" && held == ["⌃⌥O"] && stored == nil && picker.shortcut == .standard)
    // free: the new ones first, and they show everywhere
    taken = []
    pause()
    use(.keys)
    press(kVK_ANSI_S, flags: controlOption)
    precondition(page.keys == sKey.title && page.keysText.seen == "Opens the window" && held == [sKey.title] && stored == sKey.text && picker.shortcut == sKey)
    precondition(app.openItems().map(\.title) == ["Open", "Settings…"] && app.openItems()[0].keyEquivalent == sKey.menuKey && app.openItems()[0].keyEquivalentModifierMask == controlOption)
    precondition(app.openItems()[1].keyEquivalent == "," && app.openItems()[1].keyEquivalentModifierMask == .command)
    // ⌘ keys come another way, before the Edit menu
    pause()
    use(.keys)
    precondition(app.panel!.performKeyEquivalent(with: event(kVK_ANSI_C, .command, "c")) && page.shortcut == cKey && held == [cKey.title] && stored == cKey.text)
    // off, and back to the standard ones, first taken and then free
    pause()
    use(.keys)
    press(kVK_Delete)
    precondition(page.shortcut == nil && page.keys == "None" && page.keysText.seen == "Use the menu bar icon" && held.isEmpty && stored == "" && picker.shortcut == nil && app.openItems()[0].keyEquivalent.isEmpty)
    app.takeKeys()
    precondition(app.shortcut == nil && held.isEmpty)
    taken = ["⌃⌥O"]
    use(.resetKeys)
    precondition(page.shortcut == nil && page.keysText.seen == "Another app uses ⌃⌥O" && stored == "")
    taken = []
    // long after recording, which also stops a second press
    pause()
    use(.resetKeys)
    precondition(page.shortcut == .standard && held == ["⌃⌥O"] && stored == nil && !page.canResetKeys && page.focus == .keys)
    // the second of two quick presses was for Reset, and with the mouse the wider button of the keys is there now
    press(kVK_Space)
    precondition(!page.isRecording, "a double press on Reset records")
    pause()
    use(.keys)
    press(kVK_Delete)
    press(kVK_Tab)
    pause()
    page.press(.resetKeys)
    page.press(.keys)
    precondition(page.shortcut == .standard && !page.isRecording, "a double click on Reset records")
    // Back and closing end it
    pause()
    use(.keys)
    let left = page
    precondition(picker.back() && !left.isRecording)
    picker.openSettings()
    use(.keys)
    let closed = page
    precondition(closed.isRecording)
    app.hide()
    precondition(!closed.isRecording && app.panel == nil)
    // taken since the last start: it says so, and the same keys can be tried again
    app.register = { _ in nil }
    app.takeKeys()
    app.build(all)
    picker.openSettings()
    precondition(page.keys == "⌃⌥O" && page.keysText.seen == "Another app uses ⌃⌥O" && picker.shortcut == nil && app.openItems()[0].keyEquivalent.isEmpty)
    app.register = { _ in {} }
    use(.keys)
    press(kVK_ANSI_O, flags: controlOption)
    precondition(page.keysText.seen == "Opens the window" && picker.shortcut == .standard)

    // open at login
    use(.login)
    precondition(login == .enabled && page.login == .enabled && page.loginText.isEmpty)
    refuses = true
    press(kVK_Space)
    precondition(page.login == .enabled && page.loginText == "Could not turn it off")
    refuses = false
    press(kVK_Return)
    precondition(login == .notRegistered && page.loginText.isEmpty)
    // macOS refuses, because it is turned off there
    (refuses, login) = (true, .requiresApproval)
    page.press(.login)
    precondition(page.login == .requiresApproval && page.loginText == "Turned off in System Settings" && opened == 0)
    page.press(.login)
    // a double click on the switch opens nothing
    precondition(opened == 0 && app.panel != nil)
    pause()
    page.press(.login)
    precondition(opened == 1 && app.panel == nil)

    // the design counts from the next opening, and the window stays
    app.build(all)
    picker.openSettings()
    let other: Design = isList ? .new : .classic
    use(.design(design))
    precondition(look == design.rawValue)
    use(.design(other))
    precondition(look == other.rawValue && page.design == other && picker.settings != nil && app.panel is ClassicPanel == isList)
    app.hide()
    app.build(all)
    precondition(app.panel is ClassicPanel != isList)
    app.hide()
    look = design.rawValue
    app.build(all)
    picker.openSettings()

    // updates: one question at a time, and a double click on Check opens nothing
    precondition(page.update == "You have 1.3")
    use(.update)
    press(kVK_Space)
    precondition(questions.count == 1 && page.update == "Checking…")
    questions[0](nil)
    precondition(page.update == "Could not check. Try again." && !page.isNewer)
    pause()
    page.press(.update)
    questions[1]([1, 3])
    precondition(page.update == "1.3 is the newest" && !page.isNewer)
    pause()
    page.press(.update)
    questions[2]([1, 4])
    page.press(.update)
    precondition(page.update == "1.4 is ready" && page.isNewer && pages.isEmpty && questions.count == 3 && page.label(.update) == "Download the update")
    pause()
    page.press(.update)
    precondition(pages == [newestRelease] && app.panel == nil)

    // apps: the name of a speaker that is here has been kept, and after Reset the row stays
    precondition(fake.saved["a"]?.speakerName == "Desk" && fake.saved["b"]?.speakerName == "Kitchen" && fake.saved["c"]?.speakerName == nil)
    app.build(all)
    picker.openSettings()
    precondition(page.apps!.map(\.name) == ["Atlas", "Bell", "Chess"] && page.apps!.map(\.speaker) == ["Desk", "Kitchen, not connected", "Not connected"])
    use(.app("a"))
    press(kVK_Space) // too soon for the next one
    precondition(fake.saved.keys.sorted() == ["b", "c"] && page.apps!.map(\.speaker) == [nil, "Kitchen, not connected", "Not connected"] && page.focus == .app("b") && app.panel != nil)
    // not even a click that was already on its way
    page.press(.app("a"))
    use(.back)
    picker.openSettings()
    precondition(page.apps!.map(\.name) == ["Bell", "Chess"])
    page.press(.app("b"))
    use(.app("c"))
    press(kVK_Return)
    precondition(picker.settings != nil && page.focus == .back, "a double press on the last Reset goes back")
    precondition(fake.saved.isEmpty && app.routes!.exists == (0, 0, false))
    app.hide()
    app.build(all)
    picker.openSettings()
    turn(0.5)
    let empty = height()
    precondition(page.apps?.isEmpty == true)
    app.hide()
    // macOS before 14.2
    app.routes = nil
    app.build(all)
    picker.openSettings()
    turn(0.5)
    // in the new design the other column is the longer one, so the page is as high as before
    precondition(page.apps == nil && page.controls.last == .back && (isList ? height() < empty : height() == empty))
    app.hide()

    // an app that is only there because of its choice goes with it: something is still chosen, and the list fits
    for isPicking in [false, true] {
        fake.saved = ["a": .init(speaker: "1", name: "Atlas"), "b": .init(speaker: "9", name: "Bell")]
        app.routes = Routes(fake.world)
        app.build(all)
        app.panel!.stage?.open()
        // with the keys, because Settings empties the search and that chooses again
        for _ in 0..<4 where picker.current?.name != "Atlas" { picker.move(1) }
        if isPicking { press(kVK_Return) }
        turn(0.5)
        let before = height()
        precondition(isPicking ? picker.picking?.name == "Atlas" : picker.current?.name == "Atlas")
        picker.openSettings()
        page.press(.app("a"))
        press(kVK_Escape)
        turn(0.5)
        precondition(picker.settings == nil && picker.current != nil, "nothing is chosen")
        if isPicking {
            precondition(picker.picking?.speaker == nil && picker.picking?.status == "Default" && picker.rows.filter(picker.isInUse).map(\.name) == ["Default"], "the old speaker is still in use")
            press(kVK_Escape)
            precondition(picker.picking == nil && picker.current != nil)
        } else {
            precondition(picker.apps.map(\.name) == ["Bell"] && (!isList || height() == before - Classic.row), "\(height()), before \(before)")
            // also without Settings
            app.routes!.clear("b")
            precondition(picker.apps.isEmpty && picker.current != nil && (!isList || height() == before - 2 * Classic.row - Classic.header), "late: \(height()), before \(before)")
        }
        app.hide()
    }

    // a quick second Return on Back chooses nothing; with a picker of its own, so that no real speaker is switched
    var chosen: [String] = []
    let leaving = Picker(all) { chosen.append($0.name) }
    leaving.makeSettings = { Settings(.standard, design: design, own: nil, apps: nil) }
    let way = isList ? ClassicPanel(leaving) {} : Panel(leaving) {}
    leaving.openSettings()
    way.sendEvent(event(kVK_Tab, .shift))
    precondition(leaving.settings?.focus == .back)
    pause()
    for _ in 0..<2 { way.sendEvent(event(kVK_Return)) }
    precondition(leaving.settings == nil && chosen.isEmpty && leaving.current?.name == "Phones", "a double press on Back switches")
    pause()
    way.sendEvent(event(kVK_Return))
    precondition(chosen == ["Phones"])
    leaving.stop()

    // letters still being composed do not come back after Settings
    app.build(all)
    let composing = app.panel!
    precondition(composing.makeFirstResponder(composing.field))
    let editor = composing.firstResponder as! NSTextView
    editor.setMarkedText("k", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
    turn()
    precondition(editor.hasMarkedText())
    picker.openSettings()
    turn()
    press(kVK_Escape)
    turn()
    precondition((composing.firstResponder as? NSTextView)?.hasMarkedText() != true && composing.field.map { ($0 as! NSTextField).stringValue } == "" && picker.search.isEmpty, "composing: \(editor.hasMarkedText()) \(editor.string)")
    app.hide()

    // the page leaves nothing behind
    weak var panel: Panel?
    weak var last: Settings?
    autoreleasepool {
        app.build(all)
        picker.openSettings()
        (panel, last) = (app.panel, page)
        app.panel?.contentView?.layoutSubtreeIfNeeded()
        app.hide()
    }
    let limit = Date(timeIntervalSinceNow: 5)
    while panel != nil || last != nil, limit > .now { turn(0.01) }
    precondition(panel == nil && last == nil)
}

/// Each group starts a line of its own, and what is left on the screen when the window closes.
@MainActor func checkLeaving() {
    func device(_ audio: UInt32, _ side: Side) -> Device { Device(side: side, audio: 4_000_000_000 + audio, name: "\(side.title) \(audio)", kind: .virtual, isCurrent: audio == 1) }
    let all = (1...4).map { device($0, .output) } + (1...2).map { device($0, .input) }
    let many = Picker(all) { _ in }
    many.show([AppRow(app: SoundApp(key: "a", name: "A"), name: "A")])
    precondition(many.lines.map(\.count) == [3, 1, 2, 1])
    // VoiceOver hears all that a card shows, each thing once
    let headphones = Device(side: .output, audio: 1, name: "B", kind: .bluetooth, isCurrent: true, volume: 60, bluetooth: "A")
    many.batteries = ["A": 80]
    precondition(many.details(.device(headphones)) == ["in use", "battery 80%", "volume 60%"])
    many.search = "input"
    precondition(many.lines.map(\.count) == [2] && many.sections.map(\.title) == ["Input"])
    many.stop()

    // a view that comes back while it is still leaving: the shell has its height again
    func height(_ panel: Panel, after seconds: Double) -> Double {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
        panel.contentView?.layoutSubtreeIfNeeded()
        return panel.stage!.height
    }
    let again = Picker(all) { _ in }, shown = Panel(again) {}, stage = shown.stage!
    again.show([AppRow(app: SoundApp(key: "a", name: "A"), name: "A")])
    // the keys go to the field while nothing can be seen yet
    precondition(stage.shown == 0 && shown.makeFirstResponder(shown.field) && shown.firstResponder is NSTextView)
    (shown.firstResponder as? NSTextView)?.insertText("zzz", replacementRange: NSRange(location: NSNotFound, length: 0))
    precondition(again.search == "zzz")
    again.search = ""
    stage.open()
    let full = height(shown, after: 0.8), middle = shown.frame.width / 2, top = shown.frame.height, side = Style.width / 2 + Style.ear / 2
    // beside the shell there is only shadow, except for the ears
    precondition(shown.isInside(NSPoint(x: middle, y: top - full + 1)) && !shown.isInside(NSPoint(x: middle, y: top - full - 1)))
    precondition(shown.isInside(NSPoint(x: middle + side, y: top - 5)) && !shown.isInside(NSPoint(x: middle + side, y: top - 100)))
    again.search = "zzz"
    precondition(height(shown, after: 0.05) < full)
    again.search = ""
    precondition(height(shown, after: 0.5) == full, "search: \(stage.height), not \(full)")
    again.search = "apps"
    let found = height(shown, after: 0.5)
    again.confirm()
    precondition(again.picking != nil && height(shown, after: 0.05) != found)
    precondition(again.back() && height(shown, after: 0.5) == full, "back: \(stage.height), not \(full)")
    again.problem = "Something"
    precondition(height(shown, after: 0.05) < full)
    again.confirm()
    precondition(height(shown, after: 0.5) == full, "problem: \(stage.height), not \(full)")
    again.stop()

    // the window is gone at once, and what plays its closing takes no keys or clicks and is gone soon, or when the next one opens
    let app = appToCheck(.new)
    app.isOnScreen = { _ in true }
    func wait(_ isDone: () -> Bool) {
        let limit = Date(timeIntervalSinceNow: 5)
        while !isDone(), limit > .now { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        precondition(isDone())
    }
    for opensAgain in [false, true, false] {
        weak var panel: Panel?
        weak var picker: Picker?
        weak var stage: Stage?
        weak var leaving: Leaving?
        autoreleasepool {
            app.build(all)
            (panel, picker, stage) = (app.panel, app.panel?.picker, app.panel?.stage)
            panel?.contentView?.layoutSubtreeIfNeeded()
            panel?.stage?.open()
            precondition(stage!.progress == 1 && stage!.height > 300)
            app.hide()
            leaving = app.leaving
            precondition(app.panel == nil && volumeChanged == nil && stage?.progress == (Motion.isReduced ? 1 : 0) && stage?.shown == 0)
            // its ring goes on
            @MainActor func ping(in view: NSView) -> PingView? { view as? PingView ?? view.subviews.compactMap(ping).first }
            precondition(leaving?.contentView.flatMap(ping).map { $0.frame.size == Ping.size && ($0.ring.animationKeys() ?? []).isEmpty == Motion.isReduced } == true)
            precondition(leaving?.contentView != nil && leaving?.canBecomeKey == false && leaving?.ignoresMouseEvents == true && leaving?.canHide == false)
            if opensAgain {
                app.build(all)
                precondition(app.leaving == nil && app.panel != nil)
            }
        }
        wait { panel == nil && picker == nil && stage == nil && leaving == nil && app.leaving == nil }
        if opensAgain {
            // the end of the first closing leaves the new window alone
            precondition(app.panel != nil)
            app.isOnScreen = { _ in false }
            app.hide()
            precondition(app.leaving == nil)
            app.isOnScreen = { _ in true }
        }
    }
}

/// Reading and comparing versions, and when the answer is told. Never goes online.
@MainActor func checkUpdate() {
    let tag = "https://github.com/bernardyamoah/audio-switch/releases/tag/v"
    precondition(versionNumbers(inAddress: tag + "1.2") == [1, 2] && versionNumbers(inAddress: tag + "1.10.3") == [1, 10, 3])
    for bad in ["", "1.2", "https://github.com.example.org/bernardyamoah/audio-switch/releases/tag/v1.2", "http://github.com/bernardyamoah/audio-switch/releases/tag/v1.2",
                "https://github.com/someone/audio-switch/releases/tag/v1.2",
                // as long as the real one
                "https://github.org/bernardyamoah/audio-switch/releases/tag/v1.2", "https://github.com/someone-other/audio-switch/releases/tag/v1.2", "https://github.com/bernardyamoah/audio-switch/releases/latest",
                "/bernardyamoah/audio-switch/releases/tag/v1.2", tag] { precondition(versionNumbers(inAddress: bad) == nil, bad) }
    for bad in ["1.2-beta", "1.2/", "1.2?a", " 1.2", "1.2\n", "1..2", ".1", "1.", "-1.2", "+1", "٣.١", "1.99999999999999999999", "1.2.3.4.5",
                String(repeating: "1", count: 100_000), String(repeating: "1.", count: 100_000) + "1"] { precondition(versionNumbers(inAddress: tag + bad) == nil, String(bad.prefix(30))) }
    precondition(isLater([1, 10], than: [1, 9]) && !isLater([1, 9], than: [1, 10]) && isLater([2], than: [1, 9, 9]) && isLater([1, 1, 1], than: [1, 1]))
    precondition(!isLater([1, 1], than: [1, 1, 0]) && !isLater([1, 1, 0], than: [1, 1]) && !isLater([1, 1], than: [1, 1]))

    let newer = UpdateAnswer(newest: [1, 2], own: [1, 1]), same = UpdateAnswer(newest: [1, 1], own: [1, 1]), failed = UpdateAnswer(newest: nil, own: [1, 1])
    precondition(newer.title == "Audio Switch 1.2 is ready" && newer.text == "You have 1.1." && newer.isNewer)
    precondition(same.title == "Audio Switch is up to date" && same.text == "You have 1.1." && !same.isNewer && UpdateAnswer(newest: [1, 0], own: [1, 1]) == same)
    precondition(failed.title == "Could not check for updates" && !failed.isNewer && UpdateAnswer(newest: [1, 2], own: nil) == failed)

    Design.allCases.forEach(checkAnswer)
}

/// One question at a time, and the answer waits for the device window to close.
@MainActor func checkAnswer(_ design: Design) {
    let failed = UpdateAnswer(newest: nil, own: nil), app = appToCheck(design)
    var questions: [([Int]?) -> Void] = [], told = 0, settled = 0, pages: [URL] = []
    app.findNewest = { questions.append($0) }
    app.present = { _ in told += 1 }
    app.settle = { _ in settled += 1 }
    app.browse = { pages.append($0) }
    func turn(_ seconds: Double = 0.05) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }
    func press(_ key: UInt16) {
        app.panel?.sendEvent(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: key)!)
    }
    let enter: UInt16 = 36, esc: UInt16 = 53
    app.checkForUpdates()
    app.checkForUpdates()
    precondition(questions.count == 1)
    app.build([])
    questions[0](nil)
    turn()
    precondition(told == 0 && app.panel != nil && app.panel?.picker.message == nil)
    app.checkForUpdates()
    app.hide()
    turn()
    precondition(told == 1 && settled == 1 && questions.count == 1 && app.panel?.picker.message?.title == failed.title && app.panel?.picker.action == "OK")
    press(enter)
    precondition(app.panel == nil)

    // Return opens nothing, and Esc is Later
    app.checkForUpdates()
    precondition(questions.count == 2)
    questions[1]([99])
    turn()
    precondition(told == 2 && app.panel?.picker.message?.action == "Download")
    press(enter)
    precondition(app.panel != nil && pages.isEmpty)
    press(esc)
    precondition(app.panel == nil && pages.isEmpty)

    // a click opens the page, but not the second half of a double click; the routes' timers and the news about devices go on meanwhile
    var fired = false, heard = false
    app.checkForUpdates()
    questions[2]([99])
    turn()
    _ = Routes.timer(0.01, false) { fired = true }
    DispatchQueue.main.async { heard = true }
    app.panel?.picker.click(nil)
    precondition(pages.isEmpty)
    turn(NSEvent.doubleClickInterval + 0.05)
    precondition(fired && heard)
    app.panel?.picker.click(nil)
    precondition(app.panel == nil && pages == [newestRelease])
}
