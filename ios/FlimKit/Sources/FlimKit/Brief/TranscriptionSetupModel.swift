// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// Choosing and setting up a transcription method (decision 024). The method in
/// use changes only when its setup is finished; going back to an earlier one
/// needs no new setup.
@MainActor
@Observable
public final class TranscriptionSetupModel {
    public enum Checking: Equatable, Sendable {
        case idle
        case running
        /// It works, and the method is in use. The title and summary are what it made of the sample.
        case worked(title: String, summary: String)
        case failed(BriefProblem)
        case codeUnknown
        case codeRevoked
    }

    public private(set) var settings: MethodSettings
    public private(set) var readiness = DeviceReadiness.preparing
    public private(set) var checking = Checking.idle
    public var custom: CustomServer

    private let source: any BriefSource
    private let store: any MethodStore
    private let device: any OnDeviceTranscriber
    private let samplePath: String
    private var task: Task<Void, Never>?

    public init(source: any BriefSource, store: any MethodStore, device: any OnDeviceTranscriber, samplePath: String) {
        self.source = source
        self.store = store
        self.device = device
        self.samplePath = samplePath
        let loaded = store.load()
        settings = loaded
        custom = loaded.custom ?? CustomServer()
    }

    public func load() async { readiness = await device.readiness() }

    public var inUse: MethodKind? { settings.inUse }

    /// "On this device" can be turned on with one confirmation, if the phone can.
    public var deviceAvailable: Bool { readiness == .ready }

    public func useDevice() async {
        guard deviceAvailable else { return }
        settings.deviceConfirmed = true
        await use(.device)
    }

    /// Switches to a method whose setup is finished.
    public func switchTo(_ kind: MethodKind) async {
        guard settings.isSetUp(kind) else { return }
        await use(kind)
    }

    /// Saving a server runs a check with the sample clip and no chat. A working setup
    /// is saved and turned on; a failing one leaves an earlier working setup in use.
    public func saveCustom() {
        guard custom.complete else { return }
        let method = custom.method
        let server = custom
        run { [source, samplePath] model in
            model.checking = .running
            let result = await Self.check(source: source, samplePath: samplePath, method: method)
            guard !Task.isCancelled else { return }
            switch result {
            case .worked(let title, let summary):
                model.settings.custom = server
                await model.use(.custom)
                model.checking = .worked(title: title, summary: summary)
            case .failed(let failure):
                model.checking = .failed(BriefProblem(failure, ownServer: true))
            }
        }
    }

    /// An invitation code is checked with Flim's service, without sending a voice message.
    public func saveCode(_ code: String) {
        let trimmed = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        run { [source] model in
            model.checking = .running
            let status = try? await background { try source.briefCheckCode(address: Endpoints.transcription, code: trimmed) }
            guard !Task.isCancelled else { return }
            switch status {
            case .valid?:
                model.settings.flimCode = trimmed
                await model.use(.flim)
                model.checking = .idle
            case .unknown?: model.checking = .codeUnknown
            case .revoked?: model.checking = .codeRevoked
            case .failed(let failure)?: model.checking = .failed(BriefProblem(failure, ownServer: false))
            case nil: model.checking = .failed(BriefProblem(.noAnswer, ownServer: false))
            }
        }
    }

    /// Removing the code turns the method off if it was in use.
    public func removeCode() async {
        settings.flimCode = nil
        if settings.inUse == .flim { settings.inUse = nil }
        await persist()
    }

    /// Leaving the screen cancels the check; a method is not turned on before it succeeds.
    public func cancel() {
        task?.cancel()
        task = nil
        checking = .idle
    }

    private func run(_ work: @escaping @MainActor (TranscriptionSetupModel) async -> Void) {
        task?.cancel()
        task = Task { await work(self) }
    }

    private enum CheckResult {
        case worked(title: String, summary: String)
        case failed(BriefFailure)
    }

    private static func check(source: any BriefSource, samplePath: String, method: BriefMethod) async -> CheckResult {
        // The check makes a brief of the sample: it returns why it failed, if it did.
        do {
            let check = try await background { try source.briefCheckMethod(samplePath: samplePath, contentType: "audio/mp4", method: method) }
            switch check {
            case .worked(let title, let summary): return .worked(title: title, summary: summary)
            case .failed(let failure): return .failed(failure)
            }
        } catch {
            return .failed(.noAnswer)
        }
    }

    private func use(_ kind: MethodKind) async {
        settings.inUse = kind
        await persist()
    }

    private func persist() async {
        store.save(settings)
        let source = source
        let inUse = settings.inUse != nil
        _ = try? await background { try source.briefMethodInUse(inUse: inUse) }
    }
}
