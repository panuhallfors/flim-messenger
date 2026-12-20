// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeConversation: ConversationSource {
    let entries = Mutex<[TimelineEntry]>([])
    let written = Mutex<[(text: String, reply: Int64?, preview: Preview?)]>([])
    let reactions = Mutex<[(Int64, String?)]>([])
    let edits = Mutex<[(Int64, String)]>([])
    let deletes = Mutex<[Int64]>([])
    let drafts = Mutex<[String: String]>([:])
    let typingEvents = Mutex<[Bool]>([])
    let sendFailure = Mutex<FlimCoreBindings.Error?>(nil)
    let previewAllowed = Mutex(true)
    let permissions = Mutex<Permissions?>(nil)
    let read = Mutex<[UInt64]>([])
    let sendWaitingCalls = Mutex(0)
    let deletedForMe = Mutex<[Int64]>([])
    let places = Mutex<[(Double, Double)]>([])
    let polls = Mutex<[(String, [String], Bool)]>([])
    let cards = Mutex<[ContactCard]>([])

    func timeline(chatId: String, limit: UInt32, utcOffsetSeconds: Int32) throws -> Timeline {
        Timeline(entries: entries.withLock { $0 }, openAt: 0, moreBefore: limit < 100)
    }
    func title(chatId: String) throws -> Title { Title(name: chatId == "c:a" ? "Anni Virtanen" : "Crew", number: nil) }
    func ownId() throws -> String? { "me" }
    func writeText(chatId: String, text: String, replyTo: Int64?, preview: Preview?) throws -> StoredMessage {
        if let error = sendFailure.withLock({ $0 }) { throw error }
        written.withLock { $0.append((text, replyTo, preview)) }
        let stored = message(id: Int64(written.withLock { $0.count } + 100), chat: chatId, sender: "me", outgoing: true, body: text)
        entries.withLock { $0.append(entry(stored)) }
        return stored
    }
    func sendWaiting() throws { sendWaitingCalls.withLock { $0 += 1 } }
    func retry(messageId: Int64) throws {}
    func edit(messageId: Int64, text: String) throws { edits.withLock { $0.append((messageId, text)) } }
    func react(messageId: Int64, emoji: String?) throws { reactions.withLock { $0.append((messageId, emoji)) } }
    func deleteForEveryone(messageId: Int64) throws { deletes.withLock { $0.append(messageId) } }
    func messagesRead(chatId: String, upTo: UInt64) throws { read.withLock { $0.append(upTo) } }
    func draft(chatId: String) throws -> String? { drafts.withLock { $0[chatId] } }
    func setDraft(chatId: String, text: String) throws { drafts.withLock { $0[chatId] = text } }
    func previewOfLink(text: String) throws -> Preview? {
        Preview(url: Links.firstHTTPS(in: text) ?? "", title: "A page", description: "")
    }
    func settingsInForce() throws -> InForce {
        InForce(readReceipts: true, typingIndicators: true, linkPreviews: previewAllowed.withLock { $0 })
    }
    func typing(chatId: String) throws -> [String] { ["a"] }
    func sendTyping(chatId: String, started: Bool) throws { typingEvents.withLock { $0.append(started) } }
    func earlierVersions(messageId: Int64) throws -> [String] { ["first", "second"] }
    func receipts(messageId: Int64) throws -> [Receipt] { [] }
    func setTimer(chatId: String, seconds: UInt32) throws {}
    func group(chatId: String) throws -> GroupState? { nil }
    func groupPermissions(chatId: String) throws -> Permissions? { permissions.withLock { $0 } }
    func needsConfirmation(chatId: String) throws -> Bool { false }
    func deleteMessageForMe(messageId: Int64) throws { deletedForMe.withLock { $0.append(messageId) } }
    func writeLocation(chatId: String, latitude: Double, longitude: Double, replyTo: Int64?) throws -> StoredMessage {
        places.withLock { $0.append((latitude, longitude)) }
        return message(id: 300, chat: chatId, outgoing: true, body: "place")
    }
    func writePoll(chatId: String, question: String, options: [String], allowMultiple: Bool) throws -> StoredMessage {
        polls.withLock { $0.append((question, options, allowMultiple)) }
        return message(id: 301, chat: chatId, outgoing: true, body: question, kind: .poll)
    }
    func writeContact(chatId: String, card: ContactCard) throws -> StoredMessage {
        cards.withLock { $0.append(card) }
        return message(id: 302, chat: chatId, outgoing: true, body: card.givenName, kind: .contact)
    }
}

func entry(
    _ message: StoredMessage, startsGroup: Bool = true, startsDay: Bool = false, unread: Bool = false,
    reactions: [Reaction] = []
) -> TimelineEntry {
    TimelineEntry(message: message, reactions: reactions, startsGroup: startsGroup, startsDay: startsDay, unreadFromHere: unread)
}

@Suite("012 conversations") struct ConversationModelTests {
    @MainActor func model(_ source: FakeConversation, chat: String = "c:a") -> ConversationModel {
        ConversationModel(chatID: chat, source: source, labeler: labeler, now: { Date(timeIntervalSince1970: 1_700_000_000) })
    }

    @MainActor @Test func aChatOpensAtTheFirstUnreadLineOtherwiseAtTheEnd() async {
        let source = FakeConversation()
        source.entries.withLock {
            $0 = [
                entry(message(id: 1, body: "old"), startsDay: true),
                entry(message(id: 2, body: "new"), unread: true), entry(message(id: 3, body: "newer")),
            ]
        }
        let chat = model(source)
        await chat.load()
        #expect(chat.openAtItem == "unread")
        #expect(chat.items.map(\.id) == ["day-0", "message-1", "unread", "message-2", "message-3"])

        source.entries.withLock { $0 = [entry(message(id: 1, body: "old")), entry(message(id: 2, body: "last"))] }
        await chat.load()
        #expect(chat.openAtItem == "message-2")
    }

    @MainActor @Test func inAGroupOthersShowTheirNamesAtTheStartOfARunAndYoursNever() async {
        let source = FakeConversation()
        source.entries.withLock {
            $0 = [
                entry(message(id: 1, chat: "g:b", sender: "a")), entry(message(id: 2, chat: "g:b", sender: "a"), startsGroup: false),
                entry(message(id: 3, chat: "g:b", sender: "me", outgoing: true)),
            ]
        }
        let chat = model(source, chat: "g:b")
        await chat.load()
        let messages = chat.items.compactMap { item -> MessageItem? in if case .message(let m) = item { m } else { nil } }
        #expect(messages.map(\.showsSender) == [true, false, false])
        #expect(messages[0].senderName == .text("Anni Virtanen"))
        #expect(messages[0].senderColorIndex == senderColorIndex(for: "a", colors: 4))
    }

    @MainActor @Test func eventsAreQuietLinesAndReactionsAreCounted() async {
        let source = FakeConversation()
        source.entries.withLock {
            $0 = [
                entry(message(id: 1, body: "timer:3600", kind: .event)),
                entry(
                    message(id: 2, body: "hi"),
                    reactions: [Reaction(reactor: "me", emoji: "👍"), Reaction(reactor: "a", emoji: "👍"), Reaction(reactor: "a", emoji: "❤️")]),
            ]
        }
        let chat = model(source)
        await chat.load()
        guard case .event(let event, _) = chat.items[0] else { Issue.record("expected an event"); return }
        #expect(event.key == "chat.event.timerSet %@")
        guard case .message(let item) = chat.items[1] else { Issue.record("expected a message"); return }
        #expect(item.reactions == [ReactionCount(emoji: "👍", count: 2, mine: true), ReactionCount(emoji: "❤️", count: 1, mine: false)])
    }

    @MainActor @Test func sendingWritesTheTextRepliesToTheQuotedMessageAndClearsTheField() async {
        let source = FakeConversation()
        source.entries.withLock { $0 = [entry(message(id: 1, body: "question"))] }
        let chat = model(source)
        await chat.load()
        guard case .message(let first) = chat.items[0] else { Issue.record("expected a message"); return }
        chat.reply(to: first)
        chat.text = "  an answer  "
        #expect(await chat.send())
        #expect(source.written.withLock { $0 }.first?.text == "an answer")
        #expect(source.written.withLock { $0 }.first?.reply == 1)
        #expect(chat.text.isEmpty && chat.replyingTo == nil)
        #expect(source.sendWaitingCalls.withLock { $0 } == 1)
    }

    @MainActor @Test func anEmptyMessageIsNotSentAndAGroupThatForbidsWritingHasNoComposer() async {
        let source = FakeConversation()
        let chat = model(source)
        chat.text = "   "
        #expect(!chat.canSend)
        source.permissions.withLock {
            $0 = Permissions(
                isMember: true, isAdmin: false, canSend: false, canEditDetails: false, canAddMembers: false, canManageMembers: false,
                canManageLink: false, canLeave: true, mustPickAdminBeforeLeaving: false)
        }
        let group = model(source, chat: "g:b")
        await group.load()
        group.text = "hello"
        #expect(!group.canWrite && !group.canSend)
    }

    @MainActor @Test func aDeviceSignalRemovedCanReadButNotWrite() {
        let chat = model(FakeConversation())
        #expect(chat.canWrite)
        chat.readOnly = true
        chat.text = "hello"
        #expect(!chat.canWrite && !chat.canSend)
    }

    @MainActor @Test func aChangedSafetyNumberAsksBeforeSending() async {
        let source = FakeConversation()
        source.sendFailure.withLock { $0 = FlimCoreBindings.Error.SafetyNumberChanged(message: "") }
        let chat = model(source)
        chat.text = "hi"
        #expect(await chat.send() == false)
        #expect(chat.text == "hi")
    }

    @MainActor @Test func theSameReactionTwiceTakesItAway() async {
        let source = FakeConversation()
        source.entries.withLock { $0 = [entry(message(id: 5), reactions: [Reaction(reactor: "me", emoji: "👍")])] }
        let chat = model(source)
        await chat.load()
        guard case .message(let item) = chat.items[0] else { Issue.record("expected a message"); return }
        await chat.react("👍", on: item)
        await chat.react("❤️", on: item)
        #expect(source.reactions.withLock { $0 }.map { $0.1 } == [nil, "❤️"])
    }

    @MainActor @Test func editingFillsTheFieldAndSavesTheNewText() async {
        let source = FakeConversation()
        source.entries.withLock { $0 = [entry(message(id: 7, sender: "me", outgoing: true, body: "typo", at: 1_699_999_000_000))] }
        let chat = model(source)
        await chat.load()
        guard case .message(let item) = chat.items[0] else { Issue.record("expected a message"); return }
        chat.startEditing(item)
        #expect(chat.text == "typo")
        chat.text = "fixed"
        _ = await chat.send()
        #expect(source.edits.withLock { $0 }.first?.1 == "fixed")
        #expect(source.written.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func editingAndDeletingForEveryoneAreOnlyForOwnRecentMessages() {
        let now = Date(timeIntervalSince1970: 1_700_000_000)
        func own(at: UInt64, state: MessageState = .sent, outgoing: Bool = true) -> StoredMessage {
            var m = message(outgoing: outgoing, at: at)
            m.state = state
            return m
        }
        #expect(MessageRules.canEdit(own(at: 1_699_999_000_000), now: now))
        #expect(!MessageRules.canEdit(own(at: 1_699_000_000_000), now: now))
        #expect(!MessageRules.canEdit(own(at: 1_699_999_000_000, state: .failed), now: now))
        #expect(!MessageRules.canEdit(own(at: 1_699_999_000_000, outgoing: false), now: now))
        #expect(MessageRules.canDeleteForEveryone(own(at: 1_699_999_000_000), now: now))
        #expect(!MessageRules.canDeleteForEveryone(own(at: 1_600_000_000_000), now: now))
    }

    @MainActor @Test func eventsDeletedAndUnsentMessagesCannotBeRepliedTo() async {
        let source = FakeConversation()
        var failed = message(id: 3, outgoing: true)
        failed.state = .failed
        source.entries.withLock { $0 = [entry(message(id: 1, deleted: true)), entry(failed), entry(message(id: 2))] }
        let chat = model(source)
        await chat.load()
        let canReply = chat.items.compactMap { item -> Bool? in if case .message(let m) = item { m.canReply } else { nil } }
        #expect(canReply == [false, false, true])
        #expect(chat.item(withID: 3)?.failed == true)
    }

    @MainActor @Test func theDraftIsKeptPerChatAndComesBack() async {
        let source = FakeConversation()
        let chat = model(source)
        chat.text = "See you tomorrow"
        await chat.leave()
        #expect(source.drafts.withLock { $0["c:a"] } == "See you tomorrow")
        let again = model(source)
        await again.restoreDraft()
        #expect(again.text == "See you tomorrow")
    }

    @MainActor @Test func aLinkIsPreviewedWhenPreviewsAreOnAndCanBeRemoved() async throws {
        let source = FakeConversation()
        let chat = model(source)
        chat.text = "look https://example.com/page"
        try await waitUntil { chat.linkPreview != nil }
        #expect(chat.linkPreview?.url == "https://example.com/page")
        chat.removePreview()
        chat.text = "look https://example.com/page now"
        try await Task.sleep(for: .milliseconds(900))
        #expect(chat.linkPreview == nil)
    }

    @MainActor @Test func nothingIsFetchedWhenPreviewsAreOffOrTheLinkIsNotHTTPS() async throws {
        let source = FakeConversation()
        source.previewAllowed.withLock { $0 = false }
        let chat = model(source)
        chat.text = "https://example.com"
        try await Task.sleep(for: .milliseconds(900))
        #expect(chat.linkPreview == nil)
        #expect(Links.firstHTTPS(in: "see http://example.com") == nil)
        #expect(Links.firstHTTPS(in: "see https://example.com/a?b=1 and more") == "https://example.com/a?b=1")
    }

    @MainActor @Test func aQuoteJumpsToItsOriginalOrIsNotThere() async {
        let source = FakeConversation()
        source.entries.withLock { $0 = [entry(message(id: 1, sender: "a", at: 5_000)), entry(message(id: 2, sender: "me", outgoing: true, at: 6_000))] }
        let chat = model(source)
        await chat.load()
        #expect(chat.original(of: Quote(author: "a", sentAt: 5_000, body: "x"))?.id == 1)
        #expect(chat.original(of: Quote(author: "a", sentAt: 1, body: "x")) == nil)
    }

    @MainActor @Test func typingIsToldOnceWhenWritingStartsAndOnceWhenTheFieldIsEmptied() async throws {
        let source = FakeConversation()
        let chat = model(source)
        chat.text = "h"
        chat.text = "hi"
        chat.text = ""
        try await Task.sleep(for: .milliseconds(200))
        #expect(source.typingEvents.withLock { $0 } == [true, false])
    }

    @Test func linksAreFoundInTexts() {
        let text = "write to https://flim.me/link now"
        let ranges = Links.ranges(in: text)
        #expect(ranges.count == 1)
        #expect(String(text[ranges[0]]) == "https://flim.me/link")
    }
}
