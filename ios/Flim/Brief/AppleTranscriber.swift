// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import FlimKit
import FoundationModels
import Speech

/// The phone's own speech recognition and language model (decision 026). Only
/// the on-device mode is used: nothing here reaches a cloud model.
struct AppleTranscriber: OnDeviceTranscriber {
    func readiness() async -> DeviceReadiness {
        guard SpeechTranscriber.isAvailable else { return .noSpeechRecognition }
        let locale = Locale.current
        guard let supported = await SpeechTranscriber.supportedLocale(equivalentTo: locale) else { return .languageNotSupported }
        switch SystemLanguageModel.default.availability {
        case .available: break
        case .unavailable(.modelNotReady): return .preparing
        case .unavailable: return .noLanguageModel
        }
        let installed = await SpeechTranscriber.installedLocales
        return installed.contains { $0.identifier(.bcp47) == supported.identifier(.bcp47) } ? .ready : .preparing
    }

    func transcribe(audioPath: String) async throws -> String {
        guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale.current) else { throw OnDeviceError.notReady }
        let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [])
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        let file = try AVAudioFile(forReading: URL(fileURLWithPath: audioPath))
        async let collected: String = {
            var text = ""
            for try await result in transcriber.results { text += String(result.text.characters) }
            return text
        }()
        if let last = try await analyzer.analyzeSequence(from: file) {
            try await analyzer.finalizeAndFinish(through: last)
        } else {
            await analyzer.cancelAndFinishNow()
        }
        let text = try await collected.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { throw OnDeviceError.empty }
        return text
    }

    func complete(system: String, user: String) async throws -> String {
        let session = LanguageModelSession(instructions: system)
        return try await session.respond(to: user).content
    }

    /// Starts the system's own download of the speech model for the phone's language, if it is missing.
    func prepare() async {
        guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale.current) else { return }
        let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [])
        if let request = try? await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
            try? await request.downloadAndInstall()
        }
    }
}
