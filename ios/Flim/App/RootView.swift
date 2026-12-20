// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Chooses between linking and the chats (decisions 008 and 009).
struct RootView: View {
    let environment: AppEnvironment
    @State private var link: LinkModel?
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
        .alert("settings.signalNotTold", isPresented: .constant(app.signalNotTold)) {
            Button("common.done") { app.acknowledgeSignalNotTold() }
        } message: {
            Text("settings.signalNotTold.message")
        }
    }

    private func makeLink() -> LinkModel {
        let model = environment.linkModel()
        DispatchQueue.main.async { link = model }
        return model
    }
}
