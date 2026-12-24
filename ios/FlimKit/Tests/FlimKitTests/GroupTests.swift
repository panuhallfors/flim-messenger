// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeGroups: GroupSource {
    let calls = Mutex<[String]>([])
    let refusal = Mutex<FlimCoreBindings.Error?>(nil)
    let link = Mutex<String?>(nil)
    let joinInfo = Mutex(JoinInfo(title: "Friends", description: "", memberCount: 4, needsApproval: false, waiting: false))
    let joinResult = Mutex(Joined.member(chatId: "g:1"))

    private func record(_ call: String) throws {
        if let error = refusal.withLock({ $0 }) { throw error }
        calls.withLock { $0.append(call) }
    }

    func createGroup(group: NewGroup) throws -> CreatedGroup {
        try record("create \(group.title) \(group.members.joined(separator: ","))")
        return CreatedGroup(chatId: "g:1", invited: [])
    }
    func groupPicture(chatId: String) throws -> Data? { Data([1]) }
    func groupSetTitle(chatId: String, title: String) throws { try record("title \(title)") }
    func groupSetDescription(chatId: String, text: String) throws { try record("description \(text)") }
    func groupSetPicture(chatId: String, picture: Data?) throws { try record("picture") }
    func groupSetTimer(chatId: String, seconds: UInt32) throws { try record("timer \(seconds)") }
    func groupAddMembers(chatId: String, people: [String]) throws -> AddedMembers {
        try record("add \(people.joined(separator: ","))")
        // "z" is where a change fails: those from it on are left.
        if let stop = people.firstIndex(of: "z"), stop > 0 {
            return AddedMembers(invited: [], left: Array(people[stop...]))
        }
        return AddedMembers(invited: [people.last ?? ""], left: [])
    }
    func groupRemove(chatId: String, person: String) throws { try record("remove \(person)") }
    func groupSetAdmin(chatId: String, person: String, admin: Bool) throws { try record("admin \(person) \(admin)") }
    func groupSetWhoCanEditDetails(chatId: String, who: Who) throws { try record("edit \(who)") }
    func groupSetWhoCanAddMembers(chatId: String, who: Who) throws { try record("add-rule \(who)") }
    func groupSetAnnouncementsOnly(chatId: String, on: Bool) throws { try record("announce \(on)") }
    func groupSetLink(chatId: String, who: Who) throws {
        try record("link \(who)")
        link.withLock { $0 = who == .nobody ? nil : "https://signal.group/#abc" }
    }
    func groupResetLink(chatId: String) throws {
        try record("reset")
        link.withLock { $0 = "https://signal.group/#new" }
    }
    func groupLink(chatId: String) throws -> String? { link.withLock { $0 } }
    func groupApprove(chatId: String, person: String) throws { try record("approve \(person)") }
    func groupDeny(chatId: String, person: String) throws { try record("deny \(person)") }
    func leaveGroup(chatId: String) throws { try record("leave") }
    func groupJoinInfo(link: String) throws -> JoinInfo { joinInfo.withLock { $0 } }
    func joinGroup(link: String) throws -> Joined { joinResult.withLock { $0 } }
}

@Suite("014 changing groups") struct GroupEditTests {
    @MainActor @Test func aNameIsTrimmedAndAnEmptyOneIsNotSent() async {
        let source = FakeGroups()
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(await model.rename("  Crew "))
        #expect(!(await model.rename("   ")))
        #expect(source.calls.withLock { $0 } == ["title Crew"])
    }

    @MainActor @Test func theRulesOfTheGroupAreShownAsNotAllowed() async {
        let source = FakeGroups()
        source.refusal.withLock { $0 = .NotAllowed(message: "no") }
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(!(await model.setAnnouncementsOnly(true)))
        #expect(model.failure == .notAllowed)
    }

    @MainActor @Test func aFailureThatIsNotTheRulesIsNotDoneAndClearsOnTheNextSuccess() async {
        let source = FakeGroups()
        source.refusal.withLock { $0 = .Declined(message: "x") }
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(!(await model.remove("p")))
        #expect(model.failure == .notDone)
        source.refusal.withLock { $0 = nil }
        #expect(await model.remove("p"))
        #expect(model.failure == nil)
    }

    @MainActor @Test func peopleWhoCouldOnlyBeInvitedAreReported() async {
        let source = FakeGroups()
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(await model.add(["a", "b"]))
        #expect(model.invited == ["b"])
        #expect(!(await model.add([])))
    }

    @MainActor @Test func whenAnAddFailsPartwayTheRestAreLeftAndTheFailureIsShown() async {
        let source = FakeGroups()
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(!(await model.add(["a", "b", "z", "c"])))
        #expect(model.notAdded == ["z", "c"] && model.failure == .notDone)
        #expect(await model.add(["a"]))
        #expect(model.notAdded.isEmpty && model.failure == nil)
    }

    @MainActor @Test func theLinkIsShownWhenTurnedOnAndGoneWhenTurnedOff() async {
        let source = FakeGroups()
        let model = GroupEditModel(chatID: "g:1", source: source)
        await model.setLink(.admins)
        #expect(model.link == "https://signal.group/#abc")
        await model.resetLink()
        #expect(model.link == "https://signal.group/#new")
        await model.setLink(.nobody)
        #expect(model.link == nil)
    }

    @MainActor @Test func leavingIsRemembered() async {
        let model = GroupEditModel(chatID: "g:1", source: FakeGroups())
        #expect(await model.leave() && model.left)
    }

    @MainActor @Test func aLeaveTheRulesRefuseLeavesTheUserInTheGroup() async {
        let source = FakeGroups()
        source.refusal.withLock { $0 = .NotAllowed(message: "last admin") }
        let model = GroupEditModel(chatID: "g:1", source: source)
        #expect(!(await model.leave()) && !model.left)
    }
}

@Suite("014 making a group") struct GroupCreateTests {
    @MainActor @Test func aGroupNeedsANameAndSomeone() {
        let model = GroupCreateModel(source: FakeGroups())
        #expect(!model.canCreate)
        model.title = "Crew"
        #expect(!model.canCreate)
        model.toggle("a")
        #expect(model.canCreate)
        model.toggle("a")
        #expect(!model.canCreate)
    }

    @MainActor @Test func aNameLongerThanSignalAllowsIsNotCreated() {
        let model = GroupCreateModel(source: FakeGroups())
        model.title = String(repeating: "x", count: 33)
        model.toggle("a")
        #expect(!model.canCreate)
    }

    @MainActor @Test func peopleGoInTheOrderTheyWereChosen() async {
        let source = FakeGroups()
        let model = GroupCreateModel(source: source)
        model.title = " Crew "
        model.toggle("b")
        model.toggle("a")
        #expect(await model.create())
        #expect(source.calls.withLock { $0 } == ["create Crew b,a"])
        #expect(model.created?.chatId == "g:1")
    }

    @MainActor @Test func aFailedCreationCanBeTriedAgain() async {
        let source = FakeGroups()
        source.refusal.withLock { $0 = .Declined(message: "x") }
        let model = GroupCreateModel(source: source)
        model.title = "Crew"
        model.toggle("a")
        #expect(!(await model.create()) && model.failed && model.canCreate)
    }
}

@Suite("014 joining by a link") struct GroupJoinTests {
    @Test func aGroupLinkIsFoundInText() {
        #expect(GroupJoinModel.containsLink("come: https://signal.group/#abc now") == "https://signal.group/#abc")
        #expect(GroupJoinModel.containsLink("https://example.com/x") == nil)
    }

    @MainActor @Test func theGroupIsShownBeforeJoining() async {
        let model = GroupJoinModel(link: "l", source: FakeGroups())
        await model.load()
        #expect(model.info?.title == "Friends" && model.canJoin)
    }

    @MainActor @Test func joiningOpensTheChatAndAskingWaits() async {
        let source = FakeGroups()
        let model = GroupJoinModel(link: "l", source: source)
        await model.load()
        await model.join()
        #expect(model.outcome == .joined(chatID: "g:1"))
        source.joinResult.withLock { $0 = .asked }
        let asking = GroupJoinModel(link: "l", source: source)
        await asking.load()
        await asking.join()
        #expect(asking.outcome == .asked)
    }

    @MainActor @Test func aRequestThatWaitsCannotBeMadeAgain() async {
        let source = FakeGroups()
        source.joinInfo.withLock { $0.waiting = true }
        let model = GroupJoinModel(link: "l", source: source)
        await model.load()
        #expect(!model.canJoin)
    }
}
