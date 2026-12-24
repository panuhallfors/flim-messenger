// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import FlimCoreBindings
import FlimKit
import MediaPlayer
import Observation
import SwiftUI

/// Plays voice messages, one at a time (decision 017). Playing goes on when the
/// user leaves the chat or locks the phone, with the system's controls.
@MainActor
@Observable
final class PlaybackCenter {
    static let shared = PlaybackCenter()

    private(set) var playingID: Int64?
    private(set) var isPlaying = false
    private(set) var progress = 0.0
    private(set) var duration = 0.0
    var speed = PlaybackSpeed.stored()

    private var player: AVPlayer?
    private var path: String?
    private var core: (any MediaReading & VoicePlayed)?
    private var observer: Any?
    private var endObserver: NSObjectProtocol?
    private var proximityObserver: NSObjectProtocol?
    private var onEnd: ((Int64) -> Void)?

    func toggle(attachmentID: Int64, core: any MediaReading & VoicePlayed, onEnd: @escaping (Int64) -> Void) {
        if playingID == attachmentID {
            isPlaying ? pause() : resume()
        } else {
            Task { await start(attachmentID: attachmentID, core: core, onEnd: onEnd) }
        }
    }

    private func start(attachmentID: Int64, core: any MediaReading & VoicePlayed, onEnd: @escaping (Int64) -> Void) async {
        stop()
        guard let opened = try? await background({ try core.attachmentOpen(attachmentId: attachmentID) }) else { return }
        path = opened
        self.core = core
        self.onEnd = onEnd
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothHFP])
        try? session.setActive(true)
        let item = AVPlayerItem(url: URL(fileURLWithPath: opened))
        // The pitch of the voice stays the same at 1.5× and 2×.
        item.audioTimePitchAlgorithm = .spectral
        let player = AVPlayer(playerItem: item)
        self.player = player
        playingID = attachmentID
        duration = (try? await item.asset.load(.duration).seconds) ?? 0
        observer = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.1, preferredTimescale: 600), queue: .main) { [weak self] time in
            MainActor.assumeIsolated {
                guard let self, self.duration > 0 else { return }
                self.progress = min(time.seconds / self.duration, 1)
            }
        }
        endObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.finished() }
        }
        UIDevice.current.isProximityMonitoringEnabled = true
        proximityObserver = NotificationCenter.default.addObserver(forName: UIDevice.proximityStateDidChangeNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated {
                // Held to the ear: the earpiece; otherwise the speaker.
                let near = UIDevice.current.proximityState
                try? AVAudioSession.sharedInstance().overrideOutputAudioPort(near ? .none : .speaker)
            }
        }
        resume()
        let id = attachmentID
        Task { _ = try? await background { try core.voiceMessagePlayed(attachmentId: id) } }
    }

    func resume() {
        player?.rate = Float(speed.rawValue)
        isPlaying = true
    }

    func pause() {
        player?.pause()
        isPlaying = false
    }

    func cycleSpeed() {
        speed = speed.next
        speed.store()
        if isPlaying { player?.rate = Float(speed.rawValue) }
    }

    /// Dragging along the waveform.
    func seek(to fraction: Double) {
        guard duration > 0 else { return }
        player?.seek(to: CMTime(seconds: duration * min(max(fraction, 0), 1), preferredTimescale: 600))
        progress = fraction
    }

    private func finished() {
        let id = playingID
        let next = onEnd
        stop()
        if let id { next?(id) }
    }

    func stop() {
        player?.pause()
        if let observer { player?.removeTimeObserver(observer) }
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        observer = nil
        endObserver = nil
        if let proximityObserver { NotificationCenter.default.removeObserver(proximityObserver) }
        proximityObserver = nil
        player = nil
        if let path, let core {
            Task { _ = try? await background { try core.attachmentClose(path: path) } }
        }
        path = nil
        playingID = nil
        isPlaying = false
        progress = 0
        UIDevice.current.isProximityMonitoringEnabled = false
    }
}

protocol VoicePlayed: Sendable {
    func voiceMessagePlayed(attachmentId: Int64) throws
}

extension Core: VoicePlayed {}

/// A voice message in a bubble: play, waveform, time, speed (decision 017, board S34).
struct VoicePlayerView: View {
    let item: MessageItem
    let attachment: FlimCoreBindings.Attachment
    @Environment(\.palette) private var palette
    @Environment(\.mediaCore) private var mediaCore
    @Environment(\.playNext) private var playNext
    @State private var bars: [Float] = []
    private let center = PlaybackCenter.shared

    private var isCurrent: Bool { center.playingID == attachment.id }

    var body: some View {
        HStack(spacing: 10) {
            Button {
                if let core = mediaCore as? (any MediaReading & VoicePlayed) {
                    center.toggle(attachmentID: attachment.id, core: core, onEnd: playNext)
                }
            } label: {
                Image(systemName: isCurrent && center.isPlaying ? "pause.fill" : "play.fill").font(.system(size: 14))
                    .foregroundStyle(Color(palette.icon)).frame(width: 36, height: 36)
                    .background(Color(palette.playerButton), in: Circle()).frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isCurrent && center.isPlaying ? "voice.pause" : "voice.play")
            VStack(alignment: .leading, spacing: 4) {
                GeometryReader { proxy in
                    WaveformView(bars: bars.isEmpty ? Array(repeating: 0.3, count: 36) : bars, played: isCurrent ? center.progress : 0)
                        .gesture(DragGesture(minimumDistance: 0).onChanged { drag in
                            if isCurrent { center.seek(to: drag.location.x / proxy.size.width) }
                        })
                }
                .frame(width: 150, height: 26)
                HStack(spacing: 8) {
                    if !attachment.played && !item.outgoing { Circle().fill(Color(palette.unreadStrong)).frame(width: 6, height: 6).accessibilityLabel("voice.unplayed") }
                    Text(VoiceTime.text(isCurrent ? center.progress * center.duration : 0)).font(.system(size: 12).monospacedDigit()).foregroundStyle(Color(palette.textTimestamp))
                    if isCurrent {
                        Button { center.cycleSpeed() } label: { Text(center.speed.label).font(.system(size: 12, weight: .semibold)).padding(.horizontal, 6).padding(.vertical, 2).background(Color(palette.playerButton), in: Capsule()) }
                            .buttonStyle(.plain).accessibilityLabel("voice.speed")
                    }
                }
            }
        }
        .task(id: attachment.state) {
            guard attachment.state == .present, let core = mediaCore else { return }
            bars = await WaveformLoader.bars(attachmentID: attachment.id, core: core)
        }
    }
}

private struct PlayNextKey: EnvironmentKey {
    static let defaultValue: @MainActor (Int64) -> Void = { _ in }
}

extension EnvironmentValues {
    /// Called when a voice message ends, to start the next unplayed one.
    var playNext: @MainActor (Int64) -> Void {
        get { self[PlayNextKey.self] }
        set { self[PlayNextKey.self] = newValue }
    }
}

/// Reads a voice message's loudness once, to draw its waveform.
enum WaveformLoader {
    static func bars(attachmentID: Int64, core: any MediaReading) async -> [Float] {
        guard let path = try? await background({ try core.attachmentOpen(attachmentId: attachmentID) }) else { return [] }
        defer { Task { _ = try? await background { try core.attachmentClose(path: path) } } }
        return (try? await background { () -> [Float] in
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
            let frames = AVAudioFrameCount(file.length)
            guard frames > 0, let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: frames) else { return [] }
            try file.read(into: buffer)
            guard let samples = buffer.floatChannelData?[0] else { return [] }
            let step = max(Int(frames) / 1000, 1)
            let levels: [Float] = stride(from: 0, to: Int(frames), by: step).map { abs(samples[$0]) }
            return Waveform.bars(levels.map { min($0 * 3, 1) }, count: 36)
        }) ?? []
    }
}
