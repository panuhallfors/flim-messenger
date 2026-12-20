// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// A recorded voice message, a file in AAC.
public struct RecordedClip: Equatable, Sendable {
    public var path: String
    public var duration: TimeInterval
    /// Loudness from 0 to 1, a value for each moment, for the waveform.
    public var levels: [Float]

    public init(path: String, duration: TimeInterval, levels: [Float]) {
        self.path = path
        self.duration = duration
        self.levels = levels
    }
}

/// What records. The app's microphone code is it; tests give their own.
public protocol VoiceRecorder: Sendable {
    /// Whether the microphone may be used: `nil` when it has not been asked yet.
    func permission() async -> Bool?
    func requestPermission() async -> Bool
    func start() throws
    /// Ends the recording and gives the file.
    func finish() throws -> RecordedClip
    /// Ends the recording and removes the file.
    func discard()
    /// Pauses what is being recorded and keeps the file as a draft.
    func pause() throws -> RecordedClip?
    /// Loudness now, from 0 to 1.
    func level() -> Float
}

public protocol VoiceSending: Sendable {
    func writeMedia(chatId: String, files: [OutgoingFile], caption: String, replyTo: Int64?, viewOnce: Bool) throws -> StoredMessage
    func sendWaiting() throws
}

extension Core: VoiceSending {}

/// Recording a voice message (decision 017, boards S21 and S22).
///
/// Recording starts as soon as the button is pressed. Released within a second
/// it goes on by itself (tap to stop and send); held longer it records for as
/// long as it is held, and letting go sends. Sliding left cancels. Nothing is
/// ever sent by itself: a phone call or leaving only pauses it.
@MainActor
@Observable
public final class RecordingModel {
    public enum State: Equatable, Sendable {
        case idle
        /// The first use asks for the microphone, and does not record.
        case askingPermission
        case denied
        /// The finger is down.
        case pressing
        /// Released within a second: recording hands-free.
        case handsFree
        /// Held for more than a second: recording while held.
        case holding
        /// An interruption paused it: delete or send.
        case paused(RecordedClip)
        case sending
    }

    /// A press shorter than this is a tap.
    public static let tapLimit: TimeInterval = 1
    /// Sliding left by this much cancels (points).
    public static let cancelDistance = 80.0

    public private(set) var state = State.idle
    public private(set) var elapsed: TimeInterval = 0
    public private(set) var levels: [Float] = []
    public private(set) var willCancel = false
    public private(set) var failure: String?

    private let recorder: any VoiceRecorder
    private let sender: any VoiceSending
    private let chatID: String
    private var replyTo: Int64?
    private var pressedAt: Date?
    private let now: @Sendable () -> Date
    private var startedAt: Date?
    /// The finger was lifted while the microphone was still being asked about or started.
    private var pressInFlight = false
    private var releasedEarly = false

    public init(
        chatID: String, recorder: any VoiceRecorder, sender: any VoiceSending, now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.chatID = chatID
        self.recorder = recorder
        self.sender = sender
        self.now = now
    }

    public var isRecording: Bool {
        switch state {
        case .pressing, .handsFree, .holding: true
        default: false
        }
    }

    public func setReply(_ id: Int64?) { replyTo = id }

    /// The button is pressed. Recording starts at once, unless the microphone has to be asked about.
    public func press() async {
        guard state == .idle || state == .denied, !pressInFlight else { return }
        pressInFlight = true
        releasedEarly = false
        defer { pressInFlight = false }
        failure = nil
        switch await recorder.permission() {
        case nil:
            state = .askingPermission
            let granted = await recorder.requestPermission()
            state = granted ? .idle : .denied
            return
        case false?:
            state = .denied
            return
        case true?:
            break
        }
        do {
            try recorder.start()
            pressedAt = now()
            startedAt = pressedAt
            elapsed = 0
            levels = []
            willCancel = false
            state = .pressing
            // Lifted before it had started: that was a tap.
            if releasedEarly {
                releasedEarly = false
                await release()
            }
        } catch {
            failure = String(describing: error)
            state = .idle
        }
    }

    /// While the finger is down: how far it has moved to the left (positive).
    public func dragged(left distance: Double) {
        guard state == .pressing || state == .holding else { return }
        willCancel = distance >= Self.cancelDistance
        if state == .pressing, let pressedAt, now().timeIntervalSince(pressedAt) > Self.tapLimit { state = .holding }
    }

    /// The finger is lifted. A tap goes on hands-free; a hold sends, or cancels if slid left.
    public func release() async {
        if pressInFlight, state != .pressing {
            releasedEarly = true
            return
        }
        guard state == .pressing || state == .holding, let pressedAt else { return }
        let held = now().timeIntervalSince(pressedAt)
        if held <= Self.tapLimit && !willCancel {
            state = .handsFree
        } else if willCancel {
            cancel()
        } else {
            await sendNow()
        }
    }

    /// Called about ten times a second while recording.
    public func tick() {
        guard isRecording, let startedAt else { return }
        elapsed = now().timeIntervalSince(startedAt)
        levels.append(recorder.level())
        if state == .pressing, now().timeIntervalSince(pressedAt ?? startedAt) > Self.tapLimit { state = .holding }
    }

    /// Stop and send, from the stop button or the paused draft.
    public func send() async { await sendNow() }

    public func cancel() {
        recorder.discard()
        if case .paused(let clip) = state { try? FileManager.default.removeItem(atPath: clip.path) }
        reset()
    }

    /// A phone call, another app taking the microphone, or leaving the chat:
    /// the recording is paused and kept as a draft, never sent.
    public func interrupted() {
        guard isRecording else { return }
        if let clip = try? recorder.pause() {
            state = .paused(clip)
        } else {
            reset()
        }
    }

    private func sendNow() async {
        let clip: RecordedClip
        if case .paused(let kept) = state {
            clip = kept
        } else {
            guard let finished = try? recorder.finish() else { return reset() }
            clip = finished
        }
        // A press that recorded nothing is not a message.
        guard clip.duration >= 0.3 else {
            try? FileManager.default.removeItem(atPath: clip.path)
            return reset()
        }
        state = .sending
        let file = OutgoingFile(
            path: clip.path, contentType: "audio/aac", fileName: nil, voiceMessage: true, width: nil, height: nil)
        let sender = sender
        let chatID = chatID
        let replyTo = replyTo
        do {
            _ = try await background { try sender.writeMedia(chatId: chatID, files: [file], caption: "", replyTo: replyTo, viewOnce: false) }
            try? FileManager.default.removeItem(atPath: clip.path)
            reset()
            _ = try? await background { try sender.sendWaiting() }
        } catch {
            // Kept as a draft: it is not lost.
            failure = String(describing: error)
            state = .paused(clip)
        }
    }

    private func reset() {
        state = .idle
        elapsed = 0
        levels = []
        willCancel = false
        pressedAt = nil
        startedAt = nil
    }
}

/// "0:07" for the time of a recording or a message.
public enum VoiceTime {
    public static func text(_ seconds: TimeInterval) -> String {
        let total = max(Int(seconds), 0)
        return String(format: "%d:%02d", total / 60, total % 60)
    }
}

/// The bars of a waveform from the loudness values.
public enum Waveform {
    /// `count` bars from any number of values, each the loudest of its share.
    public static func bars(_ levels: [Float], count: Int) -> [Float] {
        guard count > 0 else { return [] }
        guard !levels.isEmpty else { return Array(repeating: 0.08, count: count) }
        return (0..<count).map { bar in
            let from = bar * levels.count / count
            let to = max((bar + 1) * levels.count / count, from + 1)
            return min(max(levels[from..<min(to, levels.count)].max() ?? 0, 0.08), 1)
        }
    }
}

/// How fast a voice message plays: 1×, 1.5× and 2×, the choice kept for all.
public enum PlaybackSpeed: Double, Sendable, CaseIterable {
    case normal = 1
    case fast = 1.5
    case faster = 2

    public var next: PlaybackSpeed {
        switch self {
        case .normal: .fast
        case .fast: .faster
        case .faster: .normal
        }
    }

    public var label: String { self == .fast ? "1.5×" : "\(Int(rawValue))×" }

    private static let key = "voice.speed"

    public static func stored(_ defaults: UserDefaults = .standard) -> PlaybackSpeed {
        PlaybackSpeed(rawValue: defaults.double(forKey: key)) ?? .normal
    }

    public func store(_ defaults: UserDefaults = .standard) { defaults.set(rawValue, forKey: Self.key) }
}

/// Which voice message plays after one ends: the next unplayed one in the same
/// chat, if it follows directly (decision 017).
public enum PlaybackPlanner {
    public struct Entry: Equatable, Sendable {
        public var attachmentID: Int64
        public var messageID: Int64
        public var played: Bool
        public var outgoing: Bool

        public init(attachmentID: Int64, messageID: Int64, played: Bool, outgoing: Bool) {
            self.attachmentID = attachmentID
            self.messageID = messageID
            self.played = played
            self.outgoing = outgoing
        }
    }

    /// `messages` is every message of the chat in order, with `nil` for one that
    /// is not a voice message. The next one is the message right after, if it is
    /// an unplayed voice message from someone else.
    public static func next(after attachmentID: Int64, in messages: [Entry?]) -> Int64? {
        guard let at = messages.firstIndex(where: { $0?.attachmentID == attachmentID }), at + 1 < messages.count,
            let following = messages[at + 1], !following.played, !following.outgoing
        else { return nil }
        return following.attachmentID
    }
}
