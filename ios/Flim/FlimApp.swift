// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import UserNotifications

/// The bare app of the proof: link, fetch, send, and show what the checks need.
/// The real screens replace it.
@main
struct FlimApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate

    var body: some Scene {
        WindowGroup {
            ProofView(model: delegate.model)
        }
    }
}

final class AppDelegate: NSObject, UIApplicationDelegate {
    let model = ProofModel()

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        application.registerForRemoteNotifications()
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        model.pushToken = token.map { String(format: "%02x", $0) }.joined()
    }
}
