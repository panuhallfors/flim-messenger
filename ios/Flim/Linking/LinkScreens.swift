// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The frame every linking screen shares: back button, title, text, content, one action.
struct LinkScaffold<Content: View, Action: View>: View {
    var title: LocalizedStringKey?
    var heading: LocalizedStringKey
    var message: LocalizedStringKey?
    var back: (() -> Void)?
    @ViewBuilder var content: Content
    @ViewBuilder var action: Action
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                if let back {
                    GlassCircleButton(systemImage: "chevron.left", label: "common.back", size: 44, action: back)
                } else {
                    Color.clear.frame(width: 44, height: 44)
                }
                Text(title ?? "link.title").font(.system(size: 17, weight: .semibold)).frame(maxWidth: .infinity)
                Color.clear.frame(width: 44, height: 44)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 10)
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text(heading).font(.system(size: 26, weight: .bold)).tracking(-0.5).accessibilityAddTraits(.isHeader)
                    if let message {
                        Text(message).font(.system(size: 15.5)).foregroundStyle(Color(palette.textSecondary)).padding(.top, 8)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    content.padding(.top, 20)
                }
                .padding(.horizontal, 28)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            action.padding(.horizontal, 24).padding(.bottom, 24).padding(.top, 12)
        }
        .background(Canvas())
    }
}

/// A full-width primary button (52 high) or a glass one.
struct WideButton: View {
    let title: LocalizedStringKey
    var primary = true
    let action: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: action) {
            Text(title).font(.system(size: 17, weight: .semibold))
                .foregroundStyle(Color(primary ? palette.primaryOnFill : palette.textPrimary))
                .frame(maxWidth: .infinity, minHeight: 52)
                .background {
                    if primary {
                        Capsule().fill(Color(palette.primaryFill)).shadow(color: Color(palette.primaryShadow.color), radius: 4, y: 2)
                    } else {
                        Color.clear.glass(in: Capsule())
                    }
                }
        }
        .buttonStyle(.plain)
    }
}

/// Numbered steps in a card, such as "Open Signal on your phone".
struct NumberedSteps: View {
    let steps: [LocalizedStringKey]
    @Environment(\.palette) private var palette

    var body: some View {
        Card {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                if index > 0 { RowDivider(inset: 56) }
                HStack(spacing: 14) {
                    Text("\(index + 1)").font(.system(size: 13.5, weight: .semibold))
                        .foregroundStyle(Color(palette.avatarForeground))
                        .frame(width: 26, height: 26).background(Color(palette.avatarBackground), in: Circle())
                    Text(step).font(.system(size: 15.5)).frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 16).padding(.vertical, 13)
            }
        }
        .padding(.horizontal, -Metrics.screenMargin)
    }
}

struct WelcomeScreen: View {
    let begin: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            Spacer()
            HStack(spacing: 12) {
                Image(systemName: "bubble.left.fill").font(.system(size: 24)).foregroundStyle(Color(palette.primaryOnFill))
                    .frame(width: 56, height: 56).background(Color(palette.primaryFill), in: RoundedRectangle(cornerRadius: 18))
                Text("Flim").font(.system(size: 44, weight: .heavy)).tracking(-1.2)
            }
            Text("link.welcome.heading").font(.system(size: 30, weight: .bold)).tracking(-0.8)
            Text("link.welcome.body").font(.system(size: 16.5)).foregroundStyle(Color(palette.textSecondary))
            Capsule().fill(LinearGradient(palette.line)).frame(height: palette.line.width)
            VStack(alignment: .leading, spacing: 12) {
                ForEach(["link.welcome.point1", "link.welcome.point2", "link.welcome.point3"], id: \.self) { key in
                    Label { Text(LocalizedStringKey(key)).foregroundStyle(Color(palette.textBrief)) } icon: {
                        Image(systemName: "checkmark").foregroundStyle(Color(palette.icon))
                    }
                    .font(.system(size: 15.5))
                }
            }
            Spacer()
            WideButton(title: "link.welcome.action", action: begin)
            Text("link.welcome.independent").font(.system(size: 12.5)).foregroundStyle(Color(palette.textSecondary))
        }
        .padding(.horizontal, 28)
        .padding(.bottom, 24)
        .background(Canvas())
    }
}

struct ChoosePathScreen: View {
    let choose: (LinkModel.Path) -> Void
    let back: () -> Void

    var body: some View {
        LinkScaffold(heading: "link.path.heading", message: "link.path.message", back: back) {
            VStack(spacing: 12) {
                WideButton(title: "link.path.thisPhone") { choose(.thisPhone) }
                WideButton(title: "link.path.otherPhone", primary: false) { choose(.otherPhone) }
            }
        } action: {
            Text("link.historyNote").font(.system(size: 13)).multilineTextAlignment(.center)
        }
    }
}

struct NameScreen: View {
    @Bindable var model: LinkModel
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        LinkScaffold(heading: "link.name.heading", message: "link.name.message", back: model.back) {
            VStack(alignment: .leading, spacing: 8) {
                Text("link.name.label").font(.flim(Typography.sectionHeader)).foregroundStyle(Color(palette.textSecondary))
                TextField("link.name.label", text: $model.deviceName)
                    .focused($focused)
                    .font(.system(size: 16.5))
                    .padding(.horizontal, 18)
                    .frame(height: 50)
                    .background(Color(palette.surface.top), in: Capsule())
                    .overlay { Capsule().strokeBorder(Color(palette.controlAccent).opacity(focused ? 0.45 : 0.15), lineWidth: 1) }
                    .tint(Color(palette.controlAccent))
                    .submitLabel(.continue)
                    .onSubmit { model.nameConfirmed() }
                Text("link.name.footnote").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                if model.path == .otherPhone {
                    Text("link.historyNote").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                }
            }
        } action: {
            WideButton(title: "link.name.action", action: model.nameConfirmed).opacity(model.canContinueFromName ? 1 : 0.4)
                .disabled(!model.canContinueFromName)
        }
        .onAppear { focused = true }
    }
}

/// Signal on another phone: the code, renewed every 45 seconds.
struct CodeScreen: View {
    let model: LinkModel
    @Environment(\.palette) private var palette

    var body: some View {
        LinkScaffold(heading: "link.code.heading", message: "link.code.message", back: model.back) {
            VStack(spacing: 12) {
                Group {
                    if let code = model.code, !model.codesRanOut {
                        QRCodeView(text: code).padding(16)
                    } else if model.codesRanOut {
                        Color.clear
                    } else {
                        ProgressView().frame(maxWidth: .infinity).padding(60)
                    }
                }
                .frame(width: 240, height: 240)
                .background(Color.white, in: RoundedRectangle(cornerRadius: 24))
                .shadow(color: Color(palette.surfaceShadow.last?.color ?? .init(hex: 0)), radius: 12, y: 8)
                if model.codesRanOut {
                    PrimaryCapsuleButton(title: "link.code.showNew", action: model.showCode)
                } else {
                    Text("link.code.countdown \(model.secondsLeft)").font(.flim(Typography.footnote))
                        .foregroundStyle(Color(palette.textSecondary))
                }
                NumberedSteps(steps: ["link.step.open", "link.step.settings", "link.step.scan"]).padding(.top, 10)
            }
            .frame(maxWidth: .infinity)
        } action: {
            EmptyView()
        }
        .task {
            while !Task.isCancelled {
                model.tick()
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }
}

/// Signal on this phone, step one: scan the pairing code that the page shows.
struct ScanPairingScreen: View {
    let model: LinkModel
    @State private var cameraDenied = false
    @State private var pasted = ""
    @Environment(\.palette) private var palette

    var body: some View {
        LinkScaffold(heading: "link.pair.heading", message: "link.pair.message", back: model.back) {
            VStack(spacing: 16) {
                if cameraDenied {
                    Text("link.pair.cameraDenied").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                    TextField("link.pair.paste", text: $pasted).textInputAutocapitalization(.never).autocorrectionDisabled()
                        .padding(.horizontal, 18).frame(height: 50).glass(in: Capsule())
                    PrimaryCapsuleButton(title: "common.done") { model.pairingScanned(pasted) }
                } else {
                    PairingScanner(found: model.pairingScanned, denied: { cameraDenied = true })
                        .frame(height: 320)
                        .clipShape(RoundedRectangle(cornerRadius: Metrics.cardRadius))
                }
                Text("link.pair.address \(Endpoints.linkPage)").font(.system(size: 15.5, weight: .semibold))
            }
        } action: {
            EmptyView()
        }
    }
}

/// Signal on this phone, step two: the user is in Signal, scanning the page's code.
struct WaitingForSignalScreen: View {
    let model: LinkModel
    var body: some View {
        LinkScaffold(heading: "link.wait.heading", message: "link.wait.message") {
            VStack(spacing: 16) {
                NumberedSteps(steps: ["link.step.open", "link.step.settings", "link.step.scanOther", "link.step.back"])
                ProgressView()
            }
        } action: {
            EmptyView()
        }
    }
}

struct SyncingScreen: View {
    let contacts: Int
    let groups: Int
    let proceed: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        LinkScaffold(heading: "link.sync.heading", message: "link.sync.message") {
            VStack(spacing: 18) {
                ProgressView().controlSize(.large)
                Card {
                    HStack { Text("link.sync.contacts"); Spacer(); Text("\(contacts)").foregroundStyle(Color(palette.textSecondary)) }
                        .padding(14)
                    RowDivider(inset: 14)
                    HStack { Text("link.sync.groups"); Spacer(); Text("\(groups)").foregroundStyle(Color(palette.textSecondary)) }
                        .padding(14)
                }
                .padding(.horizontal, -Metrics.screenMargin)
            }
        } action: {
            WideButton(title: "common.continue", primary: false, action: proceed)
        }
    }
}

struct LinkFailureScreen: View {
    let failure: LinkFailure
    let again: () -> Void
    let otherPath: () -> Void

    private var message: LocalizedStringKey {
        switch failure {
        case .expired: "link.failed.expired"
        case .tooManyDevices: "link.failed.tooManyDevices"
        case .helperUnreachable: "link.failed.helperUnreachable"
        case .unreachable: "link.failed.unreachable"
        case .declined: "link.failed.declined"
        case .wrongCode: "link.failed.wrongCode"
        case .other: "link.failed.other"
        }
    }

    var body: some View {
        LinkScaffold(heading: "link.failed.heading", message: message) {
            EmptyView()
        } action: {
            VStack(spacing: 10) {
                if failure != .tooManyDevices {
                    WideButton(title: failure == .expired ? "link.failed.again" : "common.retry", action: again)
                }
                if failure == .helperUnreachable {
                    WideButton(title: "link.failed.otherPath", primary: false, action: otherPath)
                }
            }
        }
    }
}

/// Asks before the chats of another account are erased (decision 009).
extension View {
    func replaceAccountAlert(_ model: LinkModel) -> some View {
        alert("link.replace.title", isPresented: .constant(model.askingToReplace)) {
            Button("link.replace.confirm", role: .destructive) { model.answerReplace(true) }
            Button("common.cancel", role: .cancel) { model.answerReplace(false) }
        } message: {
            Text("link.replace.message")
        }
    }
}
