// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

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

final class AppDelegate: NSObject, UIApplicationDelegate {
    /// Set once the core is open: push and background fetching need it (decisions 020 and 022).
    @MainActor var environment: AppEnvironment?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        true
    }
}
