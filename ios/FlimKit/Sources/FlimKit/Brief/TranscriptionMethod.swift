// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// The three places a voice message can become text (decisions 024 to 027).
public enum MethodKind: String, Sendable, CaseIterable {
    case device, custom, flim
}

/// A server the user names, with any OpenAI-compatible API (decision 024).
public struct CustomServer: Equatable, Sendable {
    public var transcriptionAddress = ""
    public var transcriptionKey = ""
    public var transcriptionModel = ""
    /// Empty: the same as for transcription.
    public var summaryAddress = ""
    public var summaryKey = ""
    public var summaryModel = ""

    public init() {}

    /// A second address means a second key; until then one key covers both jobs.
    public var usesSeparateSummaryService: Bool { !summaryAddress.isEmpty && summaryAddress != transcriptionAddress }

    public var complete: Bool {
        Self.isAddress(transcriptionAddress) && !transcriptionKey.isEmpty && !transcriptionModel.isEmpty && !summaryModel.isEmpty
            && (summaryAddress.isEmpty || Self.isAddress(summaryAddress)) && (!usesSeparateSummaryService || !summaryKey.isEmpty)
    }

    static func isAddress(_ text: String) -> Bool {
        guard let url = URL(string: text.trimmingCharacters(in: .whitespaces)), url.scheme == "https", url.host() != nil else { return false }
        return true
    }

    /// What the core is given. Nothing is kept by the core: the key comes with each call.
    public var method: BriefMethod {
        let address = summaryAddress.isEmpty ? transcriptionAddress : summaryAddress
        let key = usesSeparateSummaryService ? summaryKey : transcriptionKey
        return .custom(
            transcriptionAddress: transcriptionAddress.trimmingCharacters(in: .whitespaces), transcriptionKey: transcriptionKey,
            transcriptionModel: transcriptionModel.trimmingCharacters(in: .whitespaces),
            summaryAddress: address.trimmingCharacters(in: .whitespaces), summaryKey: key,
            summaryModel: summaryModel.trimmingCharacters(in: .whitespaces))
    }
}

/// Everything saved about the methods. The keys and the code live in the
/// Keychain, never in ordinary settings, and are never synced (decision 024).
public struct MethodSettings: Equatable, Sendable {
    public var inUse: MethodKind?
    public var custom: CustomServer?
    public var flimCode: String?
    /// The user confirmed turning on the phone's own method.
    public var deviceConfirmed = false

    public init(inUse: MethodKind? = nil, custom: CustomServer? = nil, flimCode: String? = nil, deviceConfirmed: Bool = false) {
        self.inUse = inUse
        self.custom = custom
        self.flimCode = flimCode
        self.deviceConfirmed = deviceConfirmed
    }

    /// The method for a server, or `nil` if it is the phone's own, or none is in use.
    public var serverMethod: BriefMethod? {
        switch inUse {
        case .custom: custom?.method
        case .flim: flimCode.map { .flim(code: $0, address: Endpoints.transcription) }
        case .device, nil: nil
        }
    }

    /// Whether each method has its setup finished, so that switching needs none again.
    public func isSetUp(_ kind: MethodKind) -> Bool {
        switch kind {
        case .device: deviceConfirmed
        case .custom: custom?.complete ?? false
        case .flim: flimCode != nil
        }
    }
}

public protocol MethodStore: Sendable {
    func load() -> MethodSettings
    func save(_ settings: MethodSettings)
}

/// Whether the phone can do it itself, and if not why (decision 026).
public enum DeviceReadiness: Equatable, Sendable {
    case ready
    case preparing
    case noSpeechRecognition
    case noLanguageModel
    case languageNotSupported
}

/// The phone's own speech recognition and language model: the system's, so the app gives them.
public protocol OnDeviceTranscriber: Sendable {
    func readiness() async -> DeviceReadiness
    /// The words said, or a failure.
    func transcribe(audioPath: String) async throws -> String
    /// The language model's answer to the two messages of decision 025.
    func complete(system: String, user: String) async throws -> String
}

public enum OnDeviceError: Swift.Error, Sendable {
    case notReady
    case empty
    case failed
}
