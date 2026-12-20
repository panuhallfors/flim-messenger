// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What a poll needs from the core (decision 016).
public protocol PollSource: Sendable {
    func poll(messageId: Int64) throws -> PollView?
    func vote(messageId: Int64, choices: [UInt32]) throws
    func closePoll(messageId: Int64) throws
}

extension Core: PollSource {}

/// A poll on the screen: how it stands, and the user's votes.
@MainActor
@Observable
public final class PollModel {
    public let messageID: Int64
    public private(set) var view: PollView?
    public private(set) var failed = false
    private let source: any PollSource

    public init(messageID: Int64, source: any PollSource) {
        self.messageID = messageID
        self.source = source
    }

    public func load() async {
        let (source, id) = (source, messageID)
        view = try? await background { try source.poll(messageId: id) }
    }

    /// The chosen positions after the user taps one: a single-choice poll takes
    /// the tapped one (or none if it was chosen already); a multiple-choice poll toggles it.
    public nonisolated static func choices(afterTapping position: Int, in view: PollView) -> [UInt32] {
        let mine = view.options.enumerated().filter { $0.element.mine }.map { UInt32($0.offset) }
        let tapped = UInt32(position)
        if view.allowMultiple {
            return mine.contains(tapped) ? mine.filter { $0 != tapped } : (mine + [tapped]).sorted()
        }
        return mine == [tapped] ? [] : [tapped]
    }

    public func tap(_ position: Int) async {
        guard let view, !view.closed, view.options.indices.contains(position) else { return }
        let choices = Self.choices(afterTapping: position, in: view)
        let (source, id) = (source, messageID)
        do {
            try await background { try source.vote(messageId: id, choices: choices) }
            failed = false
        } catch {
            failed = true
        }
        await load()
    }

    /// Only the author closes a poll, and only an open one.
    public func close() async {
        let (source, id) = (source, messageID)
        _ = try? await background { try source.closePoll(messageId: id) }
        await load()
    }

    /// A share of the people who voted, 0 to 1, for the bar of a choice.
    public nonisolated static func share(of option: PollOption, in view: PollView) -> Double {
        view.voters == 0 ? 0 : Double(option.voters.count) / Double(view.voters)
    }
}

/// A poll being written (decision 016): a question and 2 to 10 choices.
public struct PollDraft: Equatable, Sendable {
    public static let mostOptions = 10
    public static let mostLength = 100
    public var question = ""
    public var options = ["", ""]
    public var allowMultiple = false

    public init() {}

    /// The choices that have text.
    public var filledOptions: [String] {
        options.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
    }

    public var canAddOption: Bool { options.count < Self.mostOptions }

    public var canSend: Bool {
        let question = question.trimmingCharacters(in: .whitespacesAndNewlines)
        let filled = filledOptions
        return !question.isEmpty && question.count <= Self.mostLength
            && filled.count >= 2 && filled.allSatisfy { $0.count <= Self.mostLength }
    }

    public mutating func addOption() { if canAddOption { options.append("") } }

    /// A choice goes, but two stay.
    public mutating func removeOption(at index: Int) {
        guard options.count > 2, options.indices.contains(index) else { return }
        options.remove(at: index)
    }
}

/// What a contact card needs from the core (decision 016).
public protocol CardSource: Sendable {
    func contactCard(messageId: Int64) throws -> ContactCard?
}

extension Core: CardSource {}

/// A contact card in a chat: the name and numbers, to call or to keep in Contacts.
@MainActor
@Observable
public final class CardModel {
    public private(set) var card: ContactCard?
    private let source: any CardSource
    private let messageID: Int64

    public init(messageID: Int64, source: any CardSource) {
        self.messageID = messageID
        self.source = source
    }

    public func load() async {
        let (source, id) = (source, messageID)
        card = (try? await background { try source.contactCard(messageId: id) }) ?? nil
    }

    /// The name as written on the card.
    public var name: String {
        guard let card else { return "" }
        return [card.givenName, card.familyName].filter { !$0.isEmpty }.joined(separator: " ")
    }
}

/// What forwarding needs from the core (decision 012).
public protocol ForwardSource: Sendable {
    func chats(filter: ChatFilter) throws -> [ChatSummary]
    func title(chatId: String) throws -> Title
    func forwardMessage(messageId: Int64, chatId: String) throws -> StoredMessage
    func sendWaiting() throws
}

extension Core: ForwardSource {}

/// Choosing the chats a message goes to.
@MainActor
@Observable
public final class ForwardModel {
    public struct Candidate: Identifiable, Equatable, Sendable {
        public let id: String
        public let name: DisplayName
    }

    public private(set) var candidates: [Candidate] = []
    public private(set) var chosen: Set<String> = []
    public private(set) var sent = false
    public private(set) var failed = false
    private let source: any ForwardSource
    private let messageIDs: [Int64]

    public init(messageIDs: [Int64], source: any ForwardSource) {
        self.messageIDs = messageIDs
        self.source = source
    }

    public var canSend: Bool { !chosen.isEmpty && !sent }

    public func load() async {
        let source = source
        let found: [Candidate] = (try? await background {
            try source.chats(filter: .all)
                .filter { !$0.request }
                .compactMap { summary -> Candidate? in
                    guard let title = try? source.title(chatId: summary.chatId) else { return nil }
                    return Candidate(id: summary.chatId, name: DisplayName(title, noteToSelf: summary.noteToSelf))
                }
        }) ?? []
        candidates = found
    }

    public func toggle(_ id: String) {
        if chosen.contains(id) { chosen.remove(id) } else { chosen.insert(id) }
    }

    /// Writes each message to each chosen chat, in the order they were in, and sends them.
    public func send() async {
        guard canSend else { return }
        let (source, ids) = (source, messageIDs)
        // A chat that got all its copies is done, so a second try does not repeat it.
        for chat in chosen.sorted() {
            do {
                try await background { for id in ids { _ = try source.forwardMessage(messageId: id, chatId: chat) } }
                chosen.remove(chat)
            } catch {
                failed = true
                _ = try? await background { try source.sendWaiting() }
                return
            }
        }
        sent = true
        failed = false
        _ = try? await background { try source.sendWaiting() }
    }
}

extension MessageRules {
    /// Text, files and contact cards go on; a poll, what is seen once, what
    /// was deleted, and what failed or is still going do not.
    public static func canForward(_ message: StoredMessage) -> Bool {
        (message.kind == .text || message.kind == .contact) && !message.deleted && !message.viewOnce
            && [.sent, .delivered, .read].contains(message.state)
            && (message.outgoing || message.state == .sent)
            && !message.attachments.contains { $0.state != .present }
    }
}
