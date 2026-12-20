// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// What a notification says, without the words: the app puts them in the
/// user's language (decision 020). Nothing here is ever logged.
public struct NotificationContent: Equatable, Sendable {
    public enum Body: Equatable, Sendable {
        case text(String)
        /// A voice message: a microphone and its title, if it has one.
        case voice(title: String?)
        case request
        case reaction(emoji: String)
        case missedCall
        /// A message Flim cannot show.
        case newMessage
    }

    public var key: String
    public var chatID: String
    public var messageID: Int64?
    /// Who wrote.
    public var sender: DisplayName
    /// The group's name, if there is one.
    public var group: String?
    public var body: Body
    public var at: UInt64

    /// Notifications are grouped by chat.
    public var threadID: String { chatID }

    public init(_ notice: Notice) {
        key = notice.key
        chatID = notice.chatId
        messageID = notice.messageId
        sender = DisplayName(notice.sender)
        group = notice.group
        at = notice.at
        switch notice.kind {
        case .request:
            body = .request
        case .reaction:
            body = .reaction(emoji: notice.emoji ?? "")
        case .missedCall:
            body = .missedCall
        case .message:
            if notice.voice {
                body = .voice(title: notice.title.flatMap { $0.isEmpty ? nil : $0 })
            } else if let text = notice.body, !text.isEmpty {
                body = .text(text)
            } else {
                body = .newMessage
            }
        }
    }

    /// With the phone set to hide previews only "New message" shows; a request
    /// never shows its text either way.
    public func hidingPreview() -> NotificationContent {
        var copy = self
        switch body {
        case .text, .voice, .reaction: copy.body = .newMessage
        default: break
        }
        return copy
    }
}

/// The number on the icon: unread messages in chats that are not muted, and not
/// requests, which are not asked for (decision 020).
public enum Badge {
    public static func count(_ chats: [ChatSummary]) -> Int {
        chats.filter { !$0.muted && !$0.request }.reduce(0) { $0 + Int($1.unread) + ($1.unread == 0 && $1.markedUnread ? 1 : 0) }
    }
}

/// When the phone is asked to wake Flim next: 15 minutes ahead, each time Flim
/// leaves the screen and after each refresh. The phone decides when it really runs.
public enum RefreshSchedule {
    public static let earliest: TimeInterval = 15 * 60
    public static let taskIdentifier = "me.flim.refresh"

    public static func next(from now: Date) -> Date { now.addingTimeInterval(earliest) }
}

/// The notification extension when the app is open and listening holds the
/// fetch lock: the message comes to the app and its database, not to the
/// extension (decision 035). The extension looks there until something is due.
public enum WhileAppListens {
    /// The first notices `due` gives, asking every `interval` for up to `limit`.
    /// Empty if none came in time.
    public static func notices(
        limit: Duration, interval: Duration,
        sleep: (Duration) -> Void = { Thread.sleep(forTimeInterval: Double($0.components.seconds) + Double($0.components.attoseconds) / 1e18) },
        due: () throws -> [Notice]
    ) rethrows -> [Notice] {
        var waited = Duration.zero
        while true {
            let found = try due()
            if !found.isEmpty || waited >= limit { return found }
            sleep(interval)
            waited += interval
        }
    }
}
