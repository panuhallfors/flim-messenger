// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakePolls: PollSource {
    let current = Mutex<PollView?>(nil)
    let votes = Mutex<[[UInt32]]>([])
    let closed = Mutex(0)
    let failing = Mutex(false)

    func poll(messageId: Int64) throws -> PollView? { current.withLock { $0 } }
    func vote(messageId: Int64, choices: [UInt32]) throws {
        if failing.withLock({ $0 }) { throw FlimCoreBindings.Error.NotAllowed(message: "no") }
        votes.withLock { $0.append(choices) }
        current.withLock { view in
            guard var next = view else { return }
            for index in next.options.indices { next.options[index].mine = choices.contains(UInt32(index)) }
            view = next
        }
    }
    func closePoll(messageId: Int64) throws {
        closed.withLock { $0 += 1 }
        current.withLock { $0?.closed = true }
    }
}

func pollView(multiple: Bool = false, mine: [Int] = [], closed: Bool = false) -> PollView {
    PollView(
        question: "Where?", allowMultiple: multiple, closed: closed,
        options: ["Park", "Pub", "Sauna"].enumerated().map { index, text in
            PollOption(text: text, voters: mine.contains(index) ? ["me"] : [], mine: mine.contains(index))
        },
        voters: UInt32(mine.isEmpty ? 0 : 1))
}

@Suite("016 polls") struct PollTests {
    @Test func aSingleChoicePollTakesTheTappedChoiceAndTapAgainTakesItBack() {
        #expect(PollModel.choices(afterTapping: 1, in: pollView()) == [1])
        #expect(PollModel.choices(afterTapping: 2, in: pollView(mine: [1])) == [2])
        #expect(PollModel.choices(afterTapping: 1, in: pollView(mine: [1])) == [])
    }

    @Test func aMultipleChoicePollTogglesTheTappedChoice() {
        #expect(PollModel.choices(afterTapping: 2, in: pollView(multiple: true, mine: [0])) == [0, 2])
        #expect(PollModel.choices(afterTapping: 0, in: pollView(multiple: true, mine: [0, 2])) == [2])
    }

    @MainActor @Test func tappingVotesAndShowsTheNewStanding() async {
        let source = FakePolls()
        source.current.withLock { $0 = pollView() }
        let model = PollModel(messageID: 1, source: source)
        await model.load()
        await model.tap(1)
        #expect(source.votes.withLock { $0 } == [[1]])
        #expect(model.view?.options[1].mine == true)
    }

    @MainActor @Test func aClosedPollTakesNoVotes() async {
        let source = FakePolls()
        source.current.withLock { $0 = pollView(closed: true) }
        let model = PollModel(messageID: 1, source: source)
        await model.load()
        await model.tap(0)
        #expect(source.votes.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func aRefusedVoteIsShown() async {
        let source = FakePolls()
        source.current.withLock { $0 = pollView() }
        source.failing.withLock { $0 = true }
        let model = PollModel(messageID: 1, source: source)
        await model.load()
        await model.tap(0)
        #expect(model.failed)
    }

    @MainActor @Test func closingShowsThePollAsClosed() async {
        let source = FakePolls()
        source.current.withLock { $0 = pollView() }
        let model = PollModel(messageID: 1, source: source)
        await model.load()
        await model.close()
        #expect(model.view?.closed == true)
    }

    @Test func aBarShowsTheShareOfThoseWhoVoted() {
        var view = pollView(mine: [0])
        view.voters = 4
        #expect(PollModel.share(of: view.options[0], in: view) == 0.25)
        #expect(PollModel.share(of: view.options[1], in: view) == 0)
        view.voters = 0
        #expect(PollModel.share(of: view.options[0], in: view) == 0)
    }

    @Test func aDraftNeedsAQuestionAndTwoChoicesAndHasAtMostTen() {
        var draft = PollDraft()
        #expect(!draft.canSend)
        draft.question = "Where?"
        draft.options = ["Park", "  "]
        #expect(!draft.canSend)
        draft.options = ["Park", "Pub"]
        #expect(draft.canSend)
        for _ in 0..<20 { draft.addOption() }
        #expect(draft.options.count == PollDraft.mostOptions && !draft.canAddOption)
        draft.question = String(repeating: "x", count: 101)
        #expect(!draft.canSend)
    }

    @Test func twoChoicesAlwaysStay() {
        var draft = PollDraft()
        draft.removeOption(at: 0)
        #expect(draft.options.count == 2)
        draft.addOption()
        draft.removeOption(at: 0)
        #expect(draft.options.count == 2)
    }
}

@Suite("016 sending shared things") struct SharingSendTests {
    @MainActor func model(_ source: FakeConversation) -> ConversationModel {
        ConversationModel(chatID: "c:a", source: source, labeler: labeler, now: { Date(timeIntervalSince1970: 1_700_000_000) })
    }

    @MainActor @Test func aPlaceIsWrittenAndSent() async {
        let source = FakeConversation()
        let model = model(source)
        #expect(await model.sendLocation(latitude: 60.17, longitude: 24.94))
        #expect(source.places.withLock { $0.count } == 1)
        #expect(source.sendWaitingCalls.withLock { $0 } == 1)
    }

    @MainActor @Test func aPollWithEmptyChoicesLeavesThemOut() async {
        let source = FakeConversation()
        let model = model(source)
        var draft = PollDraft()
        draft.question = " Where? "
        draft.options = ["Park", "", "Pub"]
        draft.allowMultiple = true
        _ = await model.sendPoll(draft)
        let sent = source.polls.withLock { $0 }
        #expect(sent.count == 1 && sent[0].0 == "Where?" && sent[0].1 == ["Park", "Pub"] && sent[0].2)
    }

    @MainActor @Test func aPollThatIsNotReadyIsNotSent() async {
        let source = FakeConversation()
        _ = await model(source).sendPoll(PollDraft())
        #expect(source.polls.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func aContactCardIsSent() async {
        let source = FakeConversation()
        let card = ContactCard(givenName: "Anni", familyName: "Virtanen", numbers: ["+358401234567"], emails: [])
        _ = await model(source).sendContact(card)
        #expect(source.cards.withLock { $0 }.first?.givenName == "Anni")
    }

    @MainActor @Test func deleteForMeRemovesTheMessageOnlyHere() async {
        let source = FakeConversation()
        source.entries.withLock { $0 = [entry(message(id: 7))] }
        let model = model(source)
        await model.load()
        guard let item = model.item(withID: 7) else { Issue.record("no item"); return }
        await model.deleteForMe(item)
        #expect(source.deletedForMe.withLock { $0 } == [7])
        #expect(source.deletes.withLock { $0 }.isEmpty)
    }
}

final class FakeForward: ForwardSource {
    let failing = Mutex<String?>(nil)
    let copies = Mutex<[(Int64, String)]>([])
    let sendWaitingCalls = Mutex(0)
    func chats(filter: ChatFilter) throws -> [ChatSummary] {
        [summary("c:a"), summary("c:b", name: "Crew"), summary("c:r", name: "Asker", request: true)]
    }
    func title(chatId: String) throws -> Title { Title(name: chatId == "c:a" ? "Anni" : "Crew", number: nil) }
    func forwardMessage(messageId: Int64, chatId: String) throws -> StoredMessage {
        if failing.withLock({ $0 }) == chatId { throw FlimCoreBindings.Error.Declined(message: "x") }
        copies.withLock { $0.append((messageId, chatId)) }
        return message(id: 500, chat: chatId, outgoing: true)
    }
    func sendWaiting() throws { sendWaitingCalls.withLock { $0 += 1 } }
}

@Suite("012 forwarding") struct ForwardTests {
    @MainActor @Test func requestsAreNotOffered() async {
        let model = ForwardModel(messageIDs: [1], source: FakeForward())
        await model.load()
        #expect(model.candidates.map(\.id) == ["c:a", "c:b"])
    }

    @MainActor @Test func nothingIsSentUntilAChatIsChosen() async {
        let source = FakeForward()
        let model = ForwardModel(messageIDs: [1], source: source)
        await model.load()
        #expect(!model.canSend)
        await model.send()
        #expect(source.copies.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func everyMessageGoesToEveryChosenChatAndIsSent() async {
        let source = FakeForward()
        let model = ForwardModel(messageIDs: [1, 2], source: source)
        await model.load()
        model.toggle("c:b")
        model.toggle("c:a")
        model.toggle("c:a")
        await model.send()
        #expect(source.copies.withLock { $0.map { "\($0.0)>\($0.1)" } } == ["1>c:b", "2>c:b"])
        #expect(model.sent && source.sendWaitingCalls.withLock { $0 } == 1)
    }

    @MainActor @Test func aSecondTryDoesNotRepeatTheChatsThatGotTheirCopy() async {
        let source = FakeForward()
        source.failing.withLock { $0 = "c:b" }
        let model = ForwardModel(messageIDs: [1], source: source)
        await model.load()
        model.toggle("c:a")
        model.toggle("c:b")
        await model.send()
        #expect(model.failed && !model.sent && model.chosen == ["c:b"])
        source.failing.withLock { $0 = nil }
        await model.send()
        #expect(model.sent && source.copies.withLock { $0.map { "\($0.0)>\($0.1)" } } == ["1>c:a", "1>c:b"])
    }

    @Test func onlyWhatWasSentAndStillThereCanBeForwarded() {
        #expect(MessageRules.canForward(message(outgoing: true)))
        #expect(MessageRules.canForward(message(kind: .contact)))
        #expect(!MessageRules.canForward(message(kind: .poll)))
        #expect(!MessageRules.canForward(message(kind: .event)))
        #expect(!MessageRules.canForward(message(deleted: true)))
        #expect(!MessageRules.canForward(message(viewOnce: true)))
    }
}

final class FakeCards: CardSource {
    func contactCard(messageId: Int64) throws -> ContactCard? {
        messageId == 1 ? ContactCard(givenName: "Anni", familyName: "Virtanen", numbers: ["+358401234567"], emails: []) : nil
    }
}

@Suite("016 contact cards") struct CardTests {
    @MainActor @Test func theNameJoinsWhatTheCardHas() async {
        let model = CardModel(messageID: 1, source: FakeCards())
        await model.load()
        #expect(model.name == "Anni Virtanen" && model.card?.numbers == ["+358401234567"])
    }

    @MainActor @Test func aMessageWithoutACardShowsNothing() async {
        let model = CardModel(messageID: 2, source: FakeCards())
        await model.load()
        #expect(model.card == nil && model.name.isEmpty)
    }
}
