// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import FlimKit
import Synchronization

/// Records voice messages as AAC in an MP4 container, mono, as the official apps do (decision 017).
final class MicrophoneRecorder: VoiceRecorder {
    private struct Current {
        var recorder: AVAudioRecorder
        var url: URL
    }

    private let current = Mutex<Current?>(nil)

    func permission() async -> Bool? {
        switch AVAudioApplication.shared.recordPermission {
        case .granted: true
        case .denied: false
        case .undetermined: nil
        @unknown default: nil
        }
    }

    func requestPermission() async -> Bool {
        await AVAudioApplication.requestRecordPermission()
    }

    func start() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetoothHFP])
        try session.setActive(true)
        let url = FileManager.default.temporaryDirectory.appending(path: "voice-\(UUID().uuidString).m4a")
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 24_000, AVNumberOfChannelsKey: 1,
            AVEncoderBitRateKey: 32_000, AVEncoderAudioQualityKey: AVAudioQuality.medium.rawValue,
        ]
        let recorder = try AVAudioRecorder(url: url, settings: settings)
        recorder.isMeteringEnabled = true
        guard recorder.record() else { throw CocoaError(.fileWriteUnknown) }
        current.withLock { $0 = Current(recorder: recorder, url: url) }
    }

    func finish() throws -> RecordedClip {
        guard let taken = current.withLock({ value -> Current? in defer { value = nil }; return value }) else { throw CocoaError(.fileNoSuchFile) }
        let duration = taken.recorder.currentTime
        taken.recorder.stop()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        return RecordedClip(path: taken.url.path(percentEncoded: false), duration: duration, levels: [])
    }

    func discard() {
        guard let taken = current.withLock({ value -> Current? in defer { value = nil }; return value }) else { return }
        taken.recorder.stop()
        taken.recorder.deleteRecording()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    func pause() throws -> RecordedClip? {
        try? finish()
    }

    func level() -> Float {
        current.withLock { value in
            guard let recorder = value?.recorder else { return 0 }
            recorder.updateMeters()
            // -50 dB is quiet and 0 dB is as loud as it gets.
            return max(0, min(1, (recorder.averagePower(forChannel: 0) + 50) / 50))
        }
    }
}
