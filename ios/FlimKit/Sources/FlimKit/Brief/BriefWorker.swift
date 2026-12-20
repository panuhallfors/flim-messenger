// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol BriefSource: Sendable {
    func briefView(messageId: Int64) throws -> BriefView
    func briefMethodInUse(inUse: Bool) throws
    func briefHeading(text: String) throws
    func briefCandidates() throws -> [Int64]
    func makeBrief(messageId: Int64, method: BriefMethod) throws -> BriefFailure?
    func briefStartOnDevice(messageId: Int64) throws -> OnDeviceJob
    func briefFinishOnDevice(messageId: Int64, result: BriefResult?, failure: BriefFailure?) throws
    func briefQuestion(messageId: Int64) throws -> Question?
    func briefAnswer(messageId: Int64, send: Bool) throws
    func briefShare(messageId: Int64) throws
    func briefCheckMethod(samplePath: String, contentType: String, method: BriefMethod) throws -> BriefFailure?
    func briefCheckCode(address: String, code: String) throws -> CodeStatus
    func attachmentClose(path: String) throws
}

extension Core: BriefSource {}

/// Makes the briefs that are missing, one at a time, newest first (decision 023).
/// Leaving the chat or the app does not cancel the work; it goes on as long as
/// the phone allows and is taken up again at the next opening.
@MainActor
public final class BriefWorker {
    private let source: any BriefSource
    private let store: any MethodStore
    private let device: any OnDeviceTranscriber
    private let changes: ChangeCenter
    private var running = false
    private var inProgress: Set<Int64> = []
    /// The service could not be reached or the allowance is used up: nothing more until Flim is opened again.
    private var stopped = false

    public init(source: any BriefSource, store: any MethodStore, device: any OnDeviceTranscriber, changes: ChangeCenter) {
        self.source = source
        self.store = store
        self.device = device
        self.changes = changes
    }

    /// At each start: whether a method is in use, and the first line of visible summaries in the app's language.
    public func configure(heading: String) async {
        let source = source
        let inUse = store.load().inUse != nil
        _ = try? await background {
            try source.briefMethodInUse(inUse: inUse)
            try source.briefHeading(text: heading)
        }
    }

    /// Flim was opened again: what stopped the run is tried once more.
    public func reopened() { stopped = false }

    /// Whether this message is being worked on now, for the "Making a summary…" line.
    public func isWorking(on id: Int64) -> Bool { inProgress.contains(id) }

    /// Does what is waiting. Call it when Flim opens and when a voice message arrives while it is open.
    public func runPending() async {
        guard !running, !stopped, store.load().inUse != nil else { return }
        running = true
        defer { running = false }
        let source = source
        let ids = (try? await background { try source.briefCandidates() }) ?? []
        for id in ids {
            if Task.isCancelled { return }
            let failure = await make(id)
            // The service cannot be reached or the allowance is used up: the same ones are listed at the next opening.
            if failure == .noAnswer || failure == .allowanceUsedUp {
                stopped = true
                return
            }
        }
    }

    /// Makes one brief, by the method in use. Returns why it failed, if it did.
    @discardableResult
    public func make(_ id: Int64) async -> BriefFailure? {
        let settings = store.load()
        guard settings.inUse != nil else { return .noMethod }
        inProgress.insert(id)
        changes.post()
        defer {
            inProgress.remove(id)
            changes.post()
        }
        let source = source
        if let method = settings.serverMethod {
            return (try? await background { try source.makeBrief(messageId: id, method: method) }) ?? .general
        }
        return await makeOnDevice(id)
    }

    private func makeOnDevice(_ id: Int64) async -> BriefFailure? {
        let source = source
        let device = device
        guard await device.readiness() == .ready else {
            try? await background { try source.briefFinishOnDevice(messageId: id, result: nil, failure: .general) }
            return .general
        }
        guard let job = try? await background({ try source.briefStartOnDevice(messageId: id) }) else { return .general }
        func finish(_ result: BriefResult?, _ failure: BriefFailure?) async {
            _ = try? await background {
                try source.briefFinishOnDevice(messageId: id, result: result, failure: failure)
                try? source.attachmentClose(path: job.audioPath)
            }
        }
        do {
            // Both steps, or no result.
            let transcript = try await device.transcribe(audioPath: job.audioPath).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !transcript.isEmpty else {
                await finish(nil, .unusableAnswer)
                return .unusableAnswer
            }
            let answer = try await device.complete(system: briefSystemMessage(), user: briefUserMessage(transcript: transcript, context: job.context))
            guard let texts = briefReadAnswer(content: answer) else {
                await finish(nil, .unusableAnswer)
                return .unusableAnswer
            }
            await finish(BriefResult(title: texts.title, summary: texts.summary, transcript: transcript), nil)
            return nil
        } catch OnDeviceError.empty {
            await finish(nil, .unusableAnswer)
            return .unusableAnswer
        } catch {
            await finish(nil, .general)
            return .general
        }
    }
}
