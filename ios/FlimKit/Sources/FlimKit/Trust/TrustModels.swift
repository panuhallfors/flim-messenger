// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What requests, blocking and safety numbers need from the core (decision 015).
public protocol TrustSource: Sendable {
    func chats(filter: ChatFilter) throws -> [ChatSummary]
    func acceptRequest(chatId: String) throws
    func deleteRequest(chatId: String) throws
    func block(chatId: String) throws
    func unblock(chatId: String) throws
    func isBlocked(chatId: String) throws -> Bool
    func blocked() throws -> [Blocked]
    func title(chatId: String) throws -> Title
    func safetyNumber(chatId: String) throws -> SafetyNumber?
    func compareSafetyNumber(chatId: String, scanned: Data) throws -> Bool
    func setVerified(chatId: String, verified: Bool) throws
    func isVerified(chatId: String) throws -> Bool
    func needsConfirmation(chatId: String) throws -> Bool
    func confirmSafetyNumberChange(chatId: String) throws
}

extension Core: TrustSource {}

/// What a chat is, as far as trust goes: it decides what replaces the composer.
public enum ChatTrust: Equatable, Sendable {
    case normal
    /// Waiting for approval: explanation, Block, Delete, Accept (board S16).
    case request
    /// "You blocked this person" and Unblock.
    case blocked
}

/// A message request or a blocked chat (decision 015).
@MainActor
@Observable
public final class TrustModel {
    public let chatID: String
    public private(set) var state = ChatTrust.normal
    public private(set) var failure: String?
    /// After Delete or Block of a request the chat is gone from the list.
    public private(set) var finished = false

    private let source: any TrustSource

    public init(chatID: String, source: any TrustSource) {
        self.chatID = chatID
        self.source = source
    }

    public func load() async {
        let source = source
        let chatID = chatID
        let result = try? await background { () -> ChatTrust in
            if try source.isBlocked(chatId: chatID) { return .blocked }
            if try source.chats(filter: .requests).contains(where: { $0.chatId == chatID }) { return .request }
            return .normal
        }
        state = result ?? .normal
    }

    public func accept() async { await act(.normal) { try $0.acceptRequest(chatId: $1) } }

    /// The chat of a deleted request goes from the list.
    public func deleteRequest() async {
        await act(.normal, closes: true) { try $0.deleteRequest(chatId: $1) }
    }

    /// Blocking a request: the chat stays, blocked.
    public func block() async { await act(.blocked) { try $0.block(chatId: $1) } }

    /// Unblocking asks first, and says that the person can write and call again (decision 015).
    public func unblock() async { await act(.normal) { try $0.unblock(chatId: $1) } }

    private func act(
        _ next: ChatTrust, closes: Bool = false, _ work: @escaping @Sendable (any TrustSource, String) throws -> Void
    ) async {
        let source = source
        let chatID = chatID
        do {
            try await background { try work(source, chatID) }
            state = next
            finished = closes
            failure = nil
        } catch {
            failure = String(describing: error)
        }
    }
}

/// The safety number of a person (board S42): sixty digits and a code to scan.
@MainActor
@Observable
public final class SafetyNumberModel {
    public enum Comparison: Equatable, Sendable {
        case match
        case mismatch
    }

    public let chatID: String
    public private(set) var digits: [String] = []
    public private(set) var code: Data?
    public private(set) var verified = false
    public private(set) var comparison: Comparison?
    /// No conversation yet, so there is nothing to compare.
    public private(set) var unavailable = false

    private let source: any TrustSource

    public init(chatID: String, source: any TrustSource) {
        self.chatID = chatID
        self.source = source
    }

    /// Twelve groups of five digits, as Signal shows them.
    nonisolated public static func groups(_ digits: String) -> [String] {
        let clean = digits.filter(\.isNumber)
        return stride(from: 0, to: clean.count, by: 5).map { start in
            let from = clean.index(clean.startIndex, offsetBy: start)
            let to = clean.index(from, offsetBy: min(5, clean.count - start))
            return String(clean[from..<to])
        }
    }

    public func load() async {
        let source = source
        let chatID = chatID
        let loaded = try? await background { (try source.safetyNumber(chatId: chatID), try source.isVerified(chatId: chatID)) }
        guard let (number, isVerified) = loaded else { return }
        unavailable = number == nil
        digits = number.map { Self.groups($0.digits) } ?? []
        code = number?.code
        verified = isVerified
    }

    /// "Scan their code": a match marks the person as verified, a mismatch is said clearly.
    public func compare(scanned: Data) async {
        let source = source
        let chatID = chatID
        let matched = (try? await background { try source.compareSafetyNumber(chatId: chatID, scanned: scanned) }) ?? false
        comparison = matched ? .match : .mismatch
        if matched { verified = true }
    }

    /// The verified mark can be cleared (or set by hand).
    public func setVerified(_ value: Bool) async {
        let source = source
        let chatID = chatID
        if (try? await background { try source.setVerified(chatId: chatID, verified: value) }) != nil { verified = value }
    }
}

/// The list of blocked people and groups (Settings › Privacy › Blocked).
@MainActor
@Observable
public final class BlockedListModel {
    public struct Entry: Identifiable, Equatable, Sendable {
        public var id: String
        public var name: DisplayName
        public var isGroup: Bool
        /// A phone number with no chat cannot be opened.
        public var chatID: String?
    }

    public private(set) var people: [Entry] = []
    public private(set) var groups: [Entry] = []
    public private(set) var loaded = false

    private let source: any TrustSource

    public init(source: any TrustSource) { self.source = source }

    public var count: Int { people.count + groups.count }
    public var isEmpty: Bool { loaded && count == 0 }

    public func load() async {
        let source = source
        let result = try? await background { () -> [Entry] in
            try source.blocked().map { item in
                let isGroup = item.kind == "group"
                let title: Title
                if let chat = item.chatId, let found = try? source.title(chatId: chat) {
                    title = found
                } else {
                    title = Title(name: nil, number: item.kind == "number" ? item.value : nil)
                }
                return Entry(id: "\(item.kind):\(item.value)", name: DisplayName(title), isGroup: isGroup, chatID: item.chatId)
            }
        }
        guard let entries = result else { return }
        func sorted(_ list: [Entry]) -> [Entry] {
            list.sorted { Self.text($0).localizedCaseInsensitiveCompare(Self.text($1)) == .orderedAscending }
        }
        people = sorted(entries.filter { !$0.isGroup })
        groups = sorted(entries.filter(\.isGroup))
        loaded = true
    }

    private static func text(_ entry: Entry) -> String {
        if case .text(let text) = entry.name { return text }
        return ""
    }

    public func unblock(_ entry: Entry) async {
        guard let chat = entry.chatID else { return }
        let source = source
        _ = try? await background { try source.unblock(chatId: chat) }
        await load()
    }
}

/// Sending to someone whose safety number changed needs a confirmation first.
public enum SendConfirmation {
    public static func needed(chatID: String, source: any TrustSource) async -> Bool {
        (try? await background { try source.needsConfirmation(chatId: chatID) }) ?? false
    }

    public static func confirm(chatID: String, source: any TrustSource) async {
        _ = try? await background { try source.confirmSafetyNumberChange(chatId: chatID) }
    }
}
