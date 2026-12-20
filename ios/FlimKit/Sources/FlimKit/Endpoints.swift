// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// The addresses of Flim's own services, named in decisions 007, 022 and 027.
/// Nothing else is contacted without a decision that says so.
public enum Endpoints {
    public static let linkHelper = "https://link.flim.me"
    public static let relay = "https://push.flim.me"
    public static let transcription = "https://summaries.flim.me"
    public static let linkPage = "flim.me/link"
    /// Pages of the website that the app opens in the browser, never in the app.
    public static let privacyPolicy = "https://flim.me/privacy"
    /// The small file with the newest and the oldest version that works, per platform (decision 003).
    public static let versionFile = "https://flim.me/versions.json"
    public static let sourceCode = "https://flim.me/source"
}
