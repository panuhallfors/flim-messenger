// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol RefreshSource: Sendable {
    func fetch(notificationMode: Bool, timeoutSeconds: UInt32, lingerSeconds: UInt32) throws -> FetchReport
    func fetchAttachmentsAutomatically(onWifi: Bool) throws -> UInt32
    func noticesDue(openChat: String?) throws -> [Notice]
    func noticesWithdrawn() throws -> [String]
    func chats(filter: ChatFilter) throws -> [ChatSummary]
    /// Starts listening (decision 035). Fails with `Busy` while another process fetches.
    func startListening(observer: any ListenObserver) throws -> any ListeningHandle
}

/// A running connection to Signal.
public protocol ListeningHandle: Sendable {
    /// Returns when what has arrived is stored and the connection is closed.
    func stop()
}

extension Listener: ListeningHandle {}

extension Core: RefreshSource {
    public func startListening(observer: any ListenObserver) throws -> any ListeningHandle {
        try listen(observer: observer)
    }
}

/// What the core says while listening, passed on as a stream.
private final class ListenEvents: ListenObserver, Sendable {
    enum Event: Sendable { case changed, connection(Bool), ended(Problem) }
    let continuation: AsyncStream<Event>.Continuation
    init(_ continuation: AsyncStream<Event>.Continuation) { self.continuation = continuation }
    func changed() { continuation.yield(.changed) }
    func connection(connected: Bool) { continuation.yield(.connection(connected)) }
    func ended(problem: Problem) { continuation.yield(.ended(problem)) }
}

/// What puts notifications on the screen. The app's is the system's; tests have their own.
public protocol NoticeBoard: Sendable {
    func show(_ notifications: [NotificationContent]) async
    func remove(keys: [String]) async
    func setBadge(_ count: Int) async
    /// Asks the phone to wake Flim again no sooner than this.
    func scheduleRefresh(notBefore: Date) async
    func hidesPreviews() async -> Bool
    /// Whether the phone is on Wi-Fi, for what is fetched without asking.
    func onWifi() async -> Bool
}

/// Fetching and notifying (decision 020). Open: connected all the time. In the
/// background: a short run when the phone allows. Each run empties the queue
/// as far as time allows, tells what is new, and asks for the next run.
@MainActor
public final class RefreshModel {
    /// The chat on the screen: its messages do not notify.
    public var openChat: String?
    public private(set) var lastFailure: String?
    /// Whether the connection to Signal is up while listening.
    public private(set) var isConnected = false

    private let source: any RefreshSource
    private let board: any NoticeBoard
    private let changes: ChangeCenter
    private let now: @Sendable () -> Date

    public init(source: any RefreshSource, board: any NoticeBoard, changes: ChangeCenter, now: @escaping @Sendable () -> Date = { Date() }) {
        self.source = source
        self.board = board
        self.changes = changes
        self.now = now
    }

    /// One fetch and what follows it. `seconds` is how long the phone gives us;
    /// `linger` how long to wait for more once the queue is empty.
    public func run(seconds: UInt32, linger: UInt32) async {
        let source = source
        do {
            _ = try await background { try source.fetch(notificationMode: false, timeoutSeconds: seconds, lingerSeconds: linger) }
            lastFailure = nil
        } catch {
            // Offline or Signal asked us to wait: the next run tries again.
            lastFailure = String(describing: error)
        }
        await afterNewData()
        await board.scheduleRefresh(notBefore: RefreshSchedule.next(from: now()))
    }

    /// While the app is on the screen it stays connected, and what arrives is
    /// shown as it comes (decisions 020 and 035). Returns when cancelled, which
    /// closes the connection, or when Signal will not take this device or version.
    public func stayConnected() async {
        let source = source
        while !Task.isCancelled {
            let (events, continuation) = AsyncStream.makeStream(of: ListenEvents.Event.self)
            let handle: any ListeningHandle
            do {
                let observer = ListenEvents(continuation)
                handle = try await background { try source.startListening(observer: observer) }
                lastFailure = nil
            } catch {
                // Another process is fetching, such as the notification extension: try again soon.
                lastFailure = String(describing: error)
                try? await Task.sleep(for: .seconds(5))
                continue
            }
            let ended: Problem? = await withTaskCancellationHandler {
                for await event in events {
                    switch event {
                    case .changed: await afterNewData()
                    case .connection(let up): isConnected = up
                    case .ended(let problem): return problem
                    }
                }
                return nil
            } onCancel: {
                continuation.finish()
            }
            continuation.finish()
            isConnected = false
            // Stopping waits for acknowledgements to be written: not on the main thread.
            _ = try? await background { handle.stop() }
            if let ended {
                lastFailure = String(describing: ended)
                changes.post()
                return
            }
        }
    }

    /// What follows new data: what is fetched without asking, the screens, the notifications.
    private func afterNewData() async {
        let source = source
        let wifi = await board.onWifi()
        _ = try? await background { try source.fetchAttachmentsAutomatically(onWifi: wifi) }
        changes.post()
        await tellWhatIsNew()
    }

    /// Shows what the core says is due, removes what it says is gone, and sets the badge.
    public func tellWhatIsNew() async {
        let source = source
        let openChat = openChat
        let due = (try? await background { try source.noticesDue(openChat: openChat) }) ?? []
        if !due.isEmpty {
            let hide = await board.hidesPreviews()
            let content = due.map { NotificationContent($0) }.map { hide ? $0.hidingPreview() : $0 }
            await board.show(content)
        }
        if let gone = try? await background({ try source.noticesWithdrawn() }), !gone.isEmpty {
            await board.remove(keys: gone)
        }
        if let chats = try? await background({ try source.chats(filter: .all) }) {
            await board.setBadge(Badge.count(chats))
        }
    }
}
