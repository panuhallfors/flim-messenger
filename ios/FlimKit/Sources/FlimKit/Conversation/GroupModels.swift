// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What changing a group needs from the core (decision 014).
public protocol GroupSource: Sendable {
    func createGroup(group: NewGroup) throws -> CreatedGroup
    func groupPicture(chatId: String) throws -> Data?
    func groupSetTitle(chatId: String, title: String) throws
    func groupSetDescription(chatId: String, text: String) throws
    func groupSetPicture(chatId: String, picture: Data?) throws
    func groupSetTimer(chatId: String, seconds: UInt32) throws
    func groupAddMembers(chatId: String, people: [String]) throws -> AddedMembers
    func groupRemove(chatId: String, person: String) throws
    func groupSetAdmin(chatId: String, person: String, admin: Bool) throws
    func groupSetWhoCanEditDetails(chatId: String, who: Who) throws
    func groupSetWhoCanAddMembers(chatId: String, who: Who) throws
    func groupSetAnnouncementsOnly(chatId: String, on: Bool) throws
    func groupSetLink(chatId: String, who: Who) throws
    func groupResetLink(chatId: String) throws
    func groupLink(chatId: String) throws -> String?
    func groupApprove(chatId: String, person: String) throws
    func groupDeny(chatId: String, person: String) throws
    func leaveGroup(chatId: String) throws
    func groupJoinInfo(link: String) throws -> JoinInfo
    func joinGroup(link: String) throws -> Joined
}

extension Core: GroupSource {}

/// Why a group change did not happen, for a line under the screen.
public enum GroupFailure: Equatable, Sendable {
    /// The group's rules do not let the user do it.
    case notAllowed
    /// The server or the connection did not take it. Nothing changed.
    case notDone
}

/// What a person may change in a group, and what they ask for (board S41).
@MainActor
@Observable
public final class GroupEditModel {
    public let chatID: String
    public private(set) var failure: GroupFailure?
    /// The link to share, when it is on.
    public private(set) var link: String?
    /// People who could only be invited, since their profile key is not known.
    public private(set) var invited: [String] = []
    /// People who were not added because a change failed after others went through.
    public private(set) var notAdded: [String] = []
    public private(set) var picture: Data?
    public private(set) var left = false
    private let source: any GroupSource

    public init(chatID: String, source: any GroupSource) {
        self.chatID = chatID
        self.source = source
    }

    public func loadPicture() async {
        let (source, id) = (source, chatID)
        picture = (try? await background { try source.groupPicture(chatId: id) }) ?? nil
    }

    public func loadLink() async {
        let (source, id) = (source, chatID)
        link = (try? await background { try source.groupLink(chatId: id) }) ?? nil
    }

    private func run(_ change: @escaping @Sendable (any GroupSource, String) throws -> Void) async -> Bool {
        let (source, id) = (source, chatID)
        do {
            try await background { try change(source, id) }
            failure = nil
            return true
        } catch let error as FlimCoreBindings.Error {
            if case .NotAllowed = error { failure = .notAllowed } else { failure = .notDone }
            return false
        } catch {
            failure = .notDone
            return false
        }
    }

    @discardableResult public func rename(_ title: String) async -> Bool {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return false }
        return await run { try $0.groupSetTitle(chatId: $1, title: trimmed) }
    }

    @discardableResult public func describe(_ text: String) async -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return await run { try $0.groupSetDescription(chatId: $1, text: trimmed) }
    }

    @discardableResult public func setPicture(_ data: Data?) async -> Bool {
        let done = await run { try $0.groupSetPicture(chatId: $1, picture: data) }
        if done { picture = data }
        return done
    }

    @discardableResult public func setTimer(_ seconds: UInt32) async -> Bool {
        await run { try $0.groupSetTimer(chatId: $1, seconds: seconds) }
    }

    @discardableResult public func add(_ people: [String]) async -> Bool {
        guard !people.isEmpty else { return false }
        let (source, id) = (source, chatID)
        do {
            let added = try await background { try source.groupAddMembers(chatId: id, people: people) }
            invited = added.invited
            notAdded = added.left
            // Some went through and the rest did not: say so, and who is left.
            failure = added.left.isEmpty ? nil : .notDone
            return added.left.isEmpty
        } catch let error as FlimCoreBindings.Error {
            if case .NotAllowed = error { failure = .notAllowed } else { failure = .notDone }
            return false
        } catch {
            failure = .notDone
            return false
        }
    }

    @discardableResult public func remove(_ person: String) async -> Bool {
        await run { try $0.groupRemove(chatId: $1, person: person) }
    }

    @discardableResult public func setAdmin(_ person: String, _ admin: Bool) async -> Bool {
        await run { try $0.groupSetAdmin(chatId: $1, person: person, admin: admin) }
    }

    @discardableResult public func setWhoCanEditDetails(_ who: Who) async -> Bool {
        await run { try $0.groupSetWhoCanEditDetails(chatId: $1, who: who) }
    }

    @discardableResult public func setWhoCanAddMembers(_ who: Who) async -> Bool {
        await run { try $0.groupSetWhoCanAddMembers(chatId: $1, who: who) }
    }

    @discardableResult public func setAnnouncementsOnly(_ on: Bool) async -> Bool {
        await run { try $0.groupSetAnnouncementsOnly(chatId: $1, on: on) }
    }

    /// Turns the link off (`nobody`), on for anyone, or on with an admin's approval.
    @discardableResult public func setLink(_ who: Who) async -> Bool {
        let done = await run { try $0.groupSetLink(chatId: $1, who: who) }
        if done { await loadLink() }
        return done
    }

    /// The old link stops working and a new one is shown.
    @discardableResult public func resetLink() async -> Bool {
        let done = await run { try $0.groupResetLink(chatId: $1) }
        if done { await loadLink() }
        return done
    }

    @discardableResult public func approve(_ person: String) async -> Bool {
        await run { try $0.groupApprove(chatId: $1, person: person) }
    }

    @discardableResult public func deny(_ person: String) async -> Bool {
        await run { try $0.groupDeny(chatId: $1, person: person) }
    }

    /// The last admin must pick another first; the core refuses until then.
    @discardableResult public func leave() async -> Bool {
        let done = await run { try $0.leaveGroup(chatId: $1) }
        if done { left = true }
        return done
    }

    /// Whether the link is on, from the group's access rule.
    public static func linkIsOn(_ state: GroupState?) -> Bool { state.map { $0.linkAccess != .nobody } ?? false }
}

/// Making a group (boards S13 and S14): people, then name, picture, description and timer.
@MainActor
@Observable
public final class GroupCreateModel {
    public static let mostTitleLength = 32
    public var title = ""
    public var description = ""
    public var picture: Data?
    public var timer: UInt32 = 0
    public private(set) var chosen: [String] = []
    public private(set) var creating = false
    public private(set) var created: CreatedGroup?
    public private(set) var failed = false
    private let source: any GroupSource

    public init(source: any GroupSource) { self.source = source }

    public func toggle(_ person: String) {
        if let index = chosen.firstIndex(of: person) { chosen.remove(at: index) } else { chosen.append(person) }
    }

    /// A group needs a name; Signal allows a group of one other person and the user.
    public var canCreate: Bool {
        !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && title.count <= Self.mostTitleLength && !chosen.isEmpty && !creating
    }

    @discardableResult public func create() async -> Bool {
        guard canCreate else { return false }
        creating = true
        defer { creating = false }
        let group = NewGroup(
            title: title.trimmingCharacters(in: .whitespacesAndNewlines),
            description: description.trimmingCharacters(in: .whitespacesAndNewlines), picture: picture, members: chosen, timer: timer)
        let source = source
        do {
            created = try await background { try source.createGroup(group: group) }
            failed = false
            return true
        } catch {
            failed = true
            return false
        }
    }
}

/// A group link opened (decision 014): what the group is, then join or ask.
@MainActor
@Observable
public final class GroupJoinModel {
    public enum Outcome: Equatable, Sendable {
        case joined(chatID: String)
        case asked
    }

    public nonisolated let link: String
    public private(set) var info: JoinInfo?
    public private(set) var outcome: Outcome?
    public private(set) var failed = false
    public private(set) var working = false
    private let source: any GroupSource

    public init(link: String, source: any GroupSource) {
        self.link = link
        self.source = source
    }

    /// Whether a piece of text holds a Signal group link.
    public nonisolated static func containsLink(_ text: String) -> String? {
        text.split(whereSeparator: { $0.isWhitespace }).map(String.init).first { $0.hasPrefix("https://signal.group/") }
    }

    public func load() async {
        let (source, link) = (source, link)
        do {
            info = try await background { try source.groupJoinInfo(link: link) }
            failed = false
        } catch {
            failed = true
        }
    }

    /// The button says "Ask to join" where an admin must approve, and nothing while the request waits.
    public var canJoin: Bool { info.map { !$0.waiting } ?? false }

    public func join() async {
        guard canJoin, !working else { return }
        working = true
        defer { working = false }
        let (source, link) = (source, link)
        do {
            switch try await background({ try source.joinGroup(link: link) }) {
            case .member(let chatId): outcome = .joined(chatID: chatId)
            case .asked: outcome = .asked
            }
            failed = false
        } catch {
            failed = true
        }
    }
}
