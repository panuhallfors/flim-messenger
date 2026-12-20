// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Chooses between linking and the chats (decisions 008 and 009).
struct RootView: View {
    let environment: AppEnvironment
    @State private var link: LinkModel?
    @Environment(\.scenePhase) private var scenePhase
    @State private var connection: Task<Void, Never>?
    @Environment(\.palette) private var palette

    var body: some View {
        let app = environment.app
        Group {
            switch app.phase {
            case .starting:
                ProgressView()
            case .needsLinking:
                LinkFlow(model: link ?? makeLink(), syncCounts: environment.syncCounts)
            case .linked, .unlinkedElsewhere:
                HomeScreen(environment: environment)
            }
        }
        .task { await app.start() }
        // Open: connected all the time. Leaving the screen: back to fetching when the phone allows (decision 020).
        .onChange(of: scenePhase, initial: true) { _, phase in
            let previous = connection
            previous?.cancel()
            connection = nil
            // Leaving the screen asks the phone for a refresh 15 minutes ahead (decision 020).
            if phase == .background, app.phase == .linked {
                Task { await environment.board.scheduleRefresh(notBefore: RefreshSchedule.next(from: Date())) }
            }
            guard phase == .active, app.phase == .linked || app.phase == .unlinkedElsewhere else { return }
            if app.phase == .linked { connection = listen(after: previous) }
        }
        .onChange(of: app.phase) { _, phase in
            if phase == .linked, scenePhase == .active, connection == nil { connection = listen(after: nil) }
        }
        .alert("settings.signalNotTold", isPresented: .constant(app.signalNotTold)) {
            Button("common.done") { app.acknowledgeSignalNotTold() }
        } message: {
            Text("settings.signalNotTold.message")
        }
    }

    /// Listens once the earlier connection has let go of the fetch lock (decision 035).
    private func listen(after previous: Task<Void, Never>?) -> Task<Void, Never> {
        Task {
            await previous?.value
            await environment.refresh.stayConnected()
        }
    }

    private func makeLink() -> LinkModel {
        let model = environment.linkModel()
        DispatchQueue.main.async { link = model }
        return model
    }
}
