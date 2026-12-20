// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// What the voice brief needs everywhere: one worker, the saved setup, and a model for each message.
@MainActor
final class BriefEnvironment {
    let worker: BriefWorker
    let store = KeychainMethodStore()
    let transcriber = AppleTranscriber()
    let prompt = FirstVoicePrompt()
    private let core: Core
    let changes: ChangeCenter

    init(core: Core, changes: ChangeCenter) {
        self.core = core
        self.changes = changes
        worker = BriefWorker(source: core, store: store, device: transcriber, changes: changes)
    }

    func model(for messageID: Int64) -> BriefModel {
        BriefModel(messageID: messageID, source: core, worker: worker, store: store, prompt: prompt)
    }

    func question() -> BriefQuestionModel { BriefQuestionModel(source: core) }

    func setup() -> TranscriptionSetupModel {
        let sample = Bundle.main.path(forResource: "sample", ofType: "m4a") ?? ""
        return TranscriptionSetupModel(source: core, store: store, device: transcriber, samplePath: sample)
    }

    /// The first line of the visible summaries, in the app's language. Call it at each start.
    func configure() async {
        await worker.configure(heading: String(localized: "brief.heading"))
    }
}

private struct BriefKey: EnvironmentKey {
    static let defaultValue: BriefEnvironment? = nil
}

extension EnvironmentValues {
    var briefs: BriefEnvironment? {
        get { self[BriefKey.self] }
        set { self[BriefKey.self] = newValue }
    }
}

/// Under a voice message: the title and summary, the transcript on a tap, "Making a summary…",
/// the reason it failed, or a way to set transcription up (decision 023, board S34).
struct BriefLine: View {
    let messageID: Int64
    let openSetup: () -> Void
    @Environment(\.briefs) private var briefs
    @Environment(\.palette) private var palette
    @State private var model: BriefModel?
    @State private var question: BriefQuestionModel?

    var body: some View {
        Group {
            if let model { content(model) }
        }
        .task {
            guard let briefs else { return }
            let made = briefs.model(for: messageID)
            model = made
            question = briefs.question()
            await made.load()
            // Look again when the worker has finished something.
            Task { for await _ in briefs.changes.changes() { await made.load() } }
            // The summary of the user's own voice message may bring the question about visible summaries.
            if case .ready = made.content { await question?.check(messageID: messageID) }
        }
        .sheet(isPresented: Binding(get: { question?.question != nil }, set: { if !$0 { question?.dismiss() } })) {
            if let question { SummaryQuestion(model: question) }
        }
    }

    @ViewBuilder
    private func content(_ model: BriefModel) -> some View {
        switch model.content {
        case .nothing:
            EmptyView()
        case .working:
            HStack(spacing: 6) { ProgressView().controlSize(.mini); Text("brief.working") }
                .font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary))
        case .ready(let title, let text, let showingTranscript, _):
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline) {
                    if !title.isEmpty { Text(title).font(.flim(Typography.briefTitle)).foregroundStyle(Color(palette.textBrief)) }
                    Spacer(minLength: 4)
                    Image(systemName: showingTranscript ? "chevron.up" : "chevron.down").font(.system(size: 11, weight: .semibold)).foregroundStyle(Color(palette.textSecondary))
                }
                // A long press selects text without switching; a tap switches.
                Text(text).font(.flim(Typography.briefBody)).foregroundStyle(Color(palette.textBrief)).textSelection(.enabled)
            }
            .contentShape(Rectangle())
            .onTapGesture { model.toggle() }
            .accessibilityElement(children: .combine)
            .accessibilityAction(named: Text(showingTranscript ? "brief.showSummary" : "brief.showTranscript")) { model.toggle() }
        case .failed(let problem):
            VStack(alignment: .leading, spacing: 4) {
                Text(LocalizedStringKey(problem.key)).font(.system(size: 13)).foregroundStyle(Color(palette.critical))
                Button(problem.action == .setUp ? "brief.setUp" : "brief.tryAgain") {
                    if problem.action == .setUp { openSetup() } else { Task { await model.make() } }
                }.font(.system(size: 13, weight: .semibold))
            }
        case .needsSetup(let prominent):
            if prominent {
                VStack(alignment: .leading, spacing: 6) {
                    Text("brief.setupBlock").font(.system(size: 13)).foregroundStyle(Color(palette.textBrief))
                    PrimaryCapsuleButton(title: "brief.setUpTranscription") { model.promptSeen(); openSetup() }
                }
                .onAppear { model.promptSeen() }
            } else {
                Button("brief.setUp", action: openSetup).font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary))
            }
        }
    }
}

/// "Send this summary too?" (decision 023). Closing it without answering keeps the setting at Ask.
struct SummaryQuestion: View {
    let model: BriefQuestionModel
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("brief.question.title").font(.flim(Typography.largeTitle))
            if let question = model.question {
                VStack(alignment: .leading, spacing: 4) {
                    Text(question.title).font(.flim(Typography.briefTitle))
                    Text(question.summary).font(.flim(Typography.briefBody))
                }
                .padding(14).background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: 14))
            }
            Text("brief.question.body").foregroundStyle(Color(palette.textSecondary))
            PrimaryCapsuleButton(title: "brief.question.send") { Task { await model.answer(send: true) } }
            Button("brief.question.dontSend") { Task { await model.answer(send: false) } }.frame(maxWidth: .infinity, minHeight: Metrics.minimumTouchTarget)
        }
        .padding(Metrics.screenMargin)
        .presentationDetents([.medium])
    }
}

/// "Make a summary" and "Share summary" in the message menu.
struct BriefMenuRows: View {
    let messageID: Int64
    let close: () -> Void
    @Environment(\.briefs) private var briefs
    @State private var model: BriefModel?

    var body: some View {
        Group {
            if let model {
                if model.canMake { row("brief.make", "text.quote") { Task { await model.make() }; close() } }
                if model.canShare { row("brief.share", "arrowshape.turn.up.right") { Task { await model.share() }; close() } }
            }
        }
        .task {
            guard let briefs else { return }
            let made = briefs.model(for: messageID)
            await made.load()
            model = made
        }
    }

    private func row(_ title: LocalizedStringKey, _ image: String, _ run: @escaping () -> Void) -> some View {
        Button(action: run) { HStack { Text(title); Spacer(); Image(systemName: image) }.padding(.horizontal, 16).frame(minHeight: 46) }.buttonStyle(.plain)
    }
}
