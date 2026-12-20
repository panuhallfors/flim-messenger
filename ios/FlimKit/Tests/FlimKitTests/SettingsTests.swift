// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeSettings: SettingsSource {
    let stored = Mutex(Settings(reactionNotifications: true, readReceipts: nil, typingIndicators: nil, linkPreviews: nil, sendSummaries: .ask))
    let account = Mutex(InForce(readReceipts: true, typingIndicators: false, linkPreviews: true))
    func settings() throws -> Settings { stored.withLock { $0 } }
    func setSettings(settings: Settings) throws { stored.withLock { $0 = settings } }
    func settingsInForce() throws -> InForce {
        let mine = stored.withLock { $0 }
        let theirs = account.withLock { $0 }
        return InForce(readReceipts: mine.readReceipts ?? theirs.readReceipts, typingIndicators: mine.typingIndicators ?? theirs.typingIndicators, linkPreviews: mine.linkPreviews ?? theirs.linkPreviews)
    }
    func blocked() throws -> [Blocked] { [] }
    func logText() throws -> String { "line one\nline two" }
    let profile = Mutex(OwnProfile(name: "Panu", picture: nil))
    let refreshed = Mutex(OwnProfile(name: "Panu H", picture: Data([1])))
    let offline = Mutex(false)
    func ownProfile() throws -> OwnProfile { profile.withLock { $0 } }
    func refreshOwnProfile() throws -> OwnProfile {
        if offline.withLock({ $0 }) { throw FlimCoreBindings.Error.Declined(message: "offline") }
        return refreshed.withLock { $0 }
    }
}

final class FakeCalls: CallSource {
    let ringing = Mutex<[Ringing]>([])
    func ringingCalls() throws -> [Ringing] { ringing.withLock { $0 } }
    func chats(filter: ChatFilter) throws -> [ChatSummary] { [summary("c:anni")] }
}

@Suite("019 the user's own name") struct OwnProfileTests {
    @MainActor @Test func whatIsKeptShowsFirstAndSignalsAnswerReplacesIt() async {
        let source = FakeSettings()
        let model = SettingsModel(source: source, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.loadProfile()
        #expect(model.profile?.name == "Panu H" && model.profile?.picture != nil)
    }

    @MainActor @Test func offlineTheKeptNameStays() async {
        let source = FakeSettings()
        source.offline.withLock { $0 = true }
        let model = SettingsModel(source: source, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.loadProfile()
        #expect(model.profile?.name == "Panu")
    }
}

@Suite("018 and 019 calls banner and settings") struct SettingsTests {
    @MainActor @Test func theSwitchesShowTheAccountUntilTheUserChoosesHere() async {
        let source = FakeSettings()
        let model = SettingsModel(source: source, defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.load()
        #expect(model.readReceipts && !model.typingIndicators && model.linkPreviews)
        await model.setReadReceipts(false)
        #expect(!model.readReceipts)
        #expect(source.stored.withLock { $0 }.readReceipts == false)
        #expect(source.stored.withLock { $0 }.typingIndicators == nil)
    }

    @MainActor @Test func reactionNotificationsStartOnAndSummariesStartAsAsk() async {
        let model = SettingsModel(source: FakeSettings(), defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        await model.load()
        #expect(model.reactionNotifications && model.summaries == .ask)
        await model.setSummaries(.off)
        #expect(model.summaries == .off)
    }

    @MainActor @Test func appearanceIsKeptInTheApp() {
        let defaults = UserDefaults(suiteName: "t.\(UUID())")!
        let model = SettingsModel(source: FakeSettings(), defaults: defaults)
        #expect(model.appearance == .system)
        model.appearance = .dark
        #expect(Appearance.stored(defaults) == .dark)
    }

    @MainActor @Test func theLogIsWrittenToAFileToShare() async throws {
        let model = SettingsModel(source: FakeSettings(), defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        let url = try #require(await model.logFile(in: FileManager.default.temporaryDirectory))
        #expect(try String(contentsOf: url, encoding: .utf8).contains("line two"))
    }

    @MainActor @Test func aRingingCallShowsWhoAndCanBeDismissedUntilItStops() async {
        let calls = FakeCalls()
        let model = CallBannerModel(source: calls)
        await model.refresh()
        #expect(model.banner == nil)
        calls.ringing.withLock { $0 = [Ringing(chatId: "c:anni", kind: .voice, since: 10)] }
        await model.refresh()
        #expect(model.banner?.name == .text("Anni Virtanen"))
        #expect(model.banner?.key == "call.banner.person %@")
        model.dismiss()
        await model.refresh()
        #expect(model.banner == nil)
        calls.ringing.withLock { $0 = [] }
        await model.refresh()
        calls.ringing.withLock { $0 = [Ringing(chatId: "c:anni", kind: .group, since: 90)] }
        await model.refresh()
        #expect(model.banner?.key == "call.banner.group %@")
    }
}
