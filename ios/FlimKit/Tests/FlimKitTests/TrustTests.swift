// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeTrust: TrustSource {
    let summaries = Mutex<[ChatSummary]>([])
    let blockedChats = Mutex<Set<String>>([])
    let log = Mutex<[String]>([])
    let blockedEntries = Mutex<[Blocked]>([])
    let number = Mutex<SafetyNumber?>(SafetyNumber(digits: String(repeating: "12345", count: 12), code: Data([1, 2])))
    let verified = Mutex(false)
    let scannedMatches = Mutex(true)
    let confirmation = Mutex(false)

    func chats(filter: ChatFilter) throws -> [ChatSummary] { filter == .requests ? summaries.withLock { $0.filter(\.request) } : summaries.withLock { $0 } }
    func acceptRequest(chatId: String) throws { log.withLock { $0.append("accept \(chatId)") } }
    func deleteChatForMe(chatId: String) throws { log.withLock { $0.append("deleteForMe \(chatId)") } }
    func deleteRequest(chatId: String) throws { log.withLock { $0.append("delete \(chatId)") } }
    func block(chatId: String) throws { blockedChats.withLock { $0.insert(chatId) }; log.withLock { $0.append("block \(chatId)") } }
    func unblock(chatId: String) throws {
        blockedChats.withLock { $0.remove(chatId) }
        blockedEntries.withLock { $0.removeAll { $0.chatId == chatId } }
        log.withLock { $0.append("unblock \(chatId)") }
    }
    func isBlocked(chatId: String) throws -> Bool { blockedChats.withLock { $0.contains(chatId) } }
    func blocked() throws -> [Blocked] { blockedEntries.withLock { $0 } }
    func title(chatId: String) throws -> Title { Title(name: ["c:z": "Zed", "c:a": "Anni", "g:b": "Book club"][chatId], number: nil) }
    func safetyNumber(chatId: String) throws -> SafetyNumber? { number.withLock { $0 } }
    func compareSafetyNumber(chatId: String, scanned: Data) throws -> Bool { scannedMatches.withLock { $0 } }
    func setVerified(chatId: String, verified: Bool) throws { self.verified.withLock { $0 = verified } }
    func isVerified(chatId: String) throws -> Bool { verified.withLock { $0 } }
    func needsConfirmation(chatId: String) throws -> Bool { confirmation.withLock { $0 } }
    func confirmSafetyNumberChange(chatId: String) throws { confirmation.withLock { $0 = false } }
}

@Suite("015 trust and requests") struct TrustTests {
    @MainActor @Test func aRequestOffersAcceptDeleteAndBlockInPlaceOfTheComposer() async {
        let source = FakeTrust()
        source.summaries.withLock { $0 = [summary("c:r", request: true)] }
        let model = TrustModel(chatID: "c:r", source: source)
        await model.load()
        #expect(model.state == .request)
        await model.accept()
        #expect(model.state == .normal)
        #expect(source.log.withLock { $0 } == ["accept c:r"])
    }

    @MainActor @Test func deletingARequestClosesItAndBlockingKeepsTheChatBlocked() async {
        let source = FakeTrust()
        source.summaries.withLock { $0 = [summary("c:r", request: true)] }
        let deleted = TrustModel(chatID: "c:r", source: source)
        await deleted.deleteRequest()
        #expect(deleted.finished)
        let blocked = TrustModel(chatID: "c:r", source: source)
        await blocked.block()
        #expect(blocked.state == .blocked && !blocked.finished)
        await blocked.load()
        #expect(blocked.state == .blocked)
        await blocked.unblock()
        #expect(blocked.state == .normal)
    }

    @Test func theSafetyNumberIsTwelveGroupsOfFiveDigits() {
        let groups = SafetyNumberModel.groups(String(repeating: "12345", count: 12))
        #expect(groups.count == 12)
        #expect(groups.allSatisfy { $0 == "12345" })
        #expect(SafetyNumberModel.groups("12345 678").count == 2)
    }

    @MainActor @Test func aMatchingCodeVerifiesAndAMismatchSaysSoAndChangesNothing() async {
        let source = FakeTrust()
        let model = SafetyNumberModel(chatID: "c:a", source: source)
        await model.load()
        #expect(model.digits.count == 12 && model.code == Data([1, 2]) && !model.verified)
        source.scannedMatches.withLock { $0 = false }
        await model.compare(scanned: Data([9]))
        #expect(model.comparison == .mismatch && !model.verified)
        source.scannedMatches.withLock { $0 = true }
        await model.compare(scanned: Data([1, 2]))
        #expect(model.comparison == .match && model.verified)
        await model.setVerified(false)
        #expect(!model.verified)
    }

    @MainActor @Test func withoutAConversationThereIsNoNumberToCompare() async {
        let source = FakeTrust()
        source.number.withLock { $0 = nil }
        let model = SafetyNumberModel(chatID: "c:a", source: source)
        await model.load()
        #expect(model.unavailable && model.digits.isEmpty)
    }

    @MainActor @Test func theBlockedListHasPeopleThenGroupsEachFromAToZAndUnblocksFromTheList() async {
        let source = FakeTrust()
        source.blockedEntries.withLock {
            $0 = [
                Blocked(kind: "aci", value: "z", chatId: "c:z"), Blocked(kind: "group", value: "b", chatId: "g:b"),
                Blocked(kind: "aci", value: "a", chatId: "c:a"), Blocked(kind: "number", value: "+358401234567", chatId: nil),
            ]
        }
        let model = BlockedListModel(source: source)
        #expect(!model.isEmpty)
        await model.load()
        #expect(model.people.map(\.name) == [.text("+358401234567"), .text("Anni"), .text("Zed")])
        #expect(model.groups.map(\.name) == [.text("Book club")])
        #expect(model.count == 4)
        await model.unblock(model.people.first { $0.chatID == "c:a" }!)
        #expect(model.count == 3)
        await model.unblock(model.people.first { $0.chatID == nil }!)
        #expect(model.count == 3, "a number with no chat cannot be unblocked from here")
    }

    @MainActor @Test func anEmptyBlockedListSaysSoOnlyAfterLoading() async {
        let model = BlockedListModel(source: FakeTrust())
        #expect(!model.isEmpty)
        await model.load()
        #expect(model.isEmpty)
    }

    @Test func aChangedNumberAsksBeforeTheNextMessage() async {
        let source = FakeTrust()
        source.confirmation.withLock { $0 = true }
        #expect(await SendConfirmation.needed(chatID: "c:a", source: source))
        await SendConfirmation.confirm(chatID: "c:a", source: source)
        #expect(await !SendConfirmation.needed(chatID: "c:a", source: source))
    }
}

@Suite("015 safety number code") struct QRPayloadTests {
    /// Builds the bits of a byte-mode segment, as a QR encoder does.
    private func segment(_ bytes: [UInt8], countBits: Int) -> Data {
        var bits: [Int] = [0, 1, 0, 0]
        for i in stride(from: countBits - 1, through: 0, by: -1) { bits.append((bytes.count >> i) & 1) }
        for byte in bytes { for i in stride(from: 7, through: 0, by: -1) { bits.append(Int(byte >> UInt8(i)) & 1) } }
        bits += [0, 0, 0, 0]  // terminator
        while bits.count % 8 != 0 { bits.append(0) }
        return Data(stride(from: 0, to: bits.count, by: 8).map { start in
            UInt8(bits[start..<start + 8].reduce(0) { $0 << 1 | $1 })
        })
    }

    @Test func rawBytesComeBackExactlyIncludingOnesATextValueWouldDamage() {
        let bytes: [UInt8] = [0x00, 0xFF, 0x80, 0x0A, 0xC3, 0x28, 0x7F]
        #expect(QRPayload.byteModeData(payload: segment(bytes, countBits: 8), version: 5) == Data(bytes))
        let long = (0..<150).map { UInt8($0 & 0xFF) }
        #expect(QRPayload.byteModeData(payload: segment(long, countBits: 16), version: 12) == Data(long))
    }

    @Test func otherModesAndShortPayloadsAreNotRead() {
        #expect(QRPayload.byteModeData(payload: Data([0b0001_0000, 0]), version: 1) == nil)
        #expect(QRPayload.byteModeData(payload: Data([0b0100_0000, 0b1000_0000]), version: 1) == nil)
        #expect(QRPayload.byteModeData(payload: Data(), version: 1) == nil)
    }
}

final class FakeInfo: ChatInfoSource {
    func title(chatId: String) throws -> Title { Title(name: ["g:b": "Book club", "c:x": "Xavier", "c:m": "Mina", "c:me": "Me"][chatId], number: nil) }
    func group(chatId: String) throws -> GroupState? {
        GroupState(
            revision: 3, title: "Book club", description: "Monthly", timer: 604_800,
            members: [Member(id: "x", admin: false), Member(id: "m", admin: false), Member(id: "me", admin: true)],
            invited: ["i"], requesting: [], whoCanEditDetails: .admins, whoCanAddMembers: .members, linkAccess: .nobody,
            announcementsOnly: false)
    }
    func groupPermissions(chatId: String) throws -> Permissions? { nil }
    func isVerified(chatId: String) throws -> Bool { false }
    func isBlocked(chatId: String) throws -> Bool { false }
    func shared(chatId: String, kind: SharedKind, limit: UInt32) throws -> [StoredMessage] { [message(id: 1), message(id: 2)] }
    func ownId() throws -> String? { "me" }
}

@Suite("014 group info") struct GroupInfoTests {
    @MainActor @Test func membersListAdminsFirstThenAToZAndMarkTheUser() async {
        let model = ChatInfoModel(chatID: "g:b", source: FakeInfo())
        await model.load()
        #expect(model.members.map(\.id) == ["me", "m", "x"])
        #expect(model.members.first?.isYou == true)
        #expect(model.description == "Monthly" && model.timer == 604_800 && model.invited == 1 && model.mediaCount == 2)
        #expect(model.kind == .group)
    }
}
