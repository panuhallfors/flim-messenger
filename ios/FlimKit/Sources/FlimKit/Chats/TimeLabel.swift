// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// The time a chat row or message shows (decision 010): the clock time today,
/// "Yesterday", the weekday within the week, and the date after that.
public struct TimeLabeler: Sendable {
    public var calendar: Calendar
    public var locale: Locale
    public var now: @Sendable () -> Date

    public init(calendar: Calendar = .current, locale: Locale = .current, now: @escaping @Sendable () -> Date = { Date() }) {
        self.calendar = calendar
        self.locale = locale
        self.now = now
    }

    public enum Label: Equatable, Sendable {
        case time(String)
        case yesterday
        case weekday(String)
        case date(String)
    }

    public func label(forMilliseconds milliseconds: UInt64) -> Label {
        label(for: Date(timeIntervalSince1970: Double(milliseconds) / 1000))
    }

    public func label(for date: Date) -> Label {
        let today = calendar.startOfDay(for: now())
        let day = calendar.startOfDay(for: date)
        let days = calendar.dateComponents([.day], from: day, to: today).day ?? 0
        switch days {
        case ..<1: return .time(clock(date))
        case 1: return .yesterday
        case 2..<7: return .weekday(format(date, "EEE"))
        default: return .date(format(date, calendar.component(.year, from: date) == calendar.component(.year, from: now()) ? "d MMM" : "d MMM yyyy"))
        }
    }

    /// The clock time, in the phone's 12 or 24 hour habit.
    public func clock(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        formatter.timeStyle = .short
        formatter.dateStyle = .none
        return formatter.string(from: date)
    }

    private func format(_ date: Date, _ pattern: String) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.calendar = calendar
        formatter.timeZone = calendar.timeZone
        formatter.setLocalizedDateFormatFromTemplate(pattern)
        return formatter.string(from: date)
    }
}
