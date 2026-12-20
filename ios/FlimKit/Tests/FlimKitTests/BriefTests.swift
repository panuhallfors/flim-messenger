// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeBrief: BriefSource {
    let candidates = Mutex<[Int64]>([])
    let made = Mutex<[Int64]>([])
    let failures = Mutex<[Int64: BriefFailure]>([:])
    let views = Mutex<[Int64: BriefView]>([:])
    let finished = Mutex<[(Int64, BriefResult?, BriefFailure?)]>([])
    let inUse = Mutex<[Bool]>([])
    let heading = Mutex("")
    let context = Mutex<[BriefContext]>([BriefContext(replyTarget: false, sender: "Anni", text: "Coming?")])
    let checkFailure = Mutex<BriefFailure?>(nil)
    let codeStatus = Mutex(CodeStatus.valid)
    let answers = Mutex<[Bool]>([])
    let closed = Mutex<[String]>([])

    func briefView(messageId: Int64) throws -> BriefView { views.withLock { $0[messageId] } ?? BriefView(state: .none, title: "", summary: "", transcript: "", madeHere: false, failure: nil, canShareVisible: false) }
    func briefMethodInUse(inUse: Bool) throws { self.inUse.withLock { $0.append(inUse) } }
    func briefHeading(text: String) throws { heading.withLock { $0 = text } }
    func briefCandidates() throws -> [Int64] { candidates.withLock { $0 } }
    func makeBrief(messageId: Int64, method: BriefMethod) throws -> BriefFailure? { made.withLock { $0.append(messageId) }; return failures.withLock { $0[messageId] } }
    func briefStartOnDevice(messageId: Int64) throws -> OnDeviceJob { OnDeviceJob(audioPath: "/tmp/a.m4a", context: context.withLock { $0 }) }
    func briefFinishOnDevice(messageId: Int64, result: BriefResult?, failure: BriefFailure?) throws { finished.withLock { $0.append((messageId, result, failure)) } }
    func briefQuestion(messageId: Int64) throws -> Question? { Question(messageId: messageId, title: "Dinner", summary: "At seven.") }
    func briefAnswer(messageId: Int64, send: Bool) throws { answers.withLock { $0.append(send) } }
    func briefShare(messageId: Int64) throws {}
    func briefCheckMethod(samplePath: String, contentType: String, method: BriefMethod) throws -> MethodCheck {
        checkFailure.withLock { $0 }.map { MethodCheck.failed(failure: $0) } ?? .worked(title: "Dinner", summary: "At seven.")
    }
    func briefCheckCode(address: String, code: String) throws -> CodeStatus { codeStatus.withLock { $0 } }
    func attachmentClose(path: String) throws { closed.withLock { $0.append(path) } }
}

final class MemoryStore: MethodStore {
    let value: Mutex<MethodSettings>
    init(_ settings: MethodSettings = MethodSettings()) { value = Mutex(settings) }
    func load() -> MethodSettings { value.withLock { $0 } }
    func save(_ settings: MethodSettings) { value.withLock { $0 = settings } }
}

final class FakeDevice: OnDeviceTranscriber {
    let state = Mutex(DeviceReadiness.ready)
    let transcript = Mutex("we eat at seven")
    let answer = Mutex(#"{"title":"Dinner","summary":"We eat at seven."}"#)
    let failing = Mutex(false)
    func readiness() async -> DeviceReadiness { state.withLock { $0 } }
    func transcribe(audioPath: String) async throws -> String {
        if failing.withLock({ $0 }) { throw OnDeviceError.failed }
        let text = transcript.withLock { $0 }
        if text.isEmpty { throw OnDeviceError.empty }
        return text
    }
    func complete(system: String, user: String) async throws -> String { answer.withLock { $0 } }
}

let customServer: CustomServer = {
    var server = CustomServer()
    server.transcriptionAddress = "https://api.example.com/v1"
    server.transcriptionKey = "secret"
    server.transcriptionModel = "listen"
    server.summaryModel = "write"
    return server
}()

@Suite("023 and 024 voice brief") struct BriefTests {
    @MainActor func worker(_ store: MemoryStore, _ source: FakeBrief = FakeBrief(), _ device: FakeDevice = FakeDevice()) -> (BriefWorker, FakeBrief, FakeDevice) {
        (BriefWorker(source: source, store: store, device: device, changes: ChangeCenter()), source, device)
    }

    @MainActor @Test func withNoMethodNothingIsMade() async {
        let (worker, source, _) = worker(MemoryStore())
        source.candidates.withLock { $0 = [1, 2] }
        await worker.runPending()
        #expect(source.made.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func theMissingOnesAreMadeNewestFirstOneAtATime() async {
        let store = MemoryStore(MethodSettings(inUse: .custom, custom: customServer))
        let (worker, source, _) = worker(store)
        source.candidates.withLock { $0 = [9, 5, 2] }
        await worker.runPending()
        #expect(source.made.withLock { $0 } == [9, 5, 2])
    }

    @MainActor @Test func noAnswerStopsTheRunAndTheRestWaitForTheNextOpening() async {
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "abc"))
        let (worker, source, _) = worker(store)
        source.candidates.withLock { $0 = [9, 5, 2] }
        source.failures.withLock { $0[5] = .noAnswer }
        await worker.runPending()
        #expect(source.made.withLock { $0 } == [9, 5])
        // Changes that come meanwhile do not try again; opening Flim does.
        await worker.runPending()
        #expect(source.made.withLock { $0 } == [9, 5])
        source.failures.withLock { $0[5] = nil }
        worker.reopened()
        await worker.runPending()
        #expect(source.made.withLock { $0 } == [9, 5, 9, 5, 2])
    }

    @MainActor @Test func anotherFailureDoesNotStopTheRest() async {
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "abc"))
        let (worker, source, _) = worker(store)
        source.candidates.withLock { $0 = [9, 5] }
        source.failures.withLock { $0[9] = .unusableAnswer }
        await worker.runPending()
        #expect(source.made.withLock { $0 } == [9, 5])
    }

    @MainActor @Test func onTheDeviceTheTranscriptAndThenTheSummaryAreMadeAndGivenToTheCore() async {
        let store = MemoryStore(MethodSettings(inUse: .device, deviceConfirmed: true))
        let (worker, source, _) = worker(store)
        let failure = await worker.make(7)
        #expect(failure == nil)
        let done = source.finished.withLock { $0 }
        #expect(done.count == 1 && done[0].1 == BriefResult(title: "Dinner", summary: "We eat at seven.", transcript: "we eat at seven"))
        #expect(source.closed.withLock { $0 } == ["/tmp/a.m4a"])
        #expect(source.made.withLock { $0 }.isEmpty)
    }

    @MainActor @Test func aPhoneThatIsNotReadyGivesGeneralAndNoPartialResult() async {
        let store = MemoryStore(MethodSettings(inUse: .device, deviceConfirmed: true))
        let device = FakeDevice()
        device.state.withLock { $0 = .preparing }
        let (worker, source, _) = worker(store, FakeBrief(), device)
        #expect(await worker.make(7) == .general)
        // The core is told why, so the message can say "isn't ready yet"; no result is made.
        let done = source.finished.withLock { $0 }
        #expect(done.count == 1 && done[0].1 == nil && done[0].2 == .general)
    }

    @MainActor @Test func anEmptyTranscriptOrAnUnreadableAnswerIsUnusable() async {
        let store = MemoryStore(MethodSettings(inUse: .device, deviceConfirmed: true))
        let device = FakeDevice()
        device.transcript.withLock { $0 = "" }
        let (first, source, _) = worker(store, FakeBrief(), device)
        #expect(await first.make(1) == .unusableAnswer)
        #expect(source.finished.withLock { $0 }[0].2 == .unusableAnswer)
        device.transcript.withLock { $0 = "hello" }
        device.answer.withLock { $0 = "sorry" }
        #expect(await first.make(2) == .unusableAnswer)
        device.failing.withLock { $0 = true }
        #expect(await first.make(3) == .general)
    }

    @MainActor @Test func theHeadingAndTheMethodFlagAreGivenAtEachStart() async {
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "abc"))
        let (worker, source, _) = worker(store)
        await worker.configure(heading: "Summary by Flim Messenger")
        #expect(source.heading.withLock { $0 } == "Summary by Flim Messenger")
        #expect(source.inUse.withLock { $0 } == [true])
    }

    @Test func eachFailureHasOneLineAndOneAction() {
        #expect(BriefProblem(.noMethod, ownServer: false) == BriefProblem(.noMethod, ownServer: true))
        #expect(BriefProblem(.noMethod, ownServer: false).action == .setUp)
        #expect(BriefProblem(.noAnswer, ownServer: false).action == .tryAgain)
        #expect(BriefProblem(.signInRefused, ownServer: true).key == "brief.failure.signIn")
        #expect(BriefProblem(.signInRefused, ownServer: false).key == "brief.failure.codeRefused")
    }

    @MainActor @Test func theLineShowsTheSummaryFirstAndTheTranscriptAfterATap() async {
        let source = FakeBrief()
        source.views.withLock { $0[3] = BriefView(state: .ready, title: "Dinner", summary: "At seven.", transcript: "We eat at seven, bring bread.", madeHere: false, failure: nil, canShareVisible: true) }
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "a"))
        let (worker, _, _) = worker(store, source)
        let model = BriefModel(messageID: 3, source: source, worker: worker, store: store, prompt: FirstVoicePrompt(defaults: UserDefaults(suiteName: "t.\(UUID())")!))
        await model.load()
        #expect(model.content == .ready(title: "Dinner", text: "At seven.", showingTranscript: false, selectable: true))
        model.toggle()
        #expect(model.content == .ready(title: "Dinner", text: "We eat at seven, bring bread.", showingTranscript: true, selectable: true))
        #expect(model.canShare)
    }

    @MainActor @Test func withoutAMethodTheFirstVoiceMessageGetsTheBlockAndLaterOnesAQuietLine() async {
        let source = FakeBrief()
        let store = MemoryStore()
        let (worker, _, _) = worker(store, source)
        let prompt = FirstVoicePrompt(defaults: UserDefaults(suiteName: "t.\(UUID())")!)
        let model = BriefModel(messageID: 1, source: source, worker: worker, store: store, prompt: prompt)
        await model.load()
        #expect(model.content == .needsSetup(prominent: true))
        model.promptSeen()
        #expect(model.content == .needsSetup(prominent: false))
    }

    @MainActor @Test func aFailureShowsItsReasonAndTryAgainMakesItAgain() async {
        let source = FakeBrief()
        source.views.withLock { $0[4] = BriefView(state: .failed, title: "", summary: "", transcript: "", madeHere: true, failure: .tooManyRequests, canShareVisible: false) }
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "a"))
        let (worker, _, _) = worker(store, source)
        let model = BriefModel(messageID: 4, source: source, worker: worker, store: store, prompt: FirstVoicePrompt(defaults: UserDefaults(suiteName: "t.\(UUID())")!))
        await model.load()
        #expect(model.content == .failed(BriefProblem(.tooManyRequests, ownServer: false)))
        await model.make()
        #expect(source.made.withLock { $0 } == [4])
    }

    @MainActor @Test func theQuestionIsAnsweredOrLeftAskingWhenClosed() async {
        let source = FakeBrief()
        let model = BriefQuestionModel(source: source)
        await model.check(messageID: 5)
        #expect(model.question?.title == "Dinner")
        model.dismiss()
        #expect(model.question == nil && source.answers.withLock { $0 }.isEmpty)
        await model.check(messageID: 5)
        await model.answer(send: true)
        #expect(source.answers.withLock { $0 } == [true])
    }

    @MainActor @Test func aServerIsUsedOnlyAfterTheCheckPassesAndAnEarlierSetupStaysIfItFails() async {
        let source = FakeBrief()
        let store = MemoryStore(MethodSettings(inUse: .flim, flimCode: "abc"))
        let model = TranscriptionSetupModel(source: source, store: store, device: FakeDevice(), samplePath: "/tmp/sample.m4a")
        model.custom = customServer
        source.checkFailure.withLock { $0 = .signInRefused }
        model.saveCustom()
        await settle(model)
        #expect(model.checking == .failed(BriefProblem(.signInRefused, ownServer: true)))
        #expect(store.load().inUse == .flim)
        source.checkFailure.withLock { $0 = nil }
        model.saveCustom()
        for _ in 0..<200 where model.checking != .worked(title: "Dinner", summary: "At seven.") { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(store.load().inUse == .custom && store.load().custom == customServer)
        #expect(source.inUse.withLock { $0 }.last == true)
        await model.switchTo(.flim)
        #expect(store.load().inUse == .flim)
    }

    @MainActor func settle(_ model: TranscriptionSetupModel) async {
        for _ in 0..<200 where model.checking == .running || model.checking == .idle { try? await Task.sleep(for: .milliseconds(5)) }
    }

    @MainActor @Test func anIncompleteServerIsNotChecked() async {
        let source = FakeBrief()
        let model = TranscriptionSetupModel(source: source, store: MemoryStore(), device: FakeDevice(), samplePath: "/tmp/s")
        model.custom.transcriptionAddress = "http://insecure.example"
        model.saveCustom()
        #expect(model.checking == .idle)
        #expect(!model.custom.complete)
    }

    @MainActor @Test func anUnknownAndARevokedCodeAreToldApartAndNeitherTurnsTheMethodOn() async {
        let source = FakeBrief()
        let store = MemoryStore()
        let model = TranscriptionSetupModel(source: source, store: store, device: FakeDevice(), samplePath: "/tmp/s")
        source.codeStatus.withLock { $0 = .unknown }
        model.saveCode("nope")
        await settle(model)
        #expect(model.checking == .codeUnknown)
        source.codeStatus.withLock { $0 = .revoked }
        model.saveCode("old")
        for _ in 0..<200 where model.checking == .codeUnknown { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(model.checking == .codeRevoked)
        #expect(store.load().inUse == nil)
        source.codeStatus.withLock { $0 = .valid }
        model.saveCode("good")
        for _ in 0..<200 where store.load().inUse == nil { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(store.load().inUse == .flim && store.load().flimCode == "good")
        await model.removeCode()
        #expect(store.load().inUse == nil)
    }

    @MainActor @Test func theChoiceOfThePhoneIsDisabledUntilItIsReady() async {
        let device = FakeDevice()
        device.state.withLock { $0 = .noLanguageModel }
        let store = MemoryStore()
        let model = TranscriptionSetupModel(source: FakeBrief(), store: store, device: device, samplePath: "/tmp/s")
        await model.load()
        await model.useDevice()
        #expect(!model.deviceAvailable && store.load().inUse == nil)
        device.state.withLock { $0 = .ready }
        await model.load()
        await model.useDevice()
        #expect(store.load().inUse == .device)
    }

    @Test func aSeparateSummaryAddressNeedsItsOwnKey() {
        var server = customServer
        #expect(server.complete && !server.usesSeparateSummaryService)
        server.summaryAddress = "https://other.example/v1"
        #expect(server.usesSeparateSummaryService && !server.complete)
        server.summaryKey = "second"
        #expect(server.complete)
    }
}
