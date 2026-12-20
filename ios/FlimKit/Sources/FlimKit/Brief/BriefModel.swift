// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// What the place under a voice message says when it failed: one line and one
/// action, no codes (decision 023). The words are the app's.
public struct BriefProblem: Equatable, Sendable {
    public enum Action: Equatable, Sendable { case tryAgain, setUp }

    public var key: String
    public var action: Action

    public init(_ failure: BriefFailure, ownServer: Bool) {
        switch failure {
        case .general, .tooLong: (key, action) = ("brief.failure.general", .tryAgain)
        case .noMethod: (key, action) = ("brief.failure.noMethod", .setUp)
        case .noAnswer: (key, action) = ("brief.failure.noAnswer", .tryAgain)
        case .serviceFault: (key, action) = ("brief.failure.serviceFault", .tryAgain)
        case .allowanceUsedUp: (key, action) = ("brief.failure.allowance", .tryAgain)
        case .tooManyRequests: (key, action) = ("brief.failure.tooMany", .tryAgain)
        case .signInRefused: (key, action) = (ownServer ? "brief.failure.signIn" : "brief.failure.codeRefused", .tryAgain)
        case .wrongSettings: (key, action) = ("brief.failure.settings", .tryAgain)
        case .unusableAnswer: (key, action) = ("brief.failure.unusable", .tryAgain)
        }
    }
}

/// The title, summary and transcript under one voice message (decision 023, board S34).
@MainActor
@Observable
public final class BriefModel {
    public enum Content: Equatable, Sendable {
        /// Nothing is on its way, and no method is in use.
        case nothing
        /// "Making a summary…", whether the sender's or this phone's.
        case working
        case ready(title: String, text: String, showingTranscript: Bool, selectable: Bool)
        case failed(BriefProblem)
        /// No method is in use: the first voice message gets the set-up block, later ones a quiet line.
        case needsSetup(prominent: Bool)
    }

    public private(set) var view: BriefView?
    public private(set) var showingTranscript = false
    public let messageID: Int64

    private let source: any BriefSource
    private let worker: BriefWorker
    private let store: any MethodStore
    private let prompt: FirstVoicePrompt

    public init(messageID: Int64, source: any BriefSource, worker: BriefWorker, store: any MethodStore, prompt: FirstVoicePrompt) {
        self.messageID = messageID
        self.source = source
        self.worker = worker
        self.store = store
        self.prompt = prompt
    }

    public func load() async {
        let source = source
        let id = messageID
        view = try? await background { try source.briefView(messageId: id) }
    }

    public var content: Content {
        guard let view else { return .nothing }
        if worker.isWorking(on: messageID) { return .working }
        switch view.state {
        case .working, .expected: return .working
        case .ready:
            let text = showingTranscript ? view.transcript : view.summary
            return .ready(title: view.title, text: text, showingTranscript: showingTranscript, selectable: true)
        case .failed:
            let ownServer = store.load().inUse == .custom
            return .failed(BriefProblem(view.failure ?? .general, ownServer: ownServer))
        case .none:
            return store.load().inUse == nil ? .needsSetup(prominent: prompt.isFirst) : .nothing
        }
    }

    /// Tapping the text or the chevron switches between the summary and the transcript.
    public func toggle() {
        guard case .ready = content else { return }
        showingTranscript.toggle()
    }

    /// "Try again" and "Make a summary".
    public func make() async {
        await worker.make(messageID)
        await load()
    }

    /// "Share summary": the visible reply for one of the user's own voice messages.
    public func share() async {
        let source = source
        let id = messageID
        _ = try? await background { try source.briefShare(messageId: id) }
        await load()
    }

    public var canShare: Bool { view?.canShareVisible ?? false }

    /// "Make a summary" is offered for any voice message that has none, when a method is in use.
    public var canMake: Bool {
        guard let view else { return false }
        return store.load().inUse != nil && (view.state == .none || view.state == .failed)
    }

    /// The set-up block was seen: later voice messages get the quiet line.
    public func promptSeen() { prompt.markSeen() }
}

/// The first voice message on screen while no method is in use has a clear block
/// with "Set up transcription"; it is shown once per phone (decision 024).
@MainActor
public final class FirstVoicePrompt {
    private let defaults: UserDefaults
    private static let key = "brief.setupBlockSeen"

    public init(defaults: UserDefaults = .standard) { self.defaults = defaults }

    public var isFirst: Bool { !defaults.bool(forKey: Self.key) }
    public func markSeen() { defaults.set(true, forKey: Self.key) }
}

/// The question about visible summaries, shown with the ready summary (decision 023).
@MainActor
@Observable
public final class BriefQuestionModel {
    public private(set) var question: Question?
    private let source: any BriefSource

    public init(source: any BriefSource) { self.source = source }

    /// Looks whether to ask for this voice message; call it when its summary is ready.
    public func check(messageID: Int64) async {
        let source = source
        question = try? await background { try source.briefQuestion(messageId: messageID) }
    }

    /// "Send summaries" or "Don't send". Closing the question without answering keeps it asking.
    public func answer(send: Bool) async {
        guard let question else { return }
        let source = source
        self.question = nil
        _ = try? await background { try source.briefAnswer(messageId: question.messageId, send: send) }
    }

    public func dismiss() { question = nil }
}
