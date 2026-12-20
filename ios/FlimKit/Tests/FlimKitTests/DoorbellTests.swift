// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeDoorbell: DoorbellSource {
    let events = Mutex<[String]>([])
    func doorbellConfigure(relayUrl: String) throws { events.withLock { $0.append("configure \(relayUrl)") } }
    func doorbellRegister(pushAddress: String, service: PushService) throws { events.withLock { $0.append("register \(pushAddress) \(service)") } }
    func doorbellSync() throws { events.withLock { $0.append("sync") } }
}

@Suite("022 doorbell") struct DoorbellTests {
    @Test func aBuildRunFromXcodeUsesTheTestPushServiceAndAllOthersTheRealOne() {
        let development = Data("xx<key>aps-environment</key>\n\t<string>development</string>yy".utf8)
        let production = Data("xx<key>aps-environment</key>\n\t<string>production</string>yy".utf8)
        #expect(PushEnvironment.service(provisioningProfile: development) == .apnsSandbox)
        #expect(PushEnvironment.service(provisioningProfile: production) == .apns)
        #expect(PushEnvironment.service(provisioningProfile: nil) == .apns)
    }

    @Test func theAddressIsTheTokenInHex() {
        #expect(PushEnvironment.address(token: Data([0x0a, 0xff, 0x10])) == "0aff10")
    }

    @MainActor @Test func theUserIsToldOnceAndThenNotAgain() async {
        let defaults = UserDefaults(suiteName: "t.\(UUID())")!
        let source = FakeDoorbell()
        let model = DoorbellModel(source: source, service: .apns, defaults: defaults)
        await model.start()
        #expect(model.step == .explaining)
        #expect(source.events.withLock { $0 } == ["configure https://push.flim.me", "sync"])
        model.turnOn()
        let next = DoorbellModel(source: source, service: .apns, defaults: defaults)
        await next.start()
        #expect(next.step == .done)
    }

    @MainActor @Test func aNewPushAddressIsGivenToTheRelayAndSynced() async {
        let source = FakeDoorbell()
        let model = DoorbellModel(source: source, service: .apnsSandbox, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.received(token: Data([1, 2]))
        #expect(source.events.withLock { $0 } == ["register 0102 apnsSandbox", "sync"])
    }
}
