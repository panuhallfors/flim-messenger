// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI
import XCTest

@testable import Flim

/// One snapshot for each board whose screen needs nothing but values to be drawn. The screens that
/// need a chat, a model or the core are drawn from fixtures in `FixtureScreens.swift`.
@MainActor
final class ScreenSnapshotTests: XCTestCase {
    func testS01Welcome() { Snapshot.check("S01-welcome") { WelcomeScreen(begin: {}) } }
    func testS01bChoosePath() { Snapshot.check("S01b-choose-path") { ChoosePathScreen(choose: { _ in }, back: {}) } }
    func testS04Syncing() { Snapshot.check("S04-syncing") { SyncingScreen(contacts: 128, groups: 9, proceed: {}) } }
    func testS04bAboutNotifications() { Snapshot.check("S04b-about-notifications") { AboutNotificationsScreen(turnOn: {}, skip: {}) } }
    func testS05AskTranscription() { Snapshot.check("S05-ask-transcription") { TranscriptionAsk(choose: {}, notNow: {}) } }
    func testLinkFailureTimedOut() { Snapshot.check("S02-failure") { LinkFailureScreen(failure: .expired, again: {}, otherPath: {}) } }
}
