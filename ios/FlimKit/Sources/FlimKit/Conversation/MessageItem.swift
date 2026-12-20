// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// One line of a chat's timeline, ready to draw (decision 012).
public enum TimelineItem: Identifiable, Equatable, Sendable {
    case day(TimeLabeler.Label, id: String)
    /// The line "unread messages" goes above the first unread message.
    case unreadLine
    case event(EventDescription, id: Int64)
    case message(MessageItem)

    public var id: String {
        switch self {
        case .day(_, let id): "day-\(id)"
        case .unreadLine: "unread"
        case .event(_, let id): "event-\(id)"
        case .message(let item): "message-\(item.id)"
        }
    }
}

/// Reactions on a message, one entry for each emoji.
public struct ReactionCount: Equatable, Sendable {
    public var emoji: String
    public var count: Int
    /// The user's own reaction.
    public var mine: Bool
}

/// A message as the timeline draws it.
public struct MessageItem: Identifiable, Equatable, Sendable {
    public var id: Int64
    public var chatID: String
    public var message: StoredMessage
    public var outgoing: Bool
    /// The first of a run from one person: the picture and name show here (groups).
    public var showsSender: Bool
    public var senderName: DisplayName?
    /// Which of the palette's name colours this person has.
    public var senderColorIndex: Int
    public var time: String
    public var reactions: [ReactionCount]
    public var state: MessageState
    public var quote: Quote?
    public var isDeleted: Bool
    public var isEdited: Bool
    public var linkRanges: [Range<String.Index>]

    /// "Not sent" with "Try again".
    public var failed: Bool { outgoing && state == .failed }
    public var inFlight: Bool { outgoing && state == .sending }
    /// Events, deleted messages and messages that have not been sent cannot be replied to.
    public var canReply: Bool { !isDeleted && message.kind != .event && !failed && !inFlight }
    public var voiceAttachment: FlimCoreBindings.Attachment? { message.attachments.first { $0.voiceMessage } }
}

/// Which colour a group member's name has: the same for the same person, always.
public func senderColorIndex(for sender: String, colors: Int) -> Int {
    guard colors > 0 else { return 0 }
    var hash: UInt64 = 5381
    for byte in sender.utf8 { hash = (hash &* 33) &+ UInt64(byte) }
    return Int(hash % UInt64(colors))
}

/// Finds addresses in a text: underlined and tappable (board S27).
public enum Links {
    public static func ranges(in text: String) -> [Range<String.Index>] {
        let pattern = "(?:https?://|www\\.)[^\\s<>\"]+"
        guard let expression = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive]) else { return [] }
        let trailing = CharacterSet(charactersIn: ".,;:!?)]}'")
        return expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).compactMap { match in
            guard var range = Range(match.range, in: text) else { return nil }
            // A full stop or bracket that ends the sentence is not part of the address.
            while let last = text[range].unicodeScalars.last, trailing.contains(last), range.lowerBound < text.index(before: range.upperBound) {
                range = range.lowerBound..<text.index(before: range.upperBound)
            }
            return range
        }
    }

    /// The first address with `https`, the only kind a preview is fetched for (decision 012).
    public static func firstHTTPS(in text: String) -> String? {
        for range in ranges(in: text) {
            let candidate = String(text[range])
            if candidate.lowercased().hasPrefix("https://") { return candidate }
        }
        return nil
    }
}

/// Builds the lines of the timeline from the core's entries.
public struct TimelineBuilder: Sendable {
    public var labeler: TimeLabeler
    public var isGroup: Bool
    public var colors: Int
    /// Names of people by account identifier.
    public var names: [String: DisplayName]
    /// The user's own account, to tell their own reaction.
    public var ownID: String?

    public init(
        labeler: TimeLabeler, isGroup: Bool, colors: Int = 4, names: [String: DisplayName] = [:], ownID: String? = nil
    ) {
        self.labeler = labeler
        self.isGroup = isGroup
        self.colors = colors
        self.names = names
        self.ownID = ownID
    }

    public func items(_ entries: [TimelineEntry], locale: Locale = .current) -> [TimelineItem] {
        var items: [TimelineItem] = []
        let nameOf: (String) -> String = { id in
            switch names[id] {
            case .text(let text): text
            case .noteToSelf, .unknown, nil: ""
            }
        }
        for entry in entries {
            let message = entry.message
            if entry.startsDay {
                let label = labeler.label(forMilliseconds: message.sentAt)
                items.append(.day(label, id: "\(message.sentAt / 86_400_000)"))
            }
            if entry.unreadFromHere { items.append(.unreadLine) }
            if message.kind == .event {
                if let event = chatEvent(body: message.body) {
                    items.append(.event(EventDescription.of(event, name: nameOf, locale: locale), id: message.id))
                }
                continue
            }
            let counts = Dictionary(grouping: entry.reactions, by: \.emoji).map { emoji, list in
                ReactionCount(emoji: emoji, count: list.count, mine: list.contains { $0.reactor == ownID })
            }
            items.append(
                .message(
                    MessageItem(
                        id: message.id, chatID: message.chatId, message: message, outgoing: message.outgoing,
                        showsSender: isGroup && !message.outgoing && entry.startsGroup,
                        senderName: message.outgoing ? nil : names[message.sender],
                        senderColorIndex: senderColorIndex(for: message.sender, colors: colors),
                        time: labeler.clock(Date(timeIntervalSince1970: Double(message.sentAt) / 1000)),
                        reactions: counts.sorted { ($0.count, $1.emoji) > ($1.count, $0.emoji) }, state: message.state,
                        quote: message.quote, isDeleted: message.deleted, isEdited: message.edited,
                        linkRanges: Links.ranges(in: message.body))))
        }
        return items
    }

    /// The people whose names the lines need.
    public static func people(in entries: [TimelineEntry], isGroup: Bool) -> Set<String> {
        var people = Set<String>()
        for entry in entries {
            let message = entry.message
            if message.kind == .event, let event = chatEvent(body: message.body) {
                people.formUnion(EventDescription.people(in: event))
            } else if !message.outgoing {
                people.insert(message.sender)
            }
            if let quote = message.quote { people.insert(quote.author) }
        }
        return people
    }
}
