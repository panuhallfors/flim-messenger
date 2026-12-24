// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import Foundation
import Observation
import UIKit

/// What the whole app shares: the core, the model of where the app is, and the
/// changes that tell screens to look again.
@MainActor
@Observable
final class AppEnvironment {
    /// Light, dark or the phone's own; kept in the app's storage, since it is needed before the core opens (decision 019).
    var appearance = Appearance.stored() { didSet { appearance.store() } }
    let core: Core
    /// The microphone, shared by every chat so that one recording happens at a time.
    let recorder = MicrophoneRecorder()
    let app: AppModel
    let changes: ChangeCenter
    let refresh: RefreshModel
    let doorbell: DoorbellModel
    let briefs: BriefEnvironment
    let updates: UpdateModel
    let board = SystemNoticeBoard()
    /// A chat to open because its notification was tapped.
    var pendingChat: String?

    init() throws {
        core = try SharedCore.open(creatingKey: true)
        changes = ChangeCenter()
        refresh = RefreshModel(source: core, board: board, changes: changes)
        let profile = Bundle.main.path(forResource: "embedded", ofType: "mobileprovision").flatMap { try? Data(contentsOf: URL(fileURLWithPath: $0)) }
        doorbell = DoorbellModel(source: core, service: PushEnvironment.service(provisioningProfile: profile))
        updates = UpdateModel(
            source: core, installed: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0",
            expiry: ProfileExpiry.date(provisioningProfile: profile))
        let briefs = BriefEnvironment(core: core, changes: changes)
        self.briefs = briefs
        // Unlinking leaves no transcription keys or codes behind (decisions 009 and 024).
        app = AppModel(core: core, changes: changes, eraseKey: { SharedCore.deleteKey(); KeychainMethodStore().erase() })
    }

    func linkModel() -> LinkModel {
        LinkModel(backend: core, finished: { [app] in app.linked() })
    }

    func syncCounts() async -> (contacts: Int, groups: Int) {
        let core = core
        let counts = try? await background {
            (try core.contacts().count, try core.chats(filter: .groups).count)
        }
        return (counts?.0 ?? 0, counts?.1 ?? 0)
    }
}

extension AppEnvironment {
    /// "Turn on notifications": the phone asks, and if allowed gives a push address.
    func turnOnNotifications() async {
        await board.requestPermission()
        UIApplication.shared.registerForRemoteNotifications()
        // Only now is the explanation closed, so that nothing else asks while the phone does.
        doorbell.turnOn()
    }
}
