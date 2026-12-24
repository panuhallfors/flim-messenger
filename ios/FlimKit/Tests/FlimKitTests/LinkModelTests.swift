// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

/// A backend whose links finish when the test says so.
final class FakeLinking: LinkingBackend {
    private let calls = Mutex<[String]>([])
    private let outcome: Mutex<(any Swift.Error)?>

    private let answers: Bool

    init(failing error: (any Swift.Error)? = nil, answering: Bool = false) {
        outcome = Mutex(error)
        answers = answering
    }

    var names: [String] { calls.withLock { $0 } }

    func link(deviceName: String, observer: any LinkObserver) throws {
        calls.withLock { $0.append("direct:\(deviceName)") }
        observer.code(url: "sgnl://linkdevice?uuid=\(calls.withLock { $0.count })")
        if answers { observer.answered() }
        if let error = outcome.withLock({ $0 }) { throw error }
        Thread.sleep(forTimeInterval: 60)  // until the process ends: nobody scans
    }

    func linkThroughHelper(helper: String, pairingCode: String, deviceName: String, observer: any LinkObserver) throws {
        calls.withLock { $0.append("helper:\(helper):\(pairingCode):\(deviceName)") }
        if let error = outcome.withLock({ $0 }) { throw error }
    }
}

@Suite("008 linking") struct LinkModelTests {
    @Test func theCodeIsRenewedEvery45SecondsUpToFiveTimes() {
        let start = Date(timeIntervalSince1970: 1000)
        let rotation = CodeRotation(startedAt: start)
        #expect(rotation.codesStarted(at: start) == 1)
        #expect(rotation.codesStarted(at: start.addingTimeInterval(44)) == 1)
        #expect(rotation.codesStarted(at: start.addingTimeInterval(45)) == 2)
        #expect(rotation.codesStarted(at: start.addingTimeInterval(200)) == 5)
        #expect(rotation.codesStarted(at: start.addingTimeInterval(1000)) == 5)
        #expect(!rotation.isExhausted(at: start.addingTimeInterval(224)))
        #expect(rotation.isExhausted(at: start.addingTimeInterval(225)))
    }

    @Test func theCountdownShowsTheSecondsLeftOfTheShownCode() {
        let start = Date(timeIntervalSince1970: 1000)
        let rotation = CodeRotation(startedAt: start)
        #expect(rotation.secondsLeft(at: start) == 45)
        #expect(rotation.secondsLeft(at: start.addingTimeInterval(30.5)) == 15)
        #expect(rotation.secondsLeft(at: start.addingTimeInterval(45)) == 45)
        #expect(rotation.secondsLeft(at: start.addingTimeInterval(300)) == 0)
    }

    @MainActor @Test func theStepsGoFromWelcomeThroughNamingToTheCode() {
        let model = LinkModel(backend: FakeLinking())
        #expect(model.step == .welcome)
        model.begin()
        #expect(model.step == .choosePath)
        model.choose(.thisPhone)
        #expect(model.step == .name)
        #expect(model.deviceName == "Flim on iPhone")
        model.nameConfirmed()
        #expect(model.step == .scanPairing)
    }

    @MainActor @Test func anEmptyNameDoesNotContinueAndALongOneIsCut() {
        let model = LinkModel(backend: FakeLinking())
        model.choose(.thisPhone)
        model.deviceName = "   "
        #expect(!model.canContinueFromName)
        model.nameConfirmed()
        #expect(model.step == .name)
        model.deviceName = String(repeating: "x", count: 80)
        #expect(model.trimmedName.count == LinkModel.maximumNameLength)
    }

    @MainActor @Test func backGoesOneStepAndLinkingAgainStartsFromTheName() {
        let model = LinkModel(backend: FakeLinking())
        model.begin()
        model.choose(.thisPhone)
        model.nameConfirmed()
        model.back()
        #expect(model.step == .name)
        model.back()
        #expect(model.step == .choosePath)
        model.back()
        #expect(model.step == .welcome)
    }

    @MainActor @Test func theHelperPathPassesTheNameAndThePairingCodeToTheCore() async throws {
        let backend = FakeLinking()
        let model = LinkModel(backend: backend, helper: "https://link.example")
        model.choose(.thisPhone)
        model.deviceName = "Flim on my iPhone"
        model.nameConfirmed()
        model.pairingScanned("flim-link:abc:def")
        #expect(model.step == .waitingForSignal)
        try await waitUntil { model.step == .done }
        #expect(backend.names == ["helper:https://link.example:flim-link:abc:def:Flim on my iPhone"])
    }

    @MainActor @Test func aReplyThatWaitedTooLongOffersToLinkAgain() async throws {
        let model = LinkModel(backend: FakeLinking(failing: FlimCoreBindings.Error.LinkExpired(message: "")))
        model.choose(.thisPhone)
        model.nameConfirmed()
        model.pairingScanned("flim-link:abc:def")
        try await waitUntil { model.step == .failed(.expired) }
        model.linkAgain()
        #expect(model.step == .name)
    }

    @MainActor @Test func theHelperBeingUnreachableIsToldApartFromSignalBeingUnreachable() {
        let network = FlimCoreBindings.Error.Network(message: "")
        #expect(LinkFailure.from(network, viaHelper: true) == .helperUnreachable)
        #expect(LinkFailure.from(network, viaHelper: false) == .unreachable)
        #expect(LinkFailure.from(FlimCoreBindings.Error.Helper(message: "503"), viaHelper: true) == .helperUnreachable)
        #expect(LinkFailure.from(FlimCoreBindings.Error.TooManyDevices(message: ""), viaHelper: false) == .tooManyDevices)
        #expect(LinkFailure.from(FlimCoreBindings.Error.Invalid(message: "pairing code"), viaHelper: true) == .wrongCode)
        #expect(LinkFailure.from(FlimCoreBindings.Error.Declined(message: ""), viaHelper: false) == .declined)
    }

    @MainActor @Test func theDirectPathShowsACodeAndStartsAnotherAfter45Seconds() async throws {
        let clock = Mutex(Date(timeIntervalSince1970: 5000))
        let backend = FakeLinking()
        let model = LinkModel(backend: backend, now: { clock.withLock { $0 } })
        model.choose(.otherPhone)
        model.nameConfirmed()
        #expect(model.step == .code)
        try await waitUntil { model.code != nil }
        #expect(backend.names.count == 1)
        clock.withLock { $0 = $0.addingTimeInterval(46) }
        model.tick()
        try await waitUntil { backend.names.count == 2 }
        #expect(model.secondsLeft == 44)
        clock.withLock { $0 = $0.addingTimeInterval(200) }
        model.tick()
        #expect(model.codesRanOut)
        #expect(model.code == nil)
    }

    @MainActor @Test func d008_aFailureAfterTheCodeWasScannedIsShownAtOnce() async throws {
        let backend = FakeLinking(failing: FlimCoreBindings.Error.Database(message: ""), answering: true)
        let model = LinkModel(backend: backend)
        model.choose(.otherPhone)
        model.nameConfirmed()
        try await waitUntil { model.step == .failed(.other) }
    }

    @MainActor @Test func d008_onceAnsweredNoNewCodeIsStartedAndNoneIsShown() {
        let clock = Mutex(Date(timeIntervalSince1970: 5000))
        let model = LinkModel(backend: FakeLinking(), now: { clock.withLock { $0 } })
        model.choose(.otherPhone)
        model.nameConfirmed()
        model.receivedCode("sgnl://first")
        model.receivedAnswer()
        #expect(model.answered)
        #expect(model.code == nil)
        clock.withLock { $0 = $0.addingTimeInterval(300) }
        model.tick()
        model.receivedCode("sgnl://late")
        #expect(model.code == nil)
        #expect(!model.codesRanOut)
    }

    @MainActor @Test func d008_aConnectionThatNeverGaveACodeFailsOnlyWithNothingToScan() {
        let unreachable = FlimCoreBindings.Error.Service(message: "")
        let model = LinkModel(backend: FakeLinking())
        model.choose(.otherPhone)
        model.nameConfirmed()
        model.receivedCode("sgnl://first")
        model.attemptFailed(unreachable, attempt: LinkAttempt(), round: model.round)
        #expect(model.step == .code)
        model.showCode()
        model.attemptFailed(unreachable, attempt: LinkAttempt(), round: model.round)
        #expect(model.step == .failed(.unreachable))
    }

    @MainActor @Test func d008_aCodeThatClosesUnscannedAndAnEarlierRoundAreIgnored() {
        let closed = FlimCoreBindings.Error.Provisioning(message: "")
        let model = LinkModel(backend: FakeLinking())
        model.choose(.otherPhone)
        model.nameConfirmed()
        model.attemptFailed(closed, attempt: LinkAttempt(showedCode: true), round: model.round)
        #expect(model.step == .code)
        let earlier = model.round
        model.showCode()
        model.attemptFailed(closed, attempt: LinkAttempt(), round: earlier)
        #expect(model.step == .code)
    }

    @MainActor @Test func theAnswerToReplacingAnotherAccountReachesTheCoreThread() async throws {
        let model = LinkModel(backend: FakeLinking())
        let answer = ReplaceAccountAnswer()
        model.askToReplace(answer)
        #expect(model.askingToReplace)
        let waiting = Task.detached { answer.wait() }
        model.answerReplace(true)
        #expect(await waiting.value)
        #expect(!model.askingToReplace)
    }
}

/// Waits for a condition on the main actor, for up to five seconds.
@MainActor func waitUntil(_ condition: @MainActor () -> Bool) async throws {
    for _ in 0..<500 where !condition() { try await Task.sleep(for: .milliseconds(10)) }
    #expect(condition())
}
