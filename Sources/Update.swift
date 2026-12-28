import Foundation

private let releases = "https://github.com/bernardyamoah/audio-switch/releases/"
/// GitHub sends this address on to the newest release, whose own address ends in its version.
let newestRelease = URL(string: releases + "latest")!

/// "1.10" as [1, 10]. Nothing for what is no plain version of a sane length.
func versionNumbers(_ text: some StringProtocol) -> [Int]? {
    let parts = text.split(separator: ".", omittingEmptySubsequences: false)
    guard parts.count <= 4, parts.allSatisfy({ (1...5).contains($0.utf8.count) && $0.utf8.allSatisfy((48...57).contains) }) else { return nil }
    return parts.compactMap { Int($0) }
}

/// The version of the release an address belongs to, only for this app's own releases.
func versionNumbers(inAddress address: String) -> [Int]? {
    let start = releases + "tag/v"
    return address.hasPrefix(start) ? versionNumbers(address.dropFirst(start.count)) : nil
}

func isLater(_ one: [Int], than other: [Int]) -> Bool {
    let count = max(one.count, other.count)
    func filled(_ version: [Int]) -> [Int] { version + Array(repeating: 0, count: count - version.count) }
    return filled(other).lexicographicallyPrecedes(filled(one))
}

struct UpdateAnswer: Equatable {
    var title = "Could not check for updates", text = "Check your internet connection, then try again.", isNewer = false
    /// For Settings, where the row already says Updates.
    var short = "Could not check. Try again."

    init(newest: [Int]?, own: [Int]?) {
        guard let newest, let own else { return }
        func name(_ version: [Int]) -> String { version.map(String.init).joined(separator: ".") }
        isNewer = isLater(newest, than: own)
        title = isNewer ? "Audio Switch \(name(newest)) is ready" : "Audio Switch is up to date"
        short = isNewer ? "\(name(newest)) is ready" : "\(name(own)) is the newest"
        text = "You have \(name(own))."
    }
}

/// Stops at the first answer: the address it points to is all that is needed.
private final class NoRedirect: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest) async -> URLRequest? { nil }
}

/// Asks GitHub. Nothing about the user goes along, and nothing is kept.
func newestVersion() async -> [Int]? {
    let settings = URLSessionConfiguration.ephemeral
    settings.timeoutIntervalForResource = 10
    // otherwise it would tell the system's language and versions
    settings.httpAdditionalHeaders = ["User-Agent": "Audio Switch", "Accept-Language": "en"]
    let session = URLSession(configuration: settings, delegate: NoRedirect(), delegateQueue: nil)
    defer { session.finishTasksAndInvalidate() }
    var request = URLRequest(url: newestRelease)
    request.httpMethod = "HEAD"
    guard let (_, response) = try? await session.data(for: request), let response = response as? HTTPURLResponse, (300..<400).contains(response.statusCode) else { return nil }
    return response.value(forHTTPHeaderField: "Location").flatMap { versionNumbers(inAddress: $0) }
}
