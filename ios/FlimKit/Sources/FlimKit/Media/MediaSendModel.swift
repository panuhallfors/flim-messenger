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
/// drawing, a voice caption, more pictures, quality and view once.
@MainActor
@Observable
public final class MediaSendModel {
    public struct Item: Identifiable, Equatable, Sendable {
        public let id = UUID()
        public var file: OutgoingFile
        /// The picture as it was before it was drawn on.
        public var original: OutgoingFile?
        public var isVideo: Bool { file.contentType.hasPrefix("video/") }
        /// Drawing is for still pictures; a GIF would lose its movement.
        public var canDraw: Bool { file.contentType.hasPrefix("image/") && file.contentType != "image/gif" }

        public static func == (lhs: Item, rhs: Item) -> Bool { lhs.id == rhs.id }
    }

    public static let maximumItems = 32

    public private(set) var items: [Item]
    /// The one shown large; drawing is done on it.
    public private(set) var selected = 0
    public var caption = ""
    public var quality = SendQuality.standard
    public private(set) var viewOnce = false
    public private(set) var failure: String?
    public private(set) var sent = false
    /// A voice message that goes right after the pictures.
    public private(set) var voiceCaption: RecordedClip?
    public private(set) var recordingCaption = false
    public private(set) var microphoneDenied = false
    /// Whether the pictures are written already, so that trying again sends only what is left.
    private var picturesWritten = false

    private let source: any MediaSource
    private let chatID: String
    private let replyTo: Int64?
    private let recorder: (any VoiceRecorder)?
    private let lowering: (@Sendable (OutgoingFile) throws -> OutgoingFile)?

    /// `files` are prepared at the highest quality. `lowering` makes the copy of
    /// a picture that is sent when the quality is standard, and the app gives it.
    public init(
        chatID: String, replyTo: Int64?, files: [OutgoingFile], source: any MediaSource, recorder: (any VoiceRecorder)? = nil,
        lowering: (@Sendable (OutgoingFile) throws -> OutgoingFile)? = nil
    ) {
        self.chatID = chatID
        self.replyTo = replyTo
        self.source = source
        self.recorder = recorder
        self.lowering = lowering
        self.items = files.prefix(Self.maximumItems).map { Item(file: $0) }
    }

    public var current: Item? { items.indices.contains(selected) ? items[selected] : nil }

    public func select(_ index: Int) {
        if items.indices.contains(index) { selected = index }
    }

    /// Every temporary file this holds, to remove when it is done.
    public var files: [OutgoingFile] {
        items.flatMap { [$0.file] + ($0.original.map { [$0] } ?? []) }
            + (voiceCaption.map { [Self.voiceFile($0)] } ?? [])
    }

    /// The picture shown, drawn on: the new file stands in for it, and the
    /// first one is kept so that the drawing can be taken off.
    /// An earlier drawing that this one replaces is returned, to remove.
    @discardableResult public func replaceSelected(with file: OutgoingFile) -> OutgoingFile? {
        guard let item = current, item.canDraw else { return nil }
        items[selected].original = item.original ?? item.file
        items[selected].file = file
        return item.original == nil ? nil : item.file
    }

    /// Takes the drawing off. The file of the drawing is returned, to remove.
    @discardableResult public func undoDrawing() -> OutgoingFile? {
        guard let item = current, let original = item.original else { return nil }
        items[selected].file = original
        items[selected].original = nil
        return item.file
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
        selected = min(selected, max(items.count - 1, 0))
        if !viewOnceAllowed { viewOnce = false }
    }

    // MARK: Voice caption

    /// One press starts recording and the next ends it. A press when there is a
    /// recording already takes it away.
    public func toggleVoiceCaption() async {
        guard let recorder else { return }
        if recordingCaption {
            recordingCaption = false
            guard let clip = try? recorder.finish() else { return }
            // A press that recorded nothing is not a message.
            if clip.duration >= 0.3 { voiceCaption = clip } else { try? FileManager.default.removeItem(atPath: clip.path) }
            return
        }
        if voiceCaption != nil { removeVoiceCaption(); return }
        var allowed = await recorder.permission()
        if allowed == nil { allowed = await recorder.requestPermission() }
        guard allowed == true else { microphoneDenied = true; return }
        microphoneDenied = false
        do {
            try recorder.start()
            recordingCaption = true
        } catch {
            failure = String(describing: error)
        }
    }

    public func removeVoiceCaption() {
        if let clip = voiceCaption { try? FileManager.default.removeItem(atPath: clip.path) }
        voiceCaption = nil
    }

    /// Ends what is being recorded and drops it, when the user leaves.
    public func discardVoiceCaption() {
        if recordingCaption { recorder?.discard(); recordingCaption = false }
        removeVoiceCaption()
    }

    private static func voiceFile(_ clip: RecordedClip) -> OutgoingFile {
        OutgoingFile(path: clip.path, contentType: "audio/aac", fileName: nil, voiceMessage: true, width: nil, height: nil)
    }

    public var canSend: Bool { !items.isEmpty && !recordingCaption }

    public func send() async {
        guard canSend else { return }
        let source = source
        let chatID = chatID
        failure = nil
        do {
            if !picturesWritten {
                let originals = items.map(\.file)
                let lowering = quality == .standard ? lowering : nil
                let caption = caption.trimmingCharacters(in: .whitespacesAndNewlines)
                let replyTo = replyTo
                let viewOnce = viewOnce
                // The core keeps its own copies, so what was made for this is removed after.
                let lowered = try await background { () throws -> [OutgoingFile] in
                    try originals.map { try lowering?($0) ?? $0 }
                }
                defer { for (low, original) in zip(lowered, originals) where low.path != original.path { try? FileManager.default.removeItem(atPath: low.path) } }
                _ = try await background { try source.writeMedia(chatId: chatID, files: lowered, caption: caption, replyTo: replyTo, viewOnce: viewOnce) }
                picturesWritten = true
            }
            // Right after the pictures, as a message of its own.
            if let clip = voiceCaption {
                let file = Self.voiceFile(clip)
                _ = try await background { try source.writeMedia(chatId: chatID, files: [file], caption: "", replyTo: nil, viewOnce: false) }
                removeVoiceCaption()
            }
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

    /// The link a message shared, and what to call it: its preview's title, else the address.
    public nonisolated static func link(of message: StoredMessage) -> (url: String, title: String)? {
        if let preview = message.preview, !preview.url.isEmpty {
            let title = preview.title.trimmingCharacters(in: .whitespacesAndNewlines)
            return (preview.url, title.isEmpty ? preview.url : title)
        }
        let found = message.body.split(whereSeparator: \.isWhitespace).first { $0.hasPrefix("https://") || $0.hasPrefix("http://") }
        return found.map { (String($0), String($0)) }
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
