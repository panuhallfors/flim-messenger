// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol DoorbellSource: Sendable {
    func doorbellConfigure(relayUrl: String) throws
    func doorbellRegister(pushAddress: String, service: PushService) throws
    func doorbellSync() throws
}

extension Core: DoorbellSource {}

/// Which of Apple's two push services this build belongs to, read from its own
/// signing: builds run from Xcode use the test one, all others the real one (decision 022).
public enum PushEnvironment {
    public static func service(provisioningProfile: Data?) -> PushService {
        guard let profile = provisioningProfile else { return .apns }
        // The profile is signed, with the plist in plain text inside it.
        let text = String(decoding: profile, as: UTF8.self)
        guard let key = text.range(of: "<key>aps-environment</key>") else { return .apns }
        let after = text[key.upperBound...].prefix(80)
        return after.contains("<string>development</string>") ? .apnsSandbox : .apns
    }

    /// The push address of a phone as the relay wants it: the token in hex.
    public static func address(token: Data) -> String { token.map { String(format: "%02x", $0) }.joined() }
}

/// Turning on the doorbell (decision 022, board S04b): the user is told how it
/// works, once, before the phone asks for permission. If permission is refused
/// everything else still works.
@MainActor
@Observable
public final class DoorbellModel {
    public enum Step: Equatable, Sendable {
        case unknown
        /// Show S04b.
        case explaining
        case done
    }

    public private(set) var step = Step.unknown
    private let source: any DoorbellSource
    private let service: PushService
    private let defaults: UserDefaults
    private static let key = "doorbell.explained"

    public init(source: any DoorbellSource, service: PushService, defaults: UserDefaults = .standard) {
        self.source = source
        self.service = service
        self.defaults = defaults
    }

    /// At each start, with a connection: says where the relay is and brings it in line.
    public func start() async {
        let source = source
        _ = try? await background {
            try source.doorbellConfigure(relayUrl: Endpoints.relay)
            try source.doorbellSync()
        }
        step = defaults.bool(forKey: Self.key) ? .done : .explaining
    }

    /// "Turn on notifications" was chosen.
    public func turnOn() { defaults.set(true, forKey: Self.key); step = .done }

    /// Left without turning on: the explanation is not shown again, notifications can be turned on in the phone's settings.
    public func skip() { defaults.set(true, forKey: Self.key); step = .done }

    /// The phone gave a push address, now or because it changed.
    public func received(token: Data) async {
        let source = source
        let service = service
        let address = PushEnvironment.address(token: token)
        _ = try? await background {
            try source.doorbellRegister(pushAddress: address, service: service)
            try source.doorbellSync()
        }
    }
}
