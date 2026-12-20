// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What the app's root needs from the core.
public protocol AppCore: Sendable {
    func linkState() throws -> LinkState
    func started() throws
    func nextExpiry() throws -> UInt64?
    func unlink() throws
    func deleteEverything() throws
    func contacts() throws -> [Contact]
    func chats(filter: ChatFilter) throws -> [ChatSummary]
}

extension Core: AppCore {}

/// Where the app is: not linked, linked, or removed from Signal's list elsewhere (decision 009).
@MainActor
@Observable
public final class AppModel {
    public enum Phase: Equatable, Sendable {
        case starting
        case needsLinking
        case linked
        /// Signal removed this device. Chats can be read, not written to.
        case unlinkedElsewhere
    }

    public private(set) var phase = Phase.starting
    /// Set when unlinking could not tell Signal: "check Signal's list of linked devices".
    public private(set) var signalNotTold = false
    public private(set) var failure: String?

    public let changes: ChangeCenter
    private let core: any AppCore
    private let eraseKey: @Sendable () -> Void
    private let now: @Sendable () -> Date

    public init(
        core: any AppCore, changes: ChangeCenter = ChangeCenter(), eraseKey: @escaping @Sendable () -> Void = {},
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.core = core
        self.changes = changes
        self.eraseKey = eraseKey
        self.now = now
    }

    /// Once at each start of the app, never from the notification extension: it
    /// removes copies left open and ends view-once messages.
    public func start() async {
        let core = core
        _ = try? await background { try core.started() }
        await refresh()
    }

    public func refresh() async {
        let core = core
        let state = try? await background { try core.linkState() }
        switch state {
        case .linked: phase = .linked
        case .unlinked: phase = .unlinkedElsewhere
        case .notLinked, nil: phase = .needsLinking
        }
    }

    /// Linking has finished: show the chats.
    public func linked() {
        phase = .linked
        changes.post()
    }

    /// Settings › Unlink this device: removes this device from Signal and
    /// erases everything, also when Signal cannot be told.
    public func unlink() async {
        let core = core
        do {
            try await background { try core.unlink() }
            signalNotTold = false
        } catch {
            signalNotTold = true
        }
        eraseKey()
        phase = .needsLinking
        changes.post()
    }

    /// "Delete everything" on the banner of a device Signal has removed.
    public func deleteEverything() async {
        let core = core
        do {
            try await background { try core.deleteEverything() }
        } catch {
            failure = String(describing: error)
        }
        eraseKey()
        phase = .needsLinking
        changes.post()
    }

    /// "Link again" on the banner: the link screens start, and chats stay if it
    /// is the same account (decision 009).
    public func linkAgain() {
        phase = .needsLinking
    }

    public func acknowledgeSignalNotTold() { signalNotTold = false }

    /// How long until the next message is due to disappear, for scheduling a
    /// look. `nil` when none is.
    public func untilNextExpiry() async -> Duration? {
        let core = core
        guard let at = try? await background({ try core.nextExpiry() }) else { return nil }
        let due = Date(timeIntervalSince1970: Double(at) / 1000)
        return .seconds(max(due.timeIntervalSince(now()), 0) + 0.2)
    }
}
