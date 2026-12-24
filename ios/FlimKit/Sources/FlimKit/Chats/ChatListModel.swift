// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What the chat list needs from the core.
public protocol ChatListSource: Sendable {
    func chats(filter: ChatFilter) throws -> [ChatSummary]
    func title(chatId: String) throws -> Title
    func briefView(messageId: Int64) throws -> BriefView
    func hasRequests() throws -> Bool
    func search(text: String, limit: UInt32) throws -> SearchResults
    func contacts() throws -> [Contact]
    func messagesRead(chatId: String, upTo: UInt64) throws
    func deleteRequest(chatId: String) throws
    func deleteChatForMe(chatId: String) throws
    func syncState() throws -> SyncState
    func group(chatId: String) throws -> GroupState?
    func ownId() throws -> String?
}

extension Core: ChatListSource {}

/// The home screen (decision 010): one list, filters, search and new chat.
@MainActor
@Observable
public final class ChatListModel {
    public enum Filter: Equatable, Sendable, CaseIterable {
        case unread, groups, requests

        var core: ChatFilter {
            switch self {
            case .unread: .unread
            case .groups: .groups
            case .requests: .requests
            }
        }
    }

    public private(set) var rows: [ChatRow] = []
    public private(set) var hasRequests = false
    /// One filter at a time; choosing it again clears it.
    public private(set) var filter: Filter?
    public private(set) var loaded = false
    public private(set) var failure: String?
    /// Where the first sync after linking is.
    public private(set) var sync = SyncState.done

    private let source: any ChatListSource
    private let labeler: TimeLabeler
    private var names: [String: DisplayName] = [:]

    public init(source: any ChatListSource, labeler: TimeLabeler = TimeLabeler()) {
        self.source = source
        self.labeler = labeler
    }

    /// The filter pills to show: Requests only when there are any.
    public var visibleFilters: [Filter] {
        Filter.allCases.filter { $0 != .requests || hasRequests || filter == .requests }
    }

    public func toggle(_ chosen: Filter) async {
        filter = filter == chosen ? nil : chosen
        await reload()
    }

    /// With nothing to show: "New messages will appear here", and older ones are in Signal.
    public var isEmpty: Bool { loaded && rows.isEmpty }

    /// Still syncing, with nothing in the list but Note to Self.
    public var isJustLinked: Bool {
        loaded && sync != .done && filter == nil && rows.allSatisfy { $0.name == .noteToSelf }
    }

    /// Reads the list again until the first sync is done, so that it is seen to
    /// end, and to take long.
    public func followSync(every interval: Duration = .seconds(2)) async {
        while !Task.isCancelled {
            await reload()
            if failure == nil, sync == .done { return }
            try? await Task.sleep(for: interval)
        }
    }

    public func reload() async {
        let source = source
        let labeler = labeler
        let filter = filter
        let initialNames = names
        do {
            let result = try await background { () -> (rows: [ChatRow], requests: Bool, names: [String: DisplayName], sync: SyncState) in
                var known = initialNames
                let summaries = try source.chats(filter: filter?.core ?? .all)
                var rows: [ChatRow] = []
                for summary in summaries {
                    var sender: DisplayName?
                    if let latest = summary.latest, summary.chatId.hasPrefix("g:"), !latest.outgoing, latest.kind == .text {
                        let id = ChatKind.chatID(forPerson: latest.sender)
                        if let name = known[id] {
                            sender = name
                        } else if let title = try? source.title(chatId: id) {
                            sender = DisplayName(title)
                            known[id] = sender
                        }
                    }
                    var voiceTitle: String?
                    if let latest = summary.latest, AttachmentSummary.of(latest) == .voiceMessage, !summary.request {
                        voiceTitle = try? source.briefView(messageId: latest.id).title
                    }
                    var row = ChatRow.make(summary, senderName: sender, voiceTitle: voiceTitle, labeler: labeler)
                    // A group nothing has been said in yet shows who is in it.
                    if row.preview == .empty, row.kind == .group, let group = try source.group(chatId: summary.chatId) {
                        let own = try source.ownId()
                        let others = group.members.filter { $0.id != own }
                        // Three names, or two and how many more.
                        let shown = others.count > 3 ? 2 : others.count
                        let names = others.prefix(shown).map { member -> DisplayName in
                            let id = ChatKind.chatID(forPerson: member.id)
                            if let name = known[id] { return name }
                            guard let title = try? source.title(chatId: id) else { return .unknown }
                            let name = DisplayName(title)
                            // An unknown name may still arrive with the sync.
                            if name != .unknown { known[id] = name }
                            return name
                        }
                        row.preview = .members(names, you: others.count < group.members.count, more: others.count - shown)
                    }
                    rows.append(row)
                }
                return (rows, try source.hasRequests(), known, try source.syncState())
            }
            rows = result.rows
            hasRequests = result.requests
            names = result.names
            sync = result.sync
            failure = nil
            // The filter is gone when its last chat is: show the whole list.
            if filter == .requests, !hasRequests {
                self.filter = nil
                loaded = true
                return await reload()
            }
        } catch {
            failure = String(describing: error)
        }
        loaded = true
    }

    /// Mark as read, from the menu on a row.
    public func markRead(_ row: ChatRow) async {
        let source = source
        let now = UInt64(Date().timeIntervalSince1970 * 1000)
        _ = try? await background { try source.messagesRead(chatId: row.id, upTo: now) }
        await reload()
    }

    /// Delete, from the menu on a row: a request is refused for good; any other
    /// chat is emptied here and on the user's other devices, and comes back
    /// when someone writes again (decisions 010 and 012).
    public func delete(_ row: ChatRow) async {
        let source = source
        if row.isRequest {
            _ = try? await background { try source.deleteRequest(chatId: row.id) }
        } else {
            _ = try? await background { try source.deleteChatForMe(chatId: row.id) }
        }
        await reload()
    }
}

/// Search: people, groups and messages, on the phone (decision 010).
@MainActor
@Observable
public final class SearchModel {
    public struct Results: Equatable, Sendable {
        public var contacts: [ContactRow] = []
        public var groups: [ChatRow] = []
        public var messages: [MessageHit] = []

        public var isEmpty: Bool { contacts.isEmpty && groups.isEmpty && messages.isEmpty }
    }

    public struct ContactRow: Identifiable, Equatable, Sendable {
        public var id: String
        public var name: DisplayName
        public var chatID: String { ChatKind.chatID(forPerson: id) }
    }

    public struct MessageHit: Identifiable, Equatable, Sendable {
        public var id: Int64
        public var chatID: String
        public var chatName: DisplayName
        public var body: String
        public var time: TimeLabeler.Label
    }

    public var text = ""
    public private(set) var results = Results()
    public private(set) var searched = false

    private let source: any ChatListSource
    private let labeler: TimeLabeler
    private var generation = 0

    public init(source: any ChatListSource, labeler: TimeLabeler = TimeLabeler()) {
        self.source = source
        self.labeler = labeler
    }

    /// Searches for what was typed; an answer that comes after newer typing is dropped.
    public func update(_ newText: String) async {
        text = newText
        generation += 1
        let mine = generation
        let query = newText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !query.isEmpty else {
            results = Results()
            searched = false
            return
        }
        let source = source
        let labeler = labeler
        let found = try? await background { () -> Results in
            let raw = try source.search(text: query, limit: 50)
            var results = Results()
            results.contacts = raw.contacts.map { ContactRow(id: $0.id, name: DisplayName(Title(name: $0.name, number: $0.number))) }
            for chat in raw.groups {
                let title = (try? source.title(chatId: chat)) ?? Title(name: nil, number: nil)
                results.groups.append(
                    ChatRow.make(
                        ChatSummary(
                            chatId: chat, title: title, noteToSelf: false, activity: 0, latest: nil, draft: nil, unread: 0,
                            markedUnread: false, pinned: false, muted: false, request: false), labeler: labeler))
            }
            for message in raw.messages {
                let title = (try? source.title(chatId: message.chatId)) ?? Title(name: nil, number: nil)
                results.messages.append(
                    MessageHit(
                        id: message.id, chatID: message.chatId, chatName: DisplayName(title), body: message.body,
                        time: labeler.label(forMilliseconds: message.sentAt)))
            }
            return results
        }
        guard mine == generation, let found else { return }
        results = found
        searched = true
    }

    public func clear() {
        generation += 1
        text = ""
        results = Results()
        searched = false
    }
}
