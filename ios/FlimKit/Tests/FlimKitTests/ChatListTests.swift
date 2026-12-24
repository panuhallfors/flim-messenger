// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

func message(
    id: Int64 = 1, chat: String = "c:a", sender: String = "a", outgoing: Bool = false, body: String = "Hello",
    kind: MessageKind = .text, at: UInt64 = 1_000_000, attachments: [FlimCoreBindings.Attachment] = [], viewOnce: Bool = false,
    deleted: Bool = false
) -> StoredMessage {
    StoredMessage(
        id: id, chatId: chat, sender: sender, sentAt: at, receivedAt: at, outgoing: outgoing, kind: kind, body: body,
        expiresIn: 0, expireStart: nil, state: .sent, quote: nil, attachments: attachments, viewOnce: viewOnce, preview: nil,
        edited: false, deleted: deleted, read: false)
}

func attachment(_ type: String, voice: Bool = false, gif: Bool = false, id: Int64 = 1, state: AttachmentState = .present) -> FlimCoreBindings.Attachment {
    FlimCoreBindings.Attachment(
        id: id, contentType: type, fileName: nil, size: 1, voiceMessage: voice, gif: gif, width: nil, height: nil, caption: nil,
        state: state, played: false)
}

func summary(
    _ chat: String = "c:a", name: String? = "Anni Virtanen", latest: StoredMessage? = nil, draft: String? = nil,
    unread: UInt32 = 0, markedUnread: Bool = false, pinned: Bool = false, muted: Bool = false, request: Bool = false,
    noteToSelf: Bool = false, activity: UInt64 = 1_000_000
) -> ChatSummary {
    ChatSummary(
        chatId: chat, title: Title(name: name, number: nil), noteToSelf: noteToSelf, activity: activity, latest: latest,
        draft: draft, unread: unread, markedUnread: markedUnread, pinned: pinned, muted: muted, request: request)
}

let utc: Calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC")!
    return calendar
}()

let labeler = TimeLabeler(
    calendar: utc, locale: Locale(identifier: "en_GB"), now: { Date(timeIntervalSince1970: 1_700_000_000) })

@Suite("010 chat list") struct ChatRowTests {
    @Test func theDraftWinsOverEverythingElse() {
        let row = ChatRow.make(summary(latest: message(), draft: "See you"), labeler: labeler)
        #expect(row.preview == .draft("See you"))
        #expect(row.hasDraft)
    }

    @Test func aRequestShowsItsFirstMessageAndIsMarked() {
        let row = ChatRow.make(summary(latest: message(body: "Hi! Got your number"), request: true), labeler: labeler)
        #expect(row.preview == .request(text: "Hi! Got your number"))
        #expect(row.isRequest)
    }

    @Test func aMissedCallShowsInsteadOfTheLatestMessage() {
        let call = message(body: "call:1:0:0:1:", kind: .event)
        let row = ChatRow.make(summary(latest: call), labeler: labeler)
        #expect(row.preview == .missedCall(.voice))
    }

    @Test func aVoiceMessageShowsItsTitleOnceItHasOne() {
        let voice = message(attachments: [attachment("audio/aac", voice: true)])
        #expect(ChatRow.make(summary(latest: voice), voiceTitle: "Groceries for Saturday", labeler: labeler).preview == .voice(title: "Groceries for Saturday"))
        #expect(ChatRow.make(summary(latest: voice), voiceTitle: "", labeler: labeler).preview == .voice(title: nil))
        #expect(ChatRow.make(summary(latest: voice), labeler: labeler).preview == .voice(title: nil))
    }

    @Test func photosAreCountedAndAGifIsAGif() {
        let photos = message(body: "", attachments: Array(repeating: attachment("image/jpeg"), count: 4))
        #expect(ChatRow.make(summary(latest: photos), labeler: labeler).preview == .attachment(.photos(4), caption: nil))
        let gif = message(attachments: [attachment("image/gif", gif: true)])
        #expect(ChatRow.make(summary(latest: gif), labeler: labeler).preview == .attachment(.gif, caption: "Hello"))
        let mixed = message(attachments: [attachment("image/png"), attachment("application/pdf")])
        #expect(AttachmentSummary.of(mixed) == .files(2))
    }

    @Test func aViewOnceMessageDoesNotSayWhatIsInIt() {
        let once = message(attachments: [attachment("image/jpeg")], viewOnce: true)
        #expect(ChatRow.make(summary(latest: once), labeler: labeler).preview == .attachment(.viewOnce, caption: "Hello"))
    }

    @Test func deletedAndUnsupportedMessagesHaveTheirOwnPreview() {
        #expect(ChatRow.make(summary(latest: message(deleted: true)), labeler: labeler).preview == .deleted)
        #expect(ChatRow.make(summary(latest: message(kind: .unsupported)), labeler: labeler).preview == .unsupported)
    }

    @Test func inAGroupTheSendersFirstNameComesFirstButNotForYourOwnMessages() {
        let group = summary("g:ab", name: "Climbing crew", latest: message(chat: "g:ab", sender: "x"))
        let row = ChatRow.make(group, senderName: .text("Anni Virtanen"), labeler: labeler)
        #expect(row.senderFirstName == "Anni")
        let own = summary("g:ab", name: "Climbing crew", latest: message(chat: "g:ab", outgoing: true))
        #expect(ChatRow.make(own, senderName: .text("Me Myself"), labeler: labeler).senderFirstName == nil)
        let person = summary(latest: message())
        #expect(ChatRow.make(person, senderName: .text("Anni"), labeler: labeler).senderFirstName == nil)
    }

    @Test func unreadIsACountOrADotForAChatMarkedUnreadByHand() {
        #expect(ChatRow.make(summary(unread: 3), labeler: labeler).unread == .count(3))
        #expect(ChatRow.make(summary(markedUnread: true), labeler: labeler).unread == .dot)
        #expect(ChatRow.make(summary(unread: 2, markedUnread: true), labeler: labeler).unread == .count(2))
        #expect(!ChatRow.make(summary(), labeler: labeler).isUnread)
    }

    @Test func noteToSelfIsNamedInTheUsersLanguageNotByTheCore() {
        let row = ChatRow.make(summary(name: "My own name", noteToSelf: true), labeler: labeler)
        #expect(row.name == .noteToSelf)
    }

    @Test func aFirstLinkedNoteToSelfShowsItsTimeWithAnEmptyPreviewAndNoUnreadMark() {
        let row = ChatRow.make(summary(name: nil, noteToSelf: true, activity: 1_699_999_000_000), labeler: labeler)
        #expect(row.preview == .empty)
        #expect(row.unread == .none)
        #expect(row.time != nil)
    }

    @Test func aPersonWithoutANameShowsTheirNumber() {
        #expect(DisplayName(Title(name: nil, number: "+358401234567")) == .text("+358401234567"))
        #expect(DisplayName(Title(name: "  ", number: nil)) == .unknown)
        #expect(DisplayName.text("Anni Virtanen").initials == "AV")
        #expect(DisplayName.text("myrri").initials == "M")
    }

    @Test func pinnedChatsComeFirst() {
        let rows = [summary("c:a", pinned: true), summary("c:b"), summary("c:c", pinned: true)].map { ChatRow.make($0, labeler: labeler) }
        #expect(!ChatRow.pinnedFirst(rows))
        #expect(ChatRow.pinnedFirst(Array(rows.prefix(2))))
    }

    @Test func timesAreTheClockTodayYesterdayTheWeekdayThenTheDate() {
        // 2023-11-14 22:13:20 UTC
        #expect(labeler.label(for: Date(timeIntervalSince1970: 1_700_000_000 - 600)) == .time("22:03"))
        #expect(labeler.label(for: Date(timeIntervalSince1970: 1_700_000_000 - 86_400)) == .yesterday)
        if case .weekday = labeler.label(for: Date(timeIntervalSince1970: 1_700_000_000 - 3 * 86_400)) {} else { Issue.record("expected a weekday") }
        if case .date(let text) = labeler.label(for: Date(timeIntervalSince1970: 1_700_000_000 - 30 * 86_400)) {
            #expect(text == "15 Oct")
        } else {
            Issue.record("expected a date")
        }
    }
}

final class FakeChatSource: ChatListSource {
    let summaries = Mutex<[ChatSummary]>([])
    let requests = Mutex(false)
    let read = Mutex<[String]>([])
    let deleted = Mutex<[String]>([])
    let deletedForMe = Mutex<[String]>([])
    let found = Mutex(SearchResults(contacts: [], groups: [], messages: []))
    let titles = Mutex<[String: String]>([:])

    func chats(filter: ChatFilter) throws -> [ChatSummary] {
        let all = summaries.withLock { $0 }
        switch filter {
        case .all: return all
        case .unread: return all.filter { $0.unread > 0 || $0.markedUnread }
        case .groups: return all.filter { $0.chatId.hasPrefix("g:") }
        case .requests: return all.filter { $0.request }
        }
    }
    func title(chatId: String) throws -> Title { Title(name: titles.withLock { $0[chatId] }, number: nil) }
    func briefView(messageId: Int64) throws -> BriefView {
        BriefView(state: .ready, title: "A title", summary: "", transcript: "", madeHere: false, failure: nil, canShareVisible: false)
    }
    func hasRequests() throws -> Bool { requests.withLock { $0 } }
    func search(text: String, limit: UInt32) throws -> SearchResults { found.withLock { $0 } }
    func contacts() throws -> [Contact] { [] }
    let syncing = Mutex(SyncState.done)
    let groups = Mutex<[String: GroupState]>([:])
    func syncState() throws -> SyncState { syncing.withLock { $0 } }
    func group(chatId: String) throws -> GroupState? { groups.withLock { $0[chatId] } }
    func ownId() throws -> String? { "me" }
    func messagesRead(chatId: String, upTo: UInt64) throws { read.withLock { $0.append(chatId) } }
    func deleteChatForMe(chatId: String) throws {
        deletedForMe.withLock { $0.append(chatId) }
        summaries.withLock { $0.removeAll { $0.chatId == chatId } }
    }
    func deleteRequest(chatId: String) throws {
        deleted.withLock { $0.append(chatId) }
        summaries.withLock { $0.removeAll { $0.chatId == chatId } }
        requests.withLock { $0 = false }
    }
}

@Suite("010 chat list model") struct ChatListModelTests {
    @MainActor @Test func theListShowsEveryChatAndRequestsOnlyWhenThereAreAny() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("c:a"), summary("g:b", name: "Crew")] }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.reload()
        #expect(model.rows.count == 2)
        #expect(model.visibleFilters == [.unread, .groups])
        source.requests.withLock { $0 = true }
        await model.reload()
        #expect(model.visibleFilters == [.unread, .groups, .requests])
    }

    @MainActor @Test func rightAfterLinkingTheListSaysItIsSyncing() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("c:me", noteToSelf: true)] }
        source.syncing.withLock { $0 = .pending }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.reload()
        #expect(model.isJustLinked)
        source.summaries.withLock { $0.append(summary("c:a")) }
        source.syncing.withLock { $0 = .slow }
        await model.reload()
        #expect(!model.isJustLinked)
        #expect(model.sync == .slow)
        source.syncing.withLock { $0 = .done }
        await model.followSync(every: .zero)
        #expect(model.sync == .done)
    }

    @MainActor @Test func aGroupNothingWasSaidInShowsWhoIsInIt() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("g:b", name: "Crew", activity: 0)] }
        source.titles.withLock { $0 = ["c:a": "Anni Virtanen", "c:b": "Juho"] }
        let state = GroupState(
            revision: 1, title: "Crew", description: "", timer: 0,
            members: ["me", "a", "b", "c", "d"].map { Member(id: $0, admin: false) }, invited: [], requesting: [],
            whoCanEditDetails: .members, whoCanAddMembers: .members, linkAccess: .nobody, announcementsOnly: false)
        source.groups.withLock { $0 = ["g:b": state] }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.reload()
        #expect(model.rows.first?.preview == .members([.text("Anni Virtanen"), .text("Juho")], you: true, more: 2))
        #expect(model.rows.first?.time == nil)
    }

    @MainActor @Test func aFilterIsClearedByTappingItAgain() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("c:a"), summary("g:b", name: "Crew", unread: 1)] }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.toggle(.groups)
        #expect(model.rows.map(\.id) == ["g:b"])
        await model.toggle(.unread)
        #expect(model.filter == .unread)
        await model.toggle(.unread)
        #expect(model.filter == nil)
        #expect(model.rows.count == 2)
    }

    @MainActor @Test func theRequestsFilterGoesAwayWhenTheLastRequestDoes() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("c:r", request: true), summary("c:a")] }
        source.requests.withLock { $0 = true }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.toggle(.requests)
        #expect(model.rows.map(\.id) == ["c:r"])
        await model.delete(model.rows[0])
        #expect(model.filter == nil)
        #expect(model.rows.map(\.id) == ["c:a"])
    }

    @MainActor @Test func aChatDeletedFromTheMenuIsEmptiedOnlyForTheUserAndAnyChatCanBeMarkedRead() async {
        let source = FakeChatSource()
        source.summaries.withLock { $0 = [summary("c:a"), summary("c:b")] }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.reload()
        await model.markRead(model.rows[1])
        #expect(source.read.withLock { $0 } == ["c:b"])
        await model.delete(model.rows[0])
        #expect(source.deletedForMe.withLock { $0 } == ["c:a"])
        #expect(source.deleted.withLock { $0 }.isEmpty)
        #expect(model.rows.map(\.id) == ["c:b"])
    }

    @MainActor @Test func anEmptyListSaysSoOnlyAfterLoading() async {
        let model = ChatListModel(source: FakeChatSource(), labeler: labeler)
        #expect(!model.isEmpty)
        await model.reload()
        #expect(model.isEmpty)
    }

    @MainActor @Test func aGroupRowUsesTheSendersFirstNameFromTheContacts() async {
        let source = FakeChatSource()
        source.titles.withLock { $0["c:x"] = "Anni Virtanen" }
        source.summaries.withLock { $0 = [summary("g:b", name: "Crew", latest: message(chat: "g:b", sender: "x"))] }
        let model = ChatListModel(source: source, labeler: labeler)
        await model.reload()
        #expect(model.rows[0].senderFirstName == "Anni")
    }

    @MainActor @Test func searchGroupsPeopleGroupsAndMessagesAndDropsStaleAnswers() async {
        let source = FakeChatSource()
        source.titles.withLock { $0["g:b"] = "Crew"; $0["c:a"] = "Anni" }
        source.found.withLock {
            $0 = SearchResults(
                contacts: [Contact(id: "a", name: "Anni", number: nil)], groups: ["g:b"],
                messages: [message(id: 9, chat: "c:a", body: "ski trip")])
        }
        let model = SearchModel(source: source, labeler: labeler)
        await model.update("ski")
        #expect(model.results.contacts.map(\.id) == ["a"])
        #expect(model.results.groups.map(\.id) == ["g:b"])
        #expect(model.results.messages.first?.chatName == .text("Anni"))
        #expect(model.results.contacts[0].chatID == "c:a")
        await model.update("   ")
        #expect(model.results.isEmpty && !model.searched)
    }
}

@Suite("012 events") struct EventDescriptionTests {
    let en = Locale(identifier: "en_GB")

    @Test func aTimerIsOffOrSetToALength() {
        #expect(EventDescription.of(.timerChanged(seconds: 0), name: { $0 }, locale: en) == EventDescription("chat.event.timerOff"))
        #expect(EventDescription.of(.timerChanged(seconds: 3600), name: { $0 }, locale: en).arguments == ["1 hour"])
        #expect(TimerFormat.text(seconds: 30, locale: en) == "30 seconds")
        #expect(TimerFormat.text(seconds: 604_800, locale: en) == "1 week")
        #expect(TimerFormat.text(seconds: 2_419_200, locale: en) == "4 weeks")
        #expect(TimerFormat.common.first == 0)
    }

    @Test func peopleInGroupEventsAreNamedFromTheirAccounts() {
        let description = EventDescription.of(.groupChanged(change: .joined(id: "x")), name: { "Anni \($0)" }, locale: en)
        #expect(description == EventDescription("group.event.joined %@", ["Anni x"]))
        #expect(EventDescription.people(in: .groupChanged(change: .added(id: "y"))) == ["y"])
        #expect(EventDescription.people(in: .groupChanged(change: .descriptionChanged)).isEmpty)
        #expect(EventDescription.people(in: .pinned).isEmpty)
    }

    @Test func callsSayWhatHappenedAndNeverOfferToCall() {
        func call(_ kind: CallKind, outgoing: Bool, _ outcome: CallOutcome, who: String? = nil) -> ChatEvent {
            .call(call: CallLine(kind: kind, outgoing: outgoing, outcome: outcome, who: who))
        }
        let names: (String) -> String = { _ in "Anni" }
        #expect(EventDescription.of(call(.voice, outgoing: false, .missed), name: names).key == "chat.call.voiceMissed")
        #expect(EventDescription.of(call(.video, outgoing: true, .noAnswer), name: names).key == "chat.call.videoNoAnswer")
        #expect(EventDescription.of(call(.voice, outgoing: true, .answered), name: names).key == "chat.call.voiceOutgoing")
        #expect(EventDescription.of(call(.group, outgoing: false, .started, who: "x"), name: names).arguments == ["Anni"])
    }
}
