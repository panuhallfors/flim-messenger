// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeRefresh: RefreshSource {
    let calls = Mutex<[String]>([])
    let due = Mutex<[Notice]>([])
    let gone = Mutex<[String]>([])
    let failing = Mutex(false)
    let openChats = Mutex<[String?]>([])
    let chatList = Mutex<[ChatSummary]>([])

    func fetch(notificationMode: Bool, timeoutSeconds: UInt32, lingerSeconds: UInt32) throws -> FetchReport {
        calls.withLock { $0.append("fetch") }
        if failing.withLock({ $0 }) { throw FlimCoreBindings.Error.Network(message: "offline") }
        return FetchReport(newMessages: [], envelopes: 0, unreadable: 0, queueEmptied: true)
    }
    func fetchAttachmentsAutomatically(onWifi: Bool) throws -> UInt32 { calls.withLock { $0.append(onWifi ? "auto-wifi" : "auto-mobile") }; return 0 }
    func noticesDue(openChat: String?) throws -> [Notice] { openChats.withLock { $0.append(openChat) }; return due.withLock { let all = $0; $0 = []; return all } }
    func noticesWithdrawn() throws -> [String] { gone.withLock { let all = $0; $0 = []; return all } }
    func chats(filter: ChatFilter) throws -> [ChatSummary] { chatList.withLock { $0 } }

    let observer = Mutex<(any ListenObserver)?>(nil)
    let stops = Mutex(0)
    let busy = Mutex(false)
    func startListening(observer: any ListenObserver) throws -> any ListeningHandle {
        calls.withLock { $0.append("listen") }
        if busy.withLock({ $0 }) { throw FlimCoreBindings.Error.Busy(message: "busy") }
        self.observer.withLock { $0 = observer }
        return FakeHandle(source: self)
    }
}

struct FakeHandle: ListeningHandle {
    let source: FakeRefresh
    func stop() { source.stops.withLock { $0 += 1 } }
}

final class FakeBoard: NoticeBoard {
    let shown = Mutex<[NotificationContent]>([])
    let removed = Mutex<[String]>([])
    let badge = Mutex(-1)
    let scheduled = Mutex<Date?>(nil)
    let hide = Mutex(false)
    let wifi = Mutex(true)
    func show(_ notifications: [NotificationContent]) async { shown.withLock { $0 += notifications } }
    func remove(keys: [String]) async { removed.withLock { $0 += keys } }
    func setBadge(_ count: Int) async { badge.withLock { $0 = count } }
    func scheduleRefresh(notBefore: Date) async { scheduled.withLock { $0 = notBefore } }
    func hidesPreviews() async -> Bool { hide.withLock { $0 } }
    func onWifi() async -> Bool { wifi.withLock { $0 } }
}

func notice(_ key: String, kind: NoticeKind = .message, body: String? = "Hello", voice: Bool = false, title: String? = nil, group: String? = nil) -> Notice {
    Notice(key: key, kind: kind, chatId: "c:anni", messageId: 5, sender: Title(name: "Anni Virtanen", number: nil), group: group, body: body, voice: voice, title: title, emoji: kind == .reaction ? "👍" : nil, at: 1)
}

@Suite("020 notifications") struct RefreshTests {
    @MainActor func make() -> (RefreshModel, FakeRefresh, FakeBoard) {
        let source = FakeRefresh()
        let board = FakeBoard()
        return (RefreshModel(source: source, board: board, changes: ChangeCenter(), now: { Date(timeIntervalSince1970: 1000) }), source, board)
    }

    @MainActor @Test func aRunFetchesThenNotifiesAndAsksForTheNextRunFifteenMinutesAhead() async {
        let (model, source, board) = make()
        source.due.withLock { $0 = [notice("m1")] }
        await model.run(seconds: 25, linger: 0)
        #expect(source.calls.withLock { $0 } == ["fetch", "auto-wifi"])
        #expect(board.shown.withLock { $0 }.map(\.body) == [.text("Hello")])
        #expect(board.scheduled.withLock { $0 } == Date(timeIntervalSince1970: 1000 + 900))
    }

    @MainActor @Test func aFailedFetchStillTellsWhatIsDueAndAsksForTheNextRun() async {
        let (model, source, board) = make()
        source.failing.withLock { $0 = true }
        await model.run(seconds: 25, linger: 0)
        #expect(model.lastFailure != nil)
        #expect(board.scheduled.withLock { $0 } != nil)
    }

    @MainActor @Test func theChatOnTheScreenIsPassedSoItsMessagesDoNotNotify() async {
        let (model, source, _) = make()
        model.openChat = "c:anni"
        await model.tellWhatIsNew()
        #expect(source.openChats.withLock { $0 } == ["c:anni"])
    }

    @MainActor @Test func readElsewhereMeansTheNotificationGoes() async {
        let (model, source, board) = make()
        source.gone.withLock { $0 = ["m1"] }
        await model.tellWhatIsNew()
        #expect(board.removed.withLock { $0 } == ["m1"])
    }

    @MainActor @Test func hiddenPreviewsShowOnlyThatAMessageCameButARequestStaysAsItIs() async {
        let (model, source, board) = make()
        board.hide.withLock { $0 = true }
        source.due.withLock { $0 = [notice("m1"), notice("r1", kind: .request, body: nil)] }
        await model.tellWhatIsNew()
        #expect(board.shown.withLock { $0 }.map(\.body) == [.newMessage, .request])
    }

    @MainActor @Test func onAMobileNetworkAutomaticFetchingIsToldSo() async {
        let (model, source, board) = make()
        board.wifi.withLock { $0 = false }
        await model.run(seconds: 25, linger: 0)
        #expect(source.calls.withLock { $0 }.contains("auto-mobile"))
    }

    @Test func eachKindOfNoticeBecomesItsOwnBody() {
        #expect(NotificationContent(notice("a", body: nil, voice: true, title: "Dinner at 7")).body == .voice(title: "Dinner at 7"))
        #expect(NotificationContent(notice("a", body: nil, voice: true, title: "")).body == .voice(title: nil))
        #expect(NotificationContent(notice("a", kind: .reaction, body: nil)).body == .reaction(emoji: "👍"))
        #expect(NotificationContent(notice("a", kind: .missedCall, body: nil)).body == .missedCall)
        #expect(NotificationContent(notice("a", body: nil)).body == .newMessage)
        let grouped = NotificationContent(notice("a", group: "Climbing crew"))
        #expect(grouped.group == "Climbing crew" && grouped.threadID == "c:anni")
    }

    @Test func theBadgeCountsUnreadInChatsThatAreNotMutedAndNotRequests() {
        let chats = [summary("c:a", unread: 3), summary("c:b", unread: 2, muted: true), summary("c:c", unread: 4, request: true), summary("c:d", markedUnread: true)]
        #expect(Badge.count(chats) == 4)
    }
}

@Suite("035 listening") struct ListeningTests {
    @MainActor func make() -> (RefreshModel, FakeRefresh, FakeBoard, ChangeCenter) {
        let source = FakeRefresh()
        let board = FakeBoard()
        let changes = ChangeCenter()
        return (RefreshModel(source: source, board: board, changes: changes), source, board, changes)
    }

    @MainActor func until(_ done: () -> Bool) async {
        for _ in 0..<500 where !done() { try? await Task.sleep(for: .milliseconds(10)) }
    }

    @MainActor @Test func whatArrivesIsShownAsItComesAndCancellingClosesTheConnection() async {
        let (model, source, board, _) = make()
        let task = Task { await model.stayConnected() }
        await until { source.observer.withLock { $0 != nil } }
        source.observer.withLock { $0 }?.connection(connected: true)
        await until { model.isConnected }
        #expect(model.isConnected)

        source.due.withLock { $0 = [notice("m1")] }
        source.observer.withLock { $0 }?.changed()
        await until { !board.shown.withLock { $0 }.isEmpty }
        #expect(board.shown.withLock { $0 }.map(\.body) == [.text("Hello")])
        // Listening asks for no more fetching than the arrivals call for.
        #expect(source.calls.withLock { $0 }.filter { $0 == "fetch" }.isEmpty)

        task.cancel()
        await task.value
        #expect(source.stops.withLock { $0 } == 1)
        #expect(!model.isConnected)
    }

    @MainActor @Test func anotherProcessFetchingMeansTryingAgainAndNotGivingUp() async {
        let (model, source, _, _) = make()
        source.busy.withLock { $0 = true }
        let task = Task { await model.stayConnected() }
        await until { model.lastFailure != nil }
        #expect(model.lastFailure?.contains("Busy") == true)
        source.busy.withLock { $0 = false }
        task.cancel()
        await task.value
        #expect(source.stops.withLock { $0 } == 0)
    }

    @MainActor @Test func aDeviceSignalRefusesEndsTheListeningAndTellsTheScreens() async {
        let (model, source, _, changes) = make()
        let heard = changes.changes()
        let task = Task { await model.stayConnected() }
        await until { source.observer.withLock { $0 != nil } }
        source.observer.withLock { $0 }?.ended(problem: .unlinked)
        await task.value
        #expect(model.lastFailure == "unlinked")
        #expect(source.stops.withLock { $0 } == 1)
        var iterator = heard.makeAsyncIterator()
        #expect(await iterator.next() != nil)
    }
}

@Suite("035 the extension while the app listens") struct WhileAppListensTests {
    @Test func theExtensionLooksInTheDatabaseUntilTheMessageIsThere() {
        let asked = Mutex(0)
        let slept = Mutex<[Duration]>([])
        let found = WhileAppListens.notices(limit: .seconds(10), interval: .milliseconds(500), sleep: { d in slept.withLock { $0.append(d) } }) {
            asked.withLock { $0 += 1 }
            return asked.withLock { $0 } == 3 ? [notice("m1")] : []
        }
        #expect(found.map(\.key) == ["m1"])
        #expect(slept.withLock { $0 }.count == 2)
    }

    @Test func itGivesUpAfterTheLimitAndLeavesTheGenericNotification() {
        let asked = Mutex(0)
        let found = WhileAppListens.notices(limit: .seconds(2), interval: .milliseconds(500), sleep: { _ in }) {
            asked.withLock { $0 += 1 }
            return []
        }
        #expect(found.isEmpty)
        #expect(asked.withLock { $0 } == 5)
    }
}
