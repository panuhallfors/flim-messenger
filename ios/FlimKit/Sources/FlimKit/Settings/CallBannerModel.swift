// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol CallSource: Sendable {
    func ringingCalls() throws -> [Ringing]
    func chats(filter: ChatFilter) throws -> [ChatSummary]
}

extension Core: CallSource {}

/// The quiet banner over any screen while a call rings (decision 018). It makes
/// no sound, can be dismissed, and never offers to answer: Flim cannot.
@MainActor
@Observable
public final class CallBannerModel {
    public struct Banner: Equatable, Sendable {
        public var chatID: String
        public var name: DisplayName
        public var kind: CallKind
        public var since: UInt64

        /// The string-catalog key and its argument, so that the app words it.
        public var key: String { kind == .group ? "call.banner.group %@" : "call.banner.person %@" }
    }

    public private(set) var banner: Banner?
    private var dismissed: Set<String> = []
    private let source: any CallSource

    public init(source: any CallSource) { self.source = source }

    /// Looks again; called when something changed and now and then while the app is open.
    public func refresh() async {
        let source = source
        let loaded = await (try? background { () -> ([Ringing], [ChatSummary]) in (try source.ringingCalls(), try source.chats(filter: .all)) })
        guard let (ringing, chats) = loaded else { return }
        // A dismissed call stays away until it has stopped ringing.
        dismissed = dismissed.intersection(ringing.map(Self.mark))
        guard let call = ringing.filter({ !dismissed.contains(Self.mark($0)) }).max(by: { $0.since < $1.since }) else {
            banner = nil
            return
        }
        let summary = chats.first { $0.chatId == call.chatId }
        let name = summary.map { DisplayName($0.title, noteToSelf: $0.noteToSelf) } ?? .unknown
        banner = Banner(chatID: call.chatId, name: name, kind: call.kind, since: call.since)
    }

    public func dismiss() {
        guard let banner else { return }
        dismissed.insert("\(banner.chatID)/\(banner.since)")
        self.banner = nil
    }

    private static func mark(_ call: Ringing) -> String { "\(call.chatId)/\(call.since)" }
}
