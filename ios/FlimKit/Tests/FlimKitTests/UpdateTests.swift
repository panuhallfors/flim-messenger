// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeUpdates: UpdateSource {
    let stored = Mutex(UpdateStatus.current)
    let found = Mutex(UpdateStatus.current)
    let asked = Mutex<[String]>([])
    func checkForUpdate(url: String, platform: String, installed: String, now: Int64) throws -> UpdateStatus {
        asked.withLock { $0.append("\(url) \(platform) \(installed)") }
        return found.withLock { $0 }
    }
    func updateStatus() throws -> UpdateStatus { stored.withLock { $0 } }
}

@Suite("003 and 004 updates") struct UpdateTests {
    let day: TimeInterval = 86_400

    @Test func theProfilesEndDateIsReadFromTheBuildsSigning() {
        let profile = Data("junk<key>ExpirationDate</key>\n\t<date>2027-02-03T04:05:06Z</date>more".utf8)
        let date = ProfileExpiry.date(provisioningProfile: profile)
        #expect(date == Date(timeIntervalSince1970: 1_801_627_506))
        #expect(ProfileExpiry.date(provisioningProfile: nil) == nil)
        #expect(ProfileExpiry.date(provisioningProfile: Data("nothing".utf8)) == nil)
    }

    @Test func theNoteStartsThirtyDaysBeforeTheEnd() {
        let end = Date(timeIntervalSince1970: 10_000_000)
        #expect(!ProfileExpiry.isNear(end, now: end.addingTimeInterval(-31 * day)))
        #expect(ProfileExpiry.isNear(end, now: end.addingTimeInterval(-29 * day)))
    }

    @MainActor @Test func aTooOldVersionTurnsSendingOffAndAsksTheSiteForTheVersionFile() async {
        let source = FakeUpdates()
        source.found.withLock { $0 = .required }
        let model = UpdateModel(source: source, installed: "0.1.0", expiry: nil, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.check()
        #expect(model.requiresUpdate && model.hasQuietRow)
        #expect(source.asked.withLock { $0 } == ["https://flim.me/versions.json ios 0.1.0"])
    }

    @MainActor @Test func aNewerVersionGivesOneNoteThatStaysAwayOnceDismissed() async {
        let source = FakeUpdates()
        source.found.withLock { $0 = .available }
        let defaults = UserDefaults(suiteName: "t.\(UUID())")!
        let model = UpdateModel(source: source, installed: "0.1.0", expiry: nil, defaults: defaults)
        await model.check()
        #expect(model.note == .newVersion && !model.requiresUpdate)
        model.dismissNote()
        #expect(model.note == nil && model.hasQuietRow)
        let later = UpdateModel(source: source, installed: "0.1.0", expiry: nil, defaults: defaults)
        #expect(later.note == nil)
    }

    @MainActor @Test func aNearingExpiryUsesTheSameNoteWithTheDate() async {
        let end = Date(timeIntervalSince1970: 10_000_000)
        let model = UpdateModel(source: FakeUpdates(), installed: "0.1.0", expiry: end, defaults: UserDefaults(suiteName: "t.\(UUID())")!, now: { end.addingTimeInterval(-10 * 86_400) })
        #expect(model.note == .expires(end))
    }

    @MainActor @Test func aCurrentVersionSaysNothing() async {
        let model = UpdateModel(source: FakeUpdates(), installed: "0.1.0", expiry: nil, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.check()
        #expect(model.note == nil && !model.hasQuietRow && !model.requiresUpdate)
    }
}
