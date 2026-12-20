// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Settings › Transcription (decision 024, board S61): where voice messages become text.
struct TranscriptionScreen: View {
    let model: TranscriptionSetupModel
    let transcriber: AppleTranscriber
    @State private var showingCustom = false
    @State private var showingCode = false
    @State private var confirmingDevice = false
    @Environment(\.palette) private var palette

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("transcription.intro").foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                option(.device, "transcription.device", "transcription.device.note", recommended: true,
                    disabledReason: model.deviceAvailable ? nil : reason(model.readiness)) {
                    if model.settings.deviceConfirmed { Task { await model.switchTo(.device) } } else { confirmingDevice = true }
                }
                option(.custom, "transcription.custom", "transcription.custom.note", recommended: false, disabledReason: nil) { showingCustom = true }
                option(.flim, "transcription.flim", "transcription.flim.note", recommended: false, disabledReason: nil) { showingCode = true }
                Text("transcription.others").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
            }
            .padding(.vertical, 12)
        }
        .background(Canvas())
        .navigationTitle("settings.transcription")
        .task { await model.load(); await transcriber.prepare(); await model.load() }
        .navigationDestination(isPresented: $showingCustom) { CustomServerScreen(model: model) }
        .navigationDestination(isPresented: $showingCode) { FlimCodeScreen(model: model) }
        .alert("transcription.device.confirm.title", isPresented: $confirmingDevice) {
            Button("transcription.device.confirm.yes") { Task { await model.useDevice() } }
            Button("common.cancel", role: .cancel) {}
        } message: {
            Text("transcription.device.confirm.message")
        }
    }

    private func reason(_ readiness: DeviceReadiness) -> LocalizedStringKey {
        switch readiness {
        case .ready: ""
        case .preparing: "transcription.device.preparing"
        case .noSpeechRecognition: "transcription.device.noSpeech"
        case .noLanguageModel: "transcription.device.noModel"
        case .languageNotSupported: "transcription.device.language"
        }
    }

    private func option(_ kind: MethodKind, _ title: LocalizedStringKey, _ note: LocalizedStringKey, recommended: Bool, disabledReason: LocalizedStringKey?, open: @escaping () -> Void) -> some View {
        Card {
            Button(action: open) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack {
                        Text(title).font(.system(size: 17, weight: .semibold))
                        if recommended { Text("transcription.recommended").font(.system(size: 12, weight: .semibold)).foregroundStyle(Color(palette.accent)) }
                        Spacer()
                        if model.inUse == kind { Image(systemName: "checkmark.circle.fill").foregroundStyle(Color(palette.controlAccent)).accessibilityLabel("transcription.inUse") }
                    }
                    Text(note).font(.system(size: 14)).foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.leading)
                    if let disabledReason { Text(disabledReason).font(.system(size: 13, weight: .medium)).foregroundStyle(Color(palette.critical)) }
                }
                .foregroundStyle(Color(palette.textPrimary)).padding(16).frame(maxWidth: .infinity, alignment: .leading)
            }
            .buttonStyle(.plain).disabled(disabledReason != nil)
        }
    }
}

/// A server of the user's own (boards S66 and S67).
struct CustomServerScreen: View {
    @Bindable var model: TranscriptionSetupModel
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("custom.explain").foregroundStyle(Color(palette.textSecondary))
                step("custom.step1")
                SecureField("custom.key", text: $model.custom.transcriptionKey).textContentType(.password).field()
                step("custom.step2")
                TextField("custom.address", text: $model.custom.transcriptionAddress).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled().field()
                step("custom.step3")
                TextField("custom.transcriptionModel", text: $model.custom.transcriptionModel).textInputAutocapitalization(.never).autocorrectionDisabled().field()
                TextField("custom.summaryModel", text: $model.custom.summaryModel).textInputAutocapitalization(.never).autocorrectionDisabled().field()
                DisclosureGroup("custom.otherSummary") {
                    TextField("custom.summaryAddress", text: $model.custom.summaryAddress).keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled().field()
                    if model.custom.usesSeparateSummaryService { SecureField("custom.summaryKey", text: $model.custom.summaryKey).field() }
                }
                examples
                status
                PrimaryCapsuleButton(title: "custom.saveAndCheck") { model.saveCustom() }.disabled(!model.custom.complete || model.checking == .running)
            }
            .padding(Metrics.screenMargin)
        }
        .background(Canvas())
        .navigationTitle("transcription.custom")
        .onDisappear { model.cancel() }
    }

    private var examples: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("custom.examples").font(.system(size: 14, weight: .semibold))
            Text("custom.example.berget").font(.system(size: 13))
            Text("custom.example.cortecs").font(.system(size: 13))
        }.foregroundStyle(Color(palette.textSecondary))
    }

    @ViewBuilder private var status: some View {
        switch model.checking {
        case .running: HStack { ProgressView(); Text("custom.checking") }
        case .worked(let title, let summary):
            VStack(alignment: .leading, spacing: 4) {
                Label("custom.worked", systemImage: "checkmark.circle").foregroundStyle(Color(palette.controlAccent))
                Text(title).font(.system(size: 15, weight: .semibold))
                Text(summary).font(.system(size: 14)).foregroundStyle(Color(palette.textSecondary))
            }
        case .failed(let problem): Text(LocalizedStringKey(problem.key)).foregroundStyle(Color(palette.critical))
        default: EmptyView()
        }
    }

    private func step(_ key: LocalizedStringKey) -> some View { Text(key).font(.system(size: 15, weight: .semibold)) }
}

/// The invitation code for Flim's own service (boards S62 to S65).
struct FlimCodeScreen: View {
    let model: TranscriptionSetupModel
    @State private var code = ""
    @Environment(\.palette) private var palette

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("flimcode.explain").foregroundStyle(Color(palette.textSecondary))
                if model.settings.flimCode != nil {
                    Label("flimcode.inUse", systemImage: "checkmark.circle.fill").foregroundStyle(Color(palette.controlAccent))
                    Button("flimcode.remove", role: .destructive) { Task { await model.removeCode() } }
                } else {
                    SecureField("flimcode.field", text: $code).textInputAutocapitalization(.never).autocorrectionDisabled().field()
                    switch model.checking {
                    case .running: HStack { ProgressView(); Text("custom.checking") }
                    case .codeUnknown: Text("flimcode.unknown").foregroundStyle(Color(palette.critical))
                    case .codeRevoked: Text("flimcode.revoked").foregroundStyle(Color(palette.critical))
                    case .failed(let problem): Text(LocalizedStringKey(problem.key)).foregroundStyle(Color(palette.critical))
                    default: EmptyView()
                    }
                    PrimaryCapsuleButton(title: "flimcode.use") { model.saveCode(code) }.disabled(code.isEmpty || model.checking == .running)
                }
            }
            .padding(Metrics.screenMargin)
        }
        .background(Canvas())
        .navigationTitle("transcription.flim")
        .onDisappear { model.cancel() }
    }
}

/// Asked once after linking, the last step (decision 024, board S05).
struct TranscriptionAsk: View {
    let choose: () -> Void
    let notNow: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 20) {
            Spacer()
            Text("ask.title").font(.flim(Typography.largeTitle)).foregroundStyle(Color(palette.textPrimary))
            Text("ask.body").foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center)
            Spacer()
            PrimaryCapsuleButton(title: "ask.choose", action: choose)
            Button("doorbell.notNow", action: notNow).foregroundStyle(Color(palette.textSecondary)).frame(minHeight: Metrics.minimumTouchTarget)
        }
        .padding(Metrics.screenMargin).background(Canvas())
    }
}

private extension View {
    func field() -> some View {
        padding(.horizontal, 14).frame(minHeight: 46)
            .background(.quaternary, in: RoundedRectangle(cornerRadius: 12))
    }
}
