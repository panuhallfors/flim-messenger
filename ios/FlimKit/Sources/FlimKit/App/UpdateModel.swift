// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol UpdateSource: Sendable {
    func checkForUpdate(url: String, platform: String, installed: String, now: Int64) throws -> UpdateStatus
    func updateStatus() throws -> UpdateStatus
}

extension Core: UpdateSource {}

/// When an ad hoc build stops working: the profile's end date, from the build's own signing (decision 004).
public enum ProfileExpiry {
    /// From 30 days before, the same note as for a newer version says the date.
    public static let noteDays = 30

    public static func date(provisioningProfile: Data?) -> Date? {
        guard let profile = provisioningProfile else { return nil }
        let text = String(decoding: profile, as: UTF8.self)
        guard let key = text.range(of: "<key>ExpirationDate</key>"),
            let open = text.range(of: "<date>", range: key.upperBound..<text.endIndex),
            let close = text.range(of: "</date>", range: open.upperBound..<text.endIndex)
        else { return nil }
        return try? Date(String(text[open.upperBound..<close.lowerBound]), strategy: .iso8601)
    }

    public static func isNear(_ expiry: Date, now: Date) -> Bool {
        expiry.timeIntervalSince(now) <= Double(noteDays) * 86_400
    }
}

/// Knowing about updates (decision 003): a quiet note for a newer version or a nearing
/// expiry, and a banner that cannot be dismissed when this version is too old.
@MainActor
@Observable
public final class UpdateModel {
    public enum Note: Equatable, Sendable {
        case newVersion
        case expires(Date)
    }

    public private(set) var status = UpdateStatus.current
    /// Sending is off and saved messages stay readable.
    public var requiresUpdate: Bool { status == .required }
    public private(set) var noteDismissed: Bool

    private let source: any UpdateSource
    private let installed: String
    private let expiry: Date?
    private let defaults: UserDefaults
    private let now: @Sendable () -> Date
    private static let dismissedKey = "update.noteDismissedFor"

    public init(
        source: any UpdateSource, installed: String, expiry: Date?, defaults: UserDefaults = .standard,
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.source = source
        self.installed = installed
        self.expiry = expiry
        self.defaults = defaults
        self.now = now
        noteDismissed = defaults.string(forKey: Self.dismissedKey) == installed
    }

    /// Reads the stored status at once, then asks the site, which the core does at most once a day.
    public func check() async {
        let source = source
        let installed = installed
        let now = Int64(now().timeIntervalSince1970)
        if let stored = try? await background({ try source.updateStatus() }) { status = stored }
        if let fresh = try? await background({ try source.checkForUpdate(url: Endpoints.versionFile, platform: "ios", installed: installed, now: now) }) {
            status = fresh
        }
    }

    /// The note on the chat list: a newer version, or the date the build stops working. Never both at once.
    public var note: Note? {
        if let expiry, ProfileExpiry.isNear(expiry, now: now()) { return .expires(expiry) }
        return status == .available && !noteDismissed ? .newVersion : nil
    }

    /// The quiet row in Settings.
    public var hasQuietRow: Bool { status == .available || status == .required }

    public func dismissNote() {
        noteDismissed = true
        defaults.set(installed, forKey: Self.dismissedKey)
    }
}
