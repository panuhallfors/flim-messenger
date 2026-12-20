// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What a conversation needs from the core.
public protocol ConversationSource: Sendable {
    func timeline(chatId: String, limit: UInt32, utcOffsetSeconds: Int32) throws -> Timeline
    func title(chatId: String) throws -> Title
    func ownId() throws -> String?
    func writeText(chatId: String, text: String, replyTo: Int64?, preview: Preview?) throws -> StoredMessage
    func sendWaiting() throws
    func retry(messageId: Int64) throws
    func edit(messageId: Int64, text: String) throws
    func react(messageId: Int64, emoji: String?) throws
    func deleteForEveryone(messageId: Int64) throws
    func messagesRead(chatId: String, upTo: UInt64) throws
    func draft(chatId: String) throws -> String?
    func setDraft(chatId: String, text: String) throws
    func previewOfLink(text: String) throws -> Preview?
    func settingsInForce() throws -> InForce
    func typing(chatId: String) throws -> [String]
    func sendTyping(chatId: String, started: Bool) throws
    func earlierVersions(messageId: Int64) throws -> [String]
    func receipts(messageId: Int64) throws -> [Receipt]
    func setTimer(chatId: String, seconds: UInt32) throws
    func group(chatId: String) throws -> GroupState?
    func groupPermissions(chatId: String) throws -> Permissions?
    func needsConfirmation(chatId: String) throws -> Bool
    func deleteMessageForMe(messageId: Int64) throws
    func writeLocation(chatId: String, latitude: Double, longitude: Double, replyTo: Int64?) throws -> StoredMessage
    func writePoll(chatId: String, question: String, options: [String], allowMultiple: Bool) throws -> StoredMessage
    func writeContact(chatId: String, card: ContactCard) throws -> StoredMessage
}

extension Core: ConversationSource {}

/// What the user may do with a message, from Signal's limits (decision 012).
public enum MessageRules {
    /// Signal lets a message be edited or deleted for everyone for a day after it was sent.
    public static let limit: TimeInterval = 24 * 3600

    public static func canEdit(_ message: StoredMessage, now: Date) -> Bool {
        message.outgoing && message.kind == .text && !message.deleted && !message.viewOnce
            && [.sent, .delivered, .read].contains(message.state) && within(message, now: now)
            && !message.attachments.contains { $0.voiceMessage }
    }

    public static func canDeleteForEveryone(_ message: StoredMessage, now: Date) -> Bool {
        message.outgoing && message.kind == .text && !message.deleted
            && [.sent, .delivered, .read].contains(message.state) && within(message, now: now)
    }

    private static func within(_ message: StoredMessage, now: Date) -> Bool {
        now.timeIntervalSince(Date(timeIntervalSince1970: Double(message.sentAt) / 1000)) < limit
    }
}

/// A chat open on the screen (decisions 011 and 012).
@MainActor
@Observable
public final class ConversationModel {
    public let chatID: String
    public let kind: ChatKind
    public private(set) var title = DisplayName.unknown
    public private(set) var items: [TimelineItem] = []
    /// Where to open: the first unread message, otherwise the end.
    public private(set) var openAtItem: String?
    public private(set) var hasEarlier = false
    public private(set) var typingNames: [String] = []
    public private(set) var permissions: Permissions?
    public private(set) var members: Int?
    public private(set) var disappearingSeconds: UInt32 = 0
    public private(set) var failure: String?

    // The composer.
    public var text = "" { didSet { if text != oldValue { textChanged() } } }
    public private(set) var replyingTo: MessageItem?
    public private(set) var editing: MessageItem?
    public private(set) var linkPreview: Preview?
    /// The user took the preview away: none is fetched for this text again.
    private var previewDismissedFor: String?

    private let source: any ConversationSource
    private let labeler: TimeLabeler
    private let now: @Sendable () -> Date
    private var names: [String: DisplayName] = [:]
    private var ownID: String?
    private var limit: UInt32 = 60
    private var typingSent = false
    private var previewTask: Task<Void, Never>?
    private var draftTask: Task<Void, Never>?
    private var typingChain: Task<Void, Never>?
    private var restoringDraft = false

    public init(
        chatID: String, source: any ConversationSource, labeler: TimeLabeler = TimeLabeler(),
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.chatID = chatID
        self.kind = ChatKind(chatID: chatID)
        self.source = source
        self.labeler = labeler
        self.now = now
    }

    public var isGroup: Bool { kind == .group }

    /// A device Signal has removed can read but not write (decision 009).
    public var readOnly = false

    /// The composer is shown unless the group's rules keep the user from writing.
    public var canWrite: Bool { !readOnly && (permissions?.canSend ?? true) }

    // MARK: Loading

    public func load() async {
        let source = source
        let chatID = chatID
        let limit = limit
        let offset = Int32(labeler.calendar.timeZone.secondsFromGMT(for: now()))
        let known = names
        let isGroup = isGroup
        do {
            let loaded = try await background {
                () -> (Timeline, [String: DisplayName], DisplayName, String?, Permissions?, Int?, GroupState?) in
                let timeline = try source.timeline(chatId: chatID, limit: limit, utcOffsetSeconds: offset)
                var names = known
                for person in TimelineBuilder.people(in: timeline.entries, isGroup: isGroup) where names[person] == nil {
                    if let title = try? source.title(chatId: ChatKind.chatID(forPerson: person)) {
                        names[person] = DisplayName(title)
                    }
                }
                let title = DisplayName(try source.title(chatId: chatID))
                let group = isGroup ? try source.group(chatId: chatID) : nil
                let permissions = isGroup ? try source.groupPermissions(chatId: chatID) : nil
                return (timeline, names, title, try source.ownId(), permissions, group?.members.count, group)
            }
            let (timeline, newNames, newTitle, own, newPermissions, memberCount, group) = loaded
            names = newNames
            ownID = own
            title = newTitle
            permissions = newPermissions
            members = memberCount
            disappearingSeconds = group?.timer ?? disappearingSeconds
            let builder = TimelineBuilder(labeler: labeler, isGroup: isGroup, names: names, ownID: ownID)
            items = builder.items(timeline.entries)
            hasEarlier = timeline.moreBefore
            openAtItem = openingItem(timeline)
            failure = nil
        } catch {
            failure = String(describing: error)
        }
    }

    /// The first unread line if there is one, otherwise the last item.
    private func openingItem(_ timeline: Timeline) -> String? {
        if let unread = items.first(where: { $0.id == "unread" }) { return unread.id }
        return items.last?.id
    }

    public func loadEarlier() async {
        guard hasEarlier else { return }
        limit += 60
        await load()
    }

    /// Reads the draft kept for this chat, once, when it opens.
    public func restoreDraft() async {
        let source = source
        let chatID = chatID
        if let draft = try? await background({ try source.draft(chatId: chatID) }), !draft.isEmpty, text.isEmpty {
            restoringDraft = true
            text = draft
            restoringDraft = false
        }
    }

    /// The chat is on the screen: its messages are read, and the draft is kept
    /// on the way out (decision 011).
    public func markRead() async {
        let source = source
        let chatID = chatID
        let latest = items.compactMap { item -> UInt64? in
            if case .message(let message) = item { return message.message.sentAt }
            return nil
        }.max()
        guard let latest else { return }
        _ = try? await background { try source.messagesRead(chatId: chatID, upTo: latest) }
    }

    public func leave() async {
        previewTask?.cancel()
        draftTask?.cancel()
        let source = source
        let chatID = chatID
        let text = text
        let editing = editing != nil
        await typingChain?.value
        if typingSent {
            typingSent = false
            _ = try? await background { try source.sendTyping(chatId: chatID, started: false) }
        }
        if !editing { _ = try? await background { try source.setDraft(chatId: chatID, text: text) } }
    }

    // MARK: Writing

    private func textChanged() {
        guard !restoringDraft else { return }
        // Typing indicator: started once, stopped when the field is empty.
        let source = source
        let chatID = chatID
        let typing = !text.isEmpty
        if typing != typingSent {
            typingSent = typing
            // One after the other, so that "stopped" never overtakes "started".
            let previous = typingChain
            typingChain = Task {
                await previous?.value
                _ = try? await background { try source.sendTyping(chatId: chatID, started: typing) }
            }
        }
        if editing == nil {
            draftTask?.cancel()
            let text = text
            draftTask = Task {
                try? await Task.sleep(for: .milliseconds(400))
                guard !Task.isCancelled else { return }
                _ = try? await background { try source.setDraft(chatId: chatID, text: text) }
            }
        }
        refreshPreview()
    }

    /// Previews the first https link while writing, if previews are on.
    private func refreshPreview() {
        previewTask?.cancel()
        guard let link = Links.firstHTTPS(in: text) else {
            linkPreview = nil
            return
        }
        if previewDismissedFor == link || linkPreview?.url == link { return }
        let source = source
        let text = text
        previewTask = Task {
            try? await Task.sleep(for: .milliseconds(500))
            guard !Task.isCancelled else { return }
            let allowed = (try? await background { try source.settingsInForce().linkPreviews }) ?? false
            guard allowed, !Task.isCancelled else { return }
            let preview = try? await background { try source.previewOfLink(text: text) }
            guard !Task.isCancelled else { return }
            linkPreview = preview ?? nil
        }
    }

    public func removePreview() {
        previewDismissedFor = linkPreview?.url
        linkPreview = nil
    }

    public func reply(to item: MessageItem) {
        guard item.canReply else { return }
        editing = nil
        replyingTo = item
    }

    public func cancelReply() { replyingTo = nil }

    public func startEditing(_ item: MessageItem) {
        guard MessageRules.canEdit(item.message, now: now()) else { return }
        replyingTo = nil
        editing = item
        restoringDraft = true
        text = item.message.body
        restoringDraft = false
    }

    public func cancelEditing() {
        editing = nil
        text = ""
    }

    public var canSend: Bool { !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && canWrite }

    /// Sends the text, or saves the edit. Returns false when the user must first
    /// confirm a changed safety number (decision 015).
    @discardableResult
    public func send() async -> Bool {
        guard canSend else { return true }
        let source = source
        let chatID = chatID
        let body = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let replyID = replyingTo?.id
        let preview = linkPreview
        let editedID = editing?.id
        return await writeAndSend({
            if let editedID {
                try source.edit(messageId: editedID, text: body)
            } else {
                _ = try source.writeText(chatId: chatID, text: body, replyTo: replyID, preview: preview)
            }
        }, then: {
            self.text = ""
            self.replyingTo = nil
            self.editing = nil
            self.linkPreview = nil
            self.typingSent = false
        })
    }

    /// Sends a place as a link to a map (decision 016).
    @discardableResult
    public func sendLocation(latitude: Double, longitude: Double) async -> Bool {
        let (source, chatID, replyID) = (source, chatID, replyingTo?.id)
        return await writeAndSend({ _ = try source.writeLocation(chatId: chatID, latitude: latitude, longitude: longitude, replyTo: replyID) },
                                  then: { self.replyingTo = nil })
    }

    /// Sends a poll (decision 016).
    @discardableResult
    public func sendPoll(_ draft: PollDraft) async -> Bool {
        guard draft.canSend else { return true }
        let (source, chatID) = (source, chatID)
        let (question, options, multiple) = (draft.question.trimmingCharacters(in: .whitespacesAndNewlines), draft.filledOptions, draft.allowMultiple)
        return await writeAndSend({ _ = try source.writePoll(chatId: chatID, question: question, options: options, allowMultiple: multiple) }, then: {})
    }

    /// Sends a contact card (decision 016).
    @discardableResult
    public func sendContact(_ card: ContactCard) async -> Bool {
        let (source, chatID) = (source, chatID)
        return await writeAndSend({ _ = try source.writeContact(chatId: chatID, card: card) }, then: {})
    }

    /// Writes with the core, shows it, and sends it. A failure leaves "Try again" on the message.
    private func writeAndSend(_ write: @escaping @Sendable () throws -> Void, then done: () -> Void) async -> Bool {
        let source = source
        do {
            try await background(write)
            done()
            failure = nil
            await load()
            // Sending takes a connection.
            _ = try? await background { try source.sendWaiting() }
            await load()
            return true
        } catch let error as FlimCoreBindings.Error {
            if case .SafetyNumberChanged = error { return false }
            failure = String(describing: error)
            return true
        } catch {
            failure = String(describing: error)
            return true
        }
    }

    public func retry(_ item: MessageItem) async {
        let source = source
        _ = try? await background { try source.retry(messageId: item.id) }
        await load()
    }

    // MARK: On a message

    /// Reacting with the emoji the user already used takes the reaction away.
    public func react(_ emoji: String, on item: MessageItem) async {
        let source = source
        let mine = item.reactions.first { $0.mine }?.emoji
        let chosen: String? = mine == emoji ? nil : emoji
        _ = try? await background { try source.react(messageId: item.id, emoji: chosen) }
        await load()
    }

    /// Removes a message from this phone and the user's other devices only (decision 012).
    public func deleteForMe(_ item: MessageItem) async {
        let source = source
        _ = try? await background { try source.deleteMessageForMe(messageId: item.id) }
        await load()
    }

    public func deleteForEveryone(_ item: MessageItem) async {
        guard MessageRules.canDeleteForEveryone(item.message, now: now()) else { return }
        let source = source
        _ = try? await background { try source.deleteForEveryone(messageId: item.id) }
        await load()
    }

    public func earlierVersions(of item: MessageItem) async -> [String] {
        let source = source
        return (try? await background { try source.earlierVersions(messageId: item.id) }) ?? []
    }

    public func receipts(of item: MessageItem) async -> [Receipt] {
        let source = source
        return (try? await background { try source.receipts(messageId: item.id) }) ?? []
    }

    public func setTimer(seconds: UInt32) async {
        let source = source
        let chatID = chatID
        do {
            try await background { try source.setTimer(chatId: chatID, seconds: seconds) }
            disappearingSeconds = seconds
        } catch {
            failure = String(describing: error)
        }
        await load()
    }

    /// Who is typing, now.
    public func refreshTyping() async {
        let source = source
        let chatID = chatID
        let ids = (try? await background { try source.typing(chatId: chatID) }) ?? []
        typingNames = ids.compactMap { names[$0].flatMap { name -> String? in if case .text(let text) = name { text } else { nil } } }
    }

    /// A message by id, for jumping to a quoted message.
    public func item(withID id: Int64) -> MessageItem? {
        for case .message(let item) in items where item.id == id { return item }
        return nil
    }

    /// The message a quote points at, by author and time, or `nil` when it is no longer there.
    public func original(of quote: Quote) -> MessageItem? {
        for case .message(let item) in items where item.message.sentAt == quote.sentAt && item.message.sender == quote.author {
            return item
        }
        return nil
    }
}
