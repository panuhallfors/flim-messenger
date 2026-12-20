// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// A text of the app's catalog and what goes into it. The core says what
/// happened; the app words it in the phone's language (decision 005).
public struct EventDescription: Equatable, Sendable {
    public var key: String
    public var arguments: [String]

    public init(_ key: String, _ arguments: [String] = []) {
        self.key = key
        self.arguments = arguments
    }

    /// The line a quiet event in a chat shows. `name` gives the name of a person by account identifier.
    public static func of(_ event: ChatEvent, name: (String) -> String, locale: Locale = .current) -> EventDescription {
        switch event {
        case .timerChanged(let seconds):
            return seconds == 0
                ? EventDescription("chat.event.timerOff")
                : EventDescription("chat.event.timerSet %@", [TimerFormat.text(seconds: seconds, locale: locale)])
        case .pinned: return EventDescription("chat.event.pinned")
        case .safetyNumberChanged: return EventDescription("chat.event.safetyNumber")
        case .call(let call): return ofCall(call, name: name)
        case .groupChanged(let change): return ofGroup(change, name: name, locale: locale)
        }
    }

    static func ofCall(_ call: CallLine, name: (String) -> String) -> EventDescription {
        switch (call.kind, call.outcome) {
        case (.group, .started):
            return EventDescription("chat.call.groupStarted %@", [call.who.map(name) ?? ""])
        case (.group, _): return EventDescription("chat.call.group")
        case (.voice, .missed): return EventDescription("chat.call.voiceMissed")
        case (.video, .missed): return EventDescription("chat.call.videoMissed")
        case (.voice, .noAnswer): return EventDescription("chat.call.voiceNoAnswer")
        case (.video, .noAnswer): return EventDescription("chat.call.videoNoAnswer")
        case (.voice, _): return EventDescription(call.outgoing ? "chat.call.voiceOutgoing" : "chat.call.voiceIncoming")
        case (.video, _): return EventDescription(call.outgoing ? "chat.call.videoOutgoing" : "chat.call.videoIncoming")
        }
    }

    static func ofGroup(_ change: GroupChange, name: (String) -> String, locale: Locale) -> EventDescription {
        switch change {
        case .added(let id): return EventDescription("group.event.added %@", [name(id)])
        case .left(let id): return EventDescription("group.event.left %@", [name(id)])
        case .invited(let id): return EventDescription("group.event.invited %@", [name(id)])
        case .joined(let id): return EventDescription("group.event.joined %@", [name(id)])
        case .requestedToJoin(let id): return EventDescription("group.event.requested %@", [name(id)])
        case .madeAdmin(let id): return EventDescription("group.event.madeAdmin %@", [name(id)])
        case .noLongerAdmin(let id): return EventDescription("group.event.noLongerAdmin %@", [name(id)])
        case .renamed(let title): return EventDescription("group.event.renamed %@", [title])
        case .descriptionChanged: return EventDescription("group.event.description")
        case .timerChanged(let seconds):
            return seconds == 0
                ? EventDescription("chat.event.timerOff")
                : EventDescription("chat.event.timerSet %@", [TimerFormat.text(seconds: seconds, locale: locale)])
        case .announcementsOnly(let on):
            return EventDescription(on ? "group.event.announcementsOn" : "group.event.announcementsOff")
        }
    }

    /// The people an event names, whose names the caller must look up first.
    public static func people(in event: ChatEvent) -> [String] {
        guard case .groupChanged(let change) = event else {
            if case .call(let call) = event, let who = call.who { return [who] }
            return []
        }
        switch change {
        case .added(let id), .left(let id), .invited(let id), .joined(let id), .requestedToJoin(let id), .madeAdmin(let id),
            .noLongerAdmin(let id):
            return [id]
        default: return []
        }
    }
}

/// The lengths of a disappearing-message timer (decision 012, board S43).
public enum TimerFormat {
    /// Off and the common choices; a custom time is also possible.
    public static let common: [UInt32] = [0, 30, 300, 3600, 28_800, 86_400, 604_800, 2_419_200]

    /// "30 seconds", "1 hour", "4 weeks", in the phone's language.
    public static func text(seconds: UInt32, locale: Locale = .current) -> String {
        let unit: Duration.UnitsFormatStyle.Unit
        if seconds % 604_800 == 0 { unit = .weeks }
        else if seconds % 86_400 == 0 { unit = .days }
        else if seconds % 3600 == 0 { unit = .hours }
        else if seconds % 60 == 0 { unit = .minutes }
        else { unit = .seconds }
        return Duration.seconds(seconds).formatted(
            Duration.UnitsFormatStyle(allowedUnits: [unit], width: .wide, maximumUnitCount: 1).locale(locale))
    }
}
