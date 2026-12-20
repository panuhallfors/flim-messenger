// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class TestClock: Sendable {
    private let value = Mutex(Date(timeIntervalSince1970: 100))
    var now: Date { value.withLock { $0 } }
    func advance(_ seconds: TimeInterval) { value.withLock { $0 = $0.addingTimeInterval(seconds) } }
}

final class FakeRecorder: VoiceRecorder {
    let granted = Mutex<Bool?>(nil)
    let askAnswer = Mutex(true)
    let started = Mutex(0)
    let discarded = Mutex(0)
    let duration = Mutex(3.0)
    let directory = FileManager.default.temporaryDirectory

    func permission() async -> Bool? { granted.withLock { $0 } }
    func requestPermission() async -> Bool {
        let answer = askAnswer.withLock { $0 }
        granted.withLock { $0 = answer }
        return answer
    }
    func start() throws { started.withLock { $0 += 1 } }
    func finish() throws -> RecordedClip { clip() }
    func discard() { discarded.withLock { $0 += 1 } }
    func pause() throws -> RecordedClip? { clip() }
    func level() -> Float { 0.5 }

    private func clip() -> RecordedClip {
        let path = directory.appending(path: "\(UUID().uuidString).m4a").path
        FileManager.default.createFile(atPath: path, contents: Data([1]))
        return RecordedClip(path: path, duration: duration.withLock { $0 }, levels: [0.1, 0.9])
    }
}

final class FakeVoiceSender: VoiceSending {
    let sent = Mutex<[OutgoingFile]>([])
    let fail = Mutex(false)

    func writeMedia(chatId: String, files: [OutgoingFile], caption: String, replyTo: Int64?, viewOnce: Bool) throws -> StoredMessage {
        if fail.withLock({ $0 }) { throw FlimCoreBindings.Error.Network(message: "offline") }
        sent.withLock { $0 += files }
        return message()
    }
    func sendWaiting() throws {}
}

@Suite("017 voice messages") struct VoiceTests {
    @MainActor func make(granted: Bool? = true, clock: TestClock = TestClock()) -> (RecordingModel, FakeRecorder, FakeVoiceSender, TestClock) {
        let recorder = FakeRecorder()
        recorder.granted.withLock { $0 = granted }
        let sender = FakeVoiceSender()
        let model = RecordingModel(chatID: "c:a", recorder: recorder, sender: sender, now: { clock.now })
        return (model, recorder, sender, clock)
    }

    @MainActor @Test func theFirstPressAsksForTheMicrophoneAndDoesNotRecord() async {
        let (model, recorder, _, _) = make(granted: nil)
        await model.press()
        #expect(model.state == .idle)
        #expect(recorder.started.withLock { $0 } == 0)
        await model.press()
        #expect(model.isRecording && recorder.started.withLock { $0 } == 1)
    }

    @MainActor @Test func aRefusedMicrophoneSaysSoAndNothingRecords() async {
        let (model, recorder, _, _) = make(granted: nil)
        recorder.askAnswer.withLock { $0 = false }
        await model.press()
        #expect(model.state == .denied)
        await model.press()
        #expect(model.state == .denied && recorder.started.withLock { $0 } == 0)
    }

    @MainActor @Test func aTapRecordsHandsFreeAndTheNextTapSends() async {
        let (model, _, sender, clock) = make()
        await model.press()
        clock.advance(0.4)
        await model.release()
        #expect(model.state == .handsFree)
        clock.advance(3)
        model.tick()
        #expect(model.elapsed > 3 && !model.levels.isEmpty)
        await model.send()
        #expect(model.state == .idle)
        #expect(sender.sent.withLock { $0 }.count == 1)
        #expect(sender.sent.withLock { $0 }[0].voiceMessage)
        #expect(sender.sent.withLock { $0 }[0].contentType == "audio/aac")
    }

    @MainActor @Test func aHoldRecordsWhileHeldAndLettingGoSends() async {
        let (model, _, sender, clock) = make()
        await model.press()
        clock.advance(2)
        model.tick()
        #expect(model.state == .holding)
        await model.release()
        #expect(model.state == .idle)
        #expect(sender.sent.withLock { $0 }.count == 1)
    }

    @MainActor @Test func slidingLeftCancelsAHoldAndNothingIsSent() async {
        let (model, recorder, sender, clock) = make()
        await model.press()
        clock.advance(2)
        model.dragged(left: 120)
        #expect(model.willCancel)
        await model.release()
        #expect(model.state == .idle)
        #expect(sender.sent.withLock { $0 }.isEmpty)
        #expect(recorder.discarded.withLock { $0 } == 1)
    }

    @MainActor @Test func aHandsFreeRecordingCanBeCancelledWithDelete() async {
        let (model, recorder, sender, clock) = make()
        await model.press()
        clock.advance(0.2)
        await model.release()
        model.cancel()
        #expect(model.state == .idle && sender.sent.withLock { $0 }.isEmpty && recorder.discarded.withLock { $0 } == 1)
    }

    @MainActor @Test func aPhoneCallPausesTheRecordingAndItIsNeverSentByItself() async {
        let (model, _, sender, clock) = make()
        await model.press()
        clock.advance(0.2)
        await model.release()
        model.interrupted()
        guard case .paused = model.state else { Issue.record("expected a paused recording"); return }
        #expect(sender.sent.withLock { $0 }.isEmpty)
        await model.send()
        #expect(sender.sent.withLock { $0 }.count == 1)
    }

    @MainActor @Test func aRecordingThatCouldNotBeSentIsKeptNotLost() async {
        let (model, _, sender, clock) = make()
        sender.fail.withLock { $0 = true }
        await model.press()
        clock.advance(2)
        await model.release()
        guard case .paused = model.state else { Issue.record("expected a kept draft"); return }
        #expect(model.failure != nil)
    }

    @MainActor @Test func aPressThatRecordedNothingIsNotAMessage() async {
        let (model, recorder, sender, clock) = make()
        recorder.duration.withLock { $0 = 0.1 }
        await model.press()
        clock.advance(2)
        await model.release()
        #expect(model.state == .idle && sender.sent.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func aFingerLiftedWhileTheMicrophoneStartsIsATapAndNeverLeavesItStuck() async {
        let (model, _, _, clock) = make()
        let pressed = Task { @MainActor in await model.press() }
        // The press has begun and waits for the microphone when the finger lifts.
        await Task.yield()
        await model.release()
        await pressed.value
        clock.advance(0.1)
        #expect(model.state == .handsFree || model.state == .idle)
        #expect(model.state != .pressing)
    }

    @Test func speedsCycleAndAreRemembered() {
        #expect(PlaybackSpeed.normal.next == .fast)
        #expect(PlaybackSpeed.faster.next == .normal)
        #expect(PlaybackSpeed.fast.label == "1.5×" && PlaybackSpeed.faster.label == "2×")
        let defaults = UserDefaults(suiteName: "flim.tests.\(UUID().uuidString)")!
        #expect(PlaybackSpeed.stored(defaults) == .normal)
        PlaybackSpeed.faster.store(defaults)
        #expect(PlaybackSpeed.stored(defaults) == .faster)
    }

    @Test func theNextUnplayedVoiceMessageStartsOnlyIfItFollowsDirectly() {
        typealias E = PlaybackPlanner.Entry
        let list: [E?] = [E(attachmentID: 1, messageID: 1, played: true, outgoing: false), E(attachmentID: 2, messageID: 2, played: false, outgoing: false), nil, E(attachmentID: 4, messageID: 4, played: false, outgoing: false)]
        #expect(PlaybackPlanner.next(after: 1, in: list) == 2)
        #expect(PlaybackPlanner.next(after: 2, in: list) == nil)
        let own: [E?] = [E(attachmentID: 1, messageID: 1, played: false, outgoing: false), E(attachmentID: 2, messageID: 2, played: false, outgoing: true)]
        #expect(PlaybackPlanner.next(after: 1, in: own) == nil)
    }

    @Test func wavesAreMadeOfTheLoudestOfEachShareWithAQuietFloor() {
        #expect(Waveform.bars([0, 1, 0, 0.5], count: 2) == [1, 0.5])
        #expect(Waveform.bars([], count: 3) == [0.08, 0.08, 0.08])
        #expect(VoiceTime.text(65) == "1:05")
    }
}
