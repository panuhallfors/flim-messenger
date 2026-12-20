// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

public protocol MediaSource: Sendable {
    func writeMedia(chatId: String, files: [OutgoingFile], caption: String, replyTo: Int64?, viewOnce: Bool) throws -> StoredMessage
    func sendWaiting() throws
    func fetchAttachment(attachmentId: Int64) throws
    func shared(chatId: String, kind: SharedKind, limit: UInt32) throws -> [StoredMessage]
}

extension Core: MediaSource {}

/// What the user prepares before a photo or video is sent (board S26): caption,
/// more pictures, quality and view once.
@MainActor
@Observable
public final class MediaSendModel {
    public struct Item: Identifiable, Equatable, Sendable {
        public let id = UUID()
        public var file: OutgoingFile
        public var isVideo: Bool { file.contentType.hasPrefix("video/") }

        public static func == (lhs: Item, rhs: Item) -> Bool { lhs.id == rhs.id }
    }

    public static let maximumItems = 32

    public private(set) var items: [Item]
    public var caption = ""
    public var quality = SendQuality.standard
    public private(set) var viewOnce = false
    public private(set) var failure: String?
    public private(set) var sent = false

    private let source: any MediaSource
    private let chatID: String
    private let replyTo: Int64?

    public init(chatID: String, replyTo: Int64?, files: [OutgoingFile], source: any MediaSource) {
        self.chatID = chatID
        self.replyTo = replyTo
        self.source = source
        self.items = files.prefix(Self.maximumItems).map { Item(file: $0) }
    }

    /// View once is for a single photo or video.
    public var viewOnceAllowed: Bool { items.count == 1 && items[0].file.contentType.hasPrefix(items[0].isVideo ? "video/" : "image/") }

    /// Turning it on is ignored when more than one picture is chosen.
    public func setViewOnce(_ value: Bool) {
        viewOnce = value && viewOnceAllowed
    }

    public func add(_ file: OutgoingFile) {
        guard items.count < Self.maximumItems else { return }
        items.append(Item(file: file))
        viewOnce = false
    }

    public func remove(_ item: Item) {
        items.removeAll { $0.id == item.id }
        if !viewOnceAllowed { viewOnce = false }
    }

    public var canSend: Bool { !items.isEmpty }

    public func send() async {
        guard canSend else { return }
        let source = source
        let chatID = chatID
        let files = items.map(\.file)
        let caption = caption.trimmingCharacters(in: .whitespacesAndNewlines)
        let replyTo = replyTo
        let viewOnce = viewOnce
        do {
            _ = try await background { try source.writeMedia(chatId: chatID, files: files, caption: caption, replyTo: replyTo, viewOnce: viewOnce) }
            sent = true
            _ = try? await background { try source.sendWaiting() }
        } catch {
            failure = String(describing: error)
        }
    }
}

/// Everything shared in a chat (board S33): media, files and links grouped by month.
@MainActor
@Observable
public final class SharedMediaModel {
    public struct Section: Identifiable, Equatable, Sendable {
        public var id: String
        public var title: String
        public var messages: [StoredMessage]
    }

    public private(set) var sections: [Section] = []
    public private(set) var loaded = false

    private let source: any MediaSource
    private let chatID: String
    private let calendar: Calendar
    private let locale: Locale

    public init(chatID: String, source: any MediaSource, calendar: Calendar = .current, locale: Locale = .current) {
        self.chatID = chatID
        self.source = source
        self.calendar = calendar
        self.locale = locale
    }

    public func load(_ kind: SharedKind) async {
        let source = source
        let chatID = chatID
        let messages = (try? await background { try source.shared(chatId: chatID, kind: kind, limit: 500) }) ?? []
        sections = Self.group(messages, calendar: calendar, locale: locale)
        loaded = true
    }

    /// Newest first, a section for each month. View-once messages are left out by the core.
    public static func group(_ messages: [StoredMessage], calendar: Calendar, locale: Locale) -> [Section] {
        var order: [String] = []
        var groups: [String: [StoredMessage]] = [:]
        var titles: [String: String] = [:]
        let formatter = DateFormatter()
        formatter.calendar = calendar
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        formatter.setLocalizedDateFormatFromTemplate("MMMM yyyy")
        for message in messages.sorted(by: { $0.sentAt > $1.sentAt }) {
            let date = Date(timeIntervalSince1970: Double(message.sentAt) / 1000)
            let parts = calendar.dateComponents([.year, .month], from: date)
            let key = String(format: "%04d-%02d", parts.year ?? 0, parts.month ?? 0)
            if groups[key] == nil {
                order.append(key)
                titles[key] = formatter.string(from: date)
            }
            groups[key, default: []].append(message)
        }
        return order.map { Section(id: $0, title: titles[$0] ?? $0, messages: groups[$0] ?? []) }
    }
}
