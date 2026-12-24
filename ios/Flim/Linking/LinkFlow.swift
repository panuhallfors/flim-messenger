// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The whole way from the welcome screen to a linked account (decision 008).
struct LinkFlow: View {
    @Bindable var model: LinkModel

    var body: some View {
        Group {
            switch model.step {
            case .welcome: WelcomeScreen(begin: model.begin)
            case .choosePath: ChoosePathScreen(choose: model.choose, back: model.back)
            case .name: NameScreen(model: model)
            case .code: CodeScreen(model: model)
            case .scanPairing: ScanPairingScreen(model: model)
            case .waitingForSignal: WaitingForSignalScreen(model: model)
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

}
