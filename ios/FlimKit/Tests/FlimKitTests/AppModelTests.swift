// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeAppCore: AppCore {
    let state = Mutex(LinkState.linked)
    let log = Mutex<[String]>([])
    let unlinkFails = Mutex(false)
    let expiry = Mutex<UInt64?>(nil)

    func linkState() throws -> LinkState { state.withLock { $0 } }
    func started() throws { log.withLock { $0.append("started") } }
    func nextExpiry() throws -> UInt64? { expiry.withLock { $0 } }
    func unlink() throws {
        log.withLock { $0.append("unlink") }
        state.withLock { $0 = .notLinked }
        if unlinkFails.withLock({ $0 }) { throw FlimCoreBindings.Error.Network(message: "offline") }
    }
    func deleteEverything() throws {
        log.withLock { $0.append("delete") }
        state.withLock { $0 = .notLinked }
    }
    func contacts() throws -> [Contact] { [] }
    func chats(filter: ChatFilter) throws -> [ChatSummary] { [] }
}

@Suite("009 local data") struct AppModelTests {
    @MainActor @Test func theAppStartsByClosingWhatWasLeftOpenThenReadsTheLinkState() async {
        let core = FakeAppCore()
        let model = AppModel(core: core)
        #expect(model.phase == .starting)
        await model.start()
        #expect(core.log.withLock { $0 } == ["started"])
        #expect(model.phase == .linked)
    }

    @MainActor @Test func aDeviceSignalRemovedKeepsItsChatsAndOffersLinkingAgainOrDeleting() async {
        let core = FakeAppCore()
        core.state.withLock { $0 = .unlinked }
        let model = AppModel(core: core)
        await model.start()
        #expect(model.phase == .unlinkedElsewhere)
        await model.deleteEverything()
        #expect(core.log.withLock { $0 }.contains("delete"))
        #expect(model.phase == .needsLinking)
    }

    @MainActor @Test func unlinkingErasesTheKeyAndReturnsToTheWelcomeScreen() async {
        let core = FakeAppCore()
        let erased = Mutex(0)
        let model = AppModel(core: core, eraseKey: { erased.withLock { $0 += 1 } })
        await model.start()
        await model.unlink()
        #expect(model.phase == .needsLinking)
        #expect(erased.withLock { $0 } == 1)
        #expect(!model.signalNotTold)
    }

    @MainActor @Test func unlinkingWithoutAConnectionStillErasesAndTellsTheUserToCheckSignal() async {
        let core = FakeAppCore()
        core.unlinkFails.withLock { $0 = true }
        let erased = Mutex(0)
        let model = AppModel(core: core, eraseKey: { erased.withLock { $0 += 1 } })
        await model.unlink()
        #expect(model.phase == .needsLinking)
        #expect(erased.withLock { $0 } == 1)
        #expect(model.signalNotTold)
    }

    @MainActor @Test func nextExpiryIsTurnedIntoAWaiting() async {
        let core = FakeAppCore()
        let now = Date(timeIntervalSince1970: 1_000)
        let model = AppModel(core: core, now: { now })
        #expect(await model.untilNextExpiry() == nil)
        core.expiry.withLock { $0 = 1_030_000 }
        let wait = await model.untilNextExpiry()
        #expect(wait == .seconds(30.2))
        core.expiry.withLock { $0 = 500_000 }
        #expect(await model.untilNextExpiry() == .seconds(0.2))
    }

    @Test func changesCloseTogetherBecomeOneAndEachListenerGetsThem() async {
        let center = ChangeCenter()
        let first = center.changes()
        let second = center.changes()
        center.post()
        center.post()
        center.post()
        var firstCount = 0
        for await _ in first {
            firstCount += 1
            break
        }
        var secondCount = 0
        for await _ in second {
            secondCount += 1
            break
        }
        #expect(firstCount == 1 && secondCount == 1)
    }
}
