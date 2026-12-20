// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// How Flim renews the code Signal scans (decision 008): a new one every 45
/// seconds, the previous one still working until its connection closes, and
/// after five codes the screen stops and offers "Show a new code".
public struct CodeRotation: Equatable, Sendable {
    public static let period = 45.0
    public static let limit = 5

    public let startedAt: Date

    public init(startedAt: Date) {
        self.startedAt = startedAt
    }

    /// How many codes should have been started by `now`, from 1 to `limit`.
    public func codesStarted(at now: Date) -> Int {
        let elapsed = max(now.timeIntervalSince(startedAt), 0)
        return min(Int(elapsed / Self.period) + 1, Self.limit)
    }

    /// The last code has run its time out.
    public func isExhausted(at now: Date) -> Bool {
        now.timeIntervalSince(startedAt) >= Self.period * Double(Self.limit)
    }

    /// Whole seconds left of the code that is shown, for the countdown.
    public func secondsLeft(at now: Date) -> Int {
        let elapsed = max(now.timeIntervalSince(startedAt), 0)
        let into = elapsed.truncatingRemainder(dividingBy: Self.period)
        return isExhausted(at: now) ? 0 : Int((Self.period - into).rounded(.up))
    }
}
