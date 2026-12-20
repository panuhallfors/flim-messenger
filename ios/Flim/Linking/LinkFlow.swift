// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The whole way from the welcome screen to a linked account (decision 008).
struct LinkFlow: View {
    @Bindable var model: LinkModel
    let syncCounts: () async -> (contacts: Int, groups: Int)
    @State private var counts = (contacts: 0, groups: 0)

    var body: some View {
        Group {
            switch model.step {
            case .welcome: WelcomeScreen(begin: model.begin)
            case .choosePath: ChoosePathScreen(choose: model.choose, back: model.back)
            case .name: NameScreen(model: model)
            case .code: CodeScreen(model: model)
            case .scanPairing: ScanPairingScreen(model: model)
            case .waitingForSignal: WaitingForSignalScreen(model: model)
            case .syncing:
                SyncingScreen(contacts: counts.contacts, groups: counts.groups, proceed: model.syncFinished)
                    .task { await watchSync() }
            case .done: Color.clear
            case .failed(let failure):
                LinkFailureScreen(
                    failure: failure, again: model.linkAgain,
                    otherPath: { model.choose(.otherPhone) })
            }
        }
        .replaceAccountAlert(model)
        .animation(.easeInOut(duration: 0.2), value: model.step)
    }

    /// Moves on by itself once contacts have arrived, or after a while.
    private func watchSync() async {
        for second in 0..<60 {
            counts = await syncCounts()
            if counts.contacts > 0 && second >= 3 { break }
            try? await Task.sleep(for: .seconds(1))
        }
        model.syncFinished()
    }
}
