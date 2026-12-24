// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What the info screens of a person and a group need (boards S40 and S41).
public protocol ChatInfoSource: Sendable {
    func title(chatId: String) throws -> Title
    func group(chatId: String) throws -> GroupState?
    func groupPermissions(chatId: String) throws -> Permissions?
    func isVerified(chatId: String) throws -> Bool
    func isBlocked(chatId: String) throws -> Bool
    func shared(chatId: String, kind: SharedKind, limit: UInt32) throws -> [StoredMessage]
    func ownId() throws -> String?
}

extension Core: ChatInfoSource {}

@MainActor
@Observable
public final class ChatInfoModel {
    public struct Member: Identifiable, Equatable, Sendable {
        public var id: String
        public var name: DisplayName
        public var admin: Bool
        public var isYou: Bool
    }

    public let chatID: String
    public let kind: ChatKind
    public private(set) var name = DisplayName.unknown
    public private(set) var verified = false
    public private(set) var blocked = false
    public private(set) var description = ""
    public private(set) var timer: UInt32 = 0
    public private(set) var members: [Member] = []
    public private(set) var invited = 0
    public private(set) var requesting = 0
    public private(set) var permissions: Permissions?
    public private(set) var announcementsOnly = false
    /// The group as it stands, for the access rules and the link.
    public private(set) var state: GroupState?
    /// Those who have asked to join, and those who are invited, with names.
    public private(set) var requests: [Member] = []
    public private(set) var invitations: [Member] = []
    /// Counts for the row to the shared media, files and links.
    public private(set) var mediaCount = 0

    private let source: any ChatInfoSource

    public init(chatID: String, source: any ChatInfoSource) {
        self.chatID = chatID
        self.kind = ChatKind(chatID: chatID)
        self.source = source
    }

    public func load() async {
        let source = source
        let chatID = chatID
        let isGroup = kind == .group
        let loaded = try? await background { () -> (Title, GroupState?, Permissions?, Bool, Bool, Int, [String: Title], String?) in
            let title = try source.title(chatId: chatID)
            let group = isGroup ? try source.group(chatId: chatID) : nil
            var titles: [String: Title] = [:]
            let others = (group?.invited ?? []) + (group?.requesting ?? [])
            for id in (group?.members.map(\.id) ?? []) + others { titles[id] = try? source.title(chatId: ChatKind.chatID(forPerson: id)) }
            let media = try source.shared(chatId: chatID, kind: .media, limit: 500).count
            return (
                title, group, isGroup ? try source.groupPermissions(chatId: chatID) : nil,
                isGroup ? false : try source.isVerified(chatId: chatID), try source.isBlocked(chatId: chatID), media, titles,
                try source.ownId()
            )
        }
        guard let (title, group, newPermissions, isVerified, isBlocked, media, titles, own) = loaded else { return }
        name = DisplayName(title)
        verified = isVerified
        blocked = isBlocked
        mediaCount = media
        permissions = newPermissions
        if let group {
            description = group.description
            timer = group.timer
            invited = group.invited.count
            requesting = group.requesting.count
            announcementsOnly = group.announcementsOnly
            state = group
            let named = { (id: String) in Member(id: id, name: titles[id].map { DisplayName($0) } ?? .unknown, admin: false, isYou: id == own) }
            requests = group.requesting.map(named)
            invitations = group.invited.map(named)
            members = group.members.map { member in
                Member(id: member.id, name: titles[member.id].map { DisplayName($0) } ?? .unknown, admin: member.admin, isYou: member.id == own)
            }
            .sorted { lhs, rhs in
                if lhs.admin != rhs.admin { return lhs.admin }
                return Self.text(lhs).localizedCaseInsensitiveCompare(Self.text(rhs)) == .orderedAscending
            }
        }
    }

    /// Who sent this message, for the viewer: nil for the user.
    public func senderName(of message: StoredMessage) -> DisplayName? {
        if message.outgoing { return nil }
        if kind == .group { return members.first { $0.id == message.sender }?.name ?? .unknown }
        return name
    }

    private static func text(_ member: Member) -> String {
        if case .text(let text) = member.name { return text }
        return ""
    }
}
