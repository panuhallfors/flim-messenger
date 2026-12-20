// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import BackgroundTasks
import SwiftUI
import UserNotifications

@main
struct FlimApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate
    @State private var environment: AppEnvironment?
    @State private var failure: String?

    private func scheme(for appearance: Appearance) -> ColorScheme? {
        switch appearance {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }

    var body: some Scene {
        WindowGroup {
            Group {
                if let environment {
                    RootView(environment: environment)
                } else if let failure {
                    Text(failure).padding()
                } else {
                    ProgressView()
                }
            }
            .preferredColorScheme(environment.map { scheme(for: $0.appearance) } ?? nil)
            .flimTheme()
            .task {
                guard environment == nil else { return }
                do {
                    let made = try AppEnvironment()
                    delegate.environment = made
                    environment = made
                } catch {
                    failure = String(describing: error)
                }
            }
        }
    }
}

final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    /// Set once the core is open: push and background fetching need it (decisions 020 and 022).
    @MainActor var environment: AppEnvironment?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        // The phone decides when this runs; each run asks for the next (decision 020).
        BGTaskScheduler.shared.register(forTaskWithIdentifier: RefreshSchedule.taskIdentifier, using: nil) { [weak self] task in
            let once = OnceBox()
            let work = Task { @MainActor in
                await self?.environment?.refresh.run(seconds: 25, linger: 0)
                if once.take() { task.setTaskCompleted(success: true) }
            }
            task.expirationHandler = {
                work.cancel()
                if once.take() { task.setTaskCompleted(success: false) }
            }
        }
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        Task { @MainActor in await environment?.doorbell.received(token: deviceToken) }
    }

    /// A notification was tapped: open its chat.
    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        guard let chat = response.notification.request.content.userInfo["chat"] as? String else { return }
        await MainActor.run { environment?.pendingChat = chat }
    }

    /// A message for a chat other than the open one shows as a quiet banner inside Flim.
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .list]
    }
}
