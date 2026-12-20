// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol SettingsSource: Sendable {
    func settings() throws -> Settings
    func setSettings(settings: Settings) throws
    func settingsInForce() throws -> InForce
    func blocked() throws -> [Blocked]
    func logText() throws -> String
    func ownProfile() throws -> OwnProfile
    func refreshOwnProfile() throws -> OwnProfile
}

extension Core: SettingsSource {}

/// How the app looks: light, dark, or the phone's own (decision 019). Kept in
/// the app's own storage, because the app needs it before the core is open.
public enum Appearance: String, Sendable, CaseIterable {
    case system, light, dark

    private static let key = "appearance"

    public static func stored(_ defaults: UserDefaults = .standard) -> Appearance {
        defaults.string(forKey: key).flatMap(Appearance.init(rawValue:)) ?? .system
    }

    public func store(_ defaults: UserDefaults = .standard) { defaults.set(rawValue, forKey: Self.key) }
}

/// The settings page (decision 019, board S60).
@MainActor
@Observable
public final class SettingsModel {
    public private(set) var settings: Settings?
    public private(set) var inForce: InForce?
    public private(set) var blockedCount = 0
    public private(set) var failure: String?
    /// The user's name and picture from Signal. They are changed in Signal, not here (decision 019).
    public private(set) var profile: OwnProfile?
    public var appearance: Appearance { didSet { appearance.store(defaults) } }

    private let source: any SettingsSource
    private let defaults: UserDefaults

    /// What is kept, then what Signal has now.
    public func loadProfile() async {
        let source = source
        profile = try? await background { try source.ownProfile() }
        if let fresh = try? await background({ try source.refreshOwnProfile() }) { profile = fresh }
    }

    public init(source: any SettingsSource, defaults: UserDefaults = .standard) {
        self.source = source
        self.defaults = defaults
        appearance = Appearance.stored(defaults)
    }

    public func load() async {
        let source = source
        if let loaded = try? await background({ try (source.settings(), source.settingsInForce(), source.blocked().count) }) {
            settings = loaded.0
            inForce = loaded.1
            blockedCount = loaded.2
        }
    }

    /// What a switch shows: the choice here, or else what the account says.
    public var readReceipts: Bool { settings?.readReceipts ?? inForce?.readReceipts ?? false }
    public var typingIndicators: Bool { settings?.typingIndicators ?? inForce?.typingIndicators ?? false }
    public var linkPreviews: Bool { settings?.linkPreviews ?? inForce?.linkPreviews ?? false }
    public var reactionNotifications: Bool { settings?.reactionNotifications ?? true }
    public var summaries: SummaryChoice { settings?.sendSummaries ?? .ask }

    public func setReadReceipts(_ on: Bool) async { await change { $0.readReceipts = on } }
    public func setTypingIndicators(_ on: Bool) async { await change { $0.typingIndicators = on } }
    public func setLinkPreviews(_ on: Bool) async { await change { $0.linkPreviews = on } }
    public func setReactionNotifications(_ on: Bool) async { await change { $0.reactionNotifications = on } }
    public func setSummaries(_ choice: SummaryChoice) async { await change { $0.sendSummaries = choice } }

    private func change(_ edit: (inout Settings) -> Void) async {
        guard var next = settings else { return }
        edit(&next)
        let source = source
        let saved = next
        do {
            try await background { try source.setSettings(settings: saved) }
            settings = saved
            inForce = try? await background { try source.settingsInForce() }
        } catch {
            failure = String(describing: error)
        }
    }

    /// The log to save and share, as a file in a folder the app owns.
    public func logFile(in directory: URL) async -> URL? {
        let source = source
        guard let text = try? await background({ try source.logText() }) else { return nil }
        let url = directory.appending(path: "flim-log.txt")
        do {
            try text.write(to: url, atomically: true, encoding: .utf8)
            return url
        } catch {
            return nil
        }
    }
}
