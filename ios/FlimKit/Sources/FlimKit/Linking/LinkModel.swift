// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Dispatch
import FlimCoreBindings
import Foundation
import Observation
import Synchronization

/// What linking needs from the core. `Core` is it; tests give their own.
public protocol LinkingBackend: Sendable {
    func link(deviceName: String, observer: any LinkObserver) throws
    func linkThroughHelper(helper: String, pairingCode: String, deviceName: String, observer: any LinkObserver) throws
}

extension Core: LinkingBackend {}

/// Why linking did not finish. The apps' texts are made from these.
public enum LinkFailure: Equatable, Sendable {
    /// The reply waited too long, or the helper forgot the session: "Link again".
    case expired
    /// The account already has the most linked devices Signal allows.
    case tooManyDevices
    /// The helper cannot be reached: offer the other path.
    case helperUnreachable
    /// Signal cannot be reached.
    case unreachable
    /// The user said no to replacing the chats of another account.
    case declined
    /// The code that was scanned is not a pairing code of Flim's page.
    case wrongCode
    case other

    /// Turns what the core threw into a reason. `viaHelper` is whether the link
    /// went through the helper, which decides what a failed connection means.
    public static func from(_ error: any Swift.Error, viaHelper: Bool) -> LinkFailure {
        guard let error = error as? FlimCoreBindings.Error else { return .other }
        switch error {
        case .LinkExpired: return .expired
        case .TooManyDevices: return .tooManyDevices
        case .Declined: return .declined
        case .Helper: return .helperUnreachable
        case .Network: return viaHelper ? .helperUnreachable : .unreachable
        case .Invalid: return viaHelper ? .wrongCode : .other
        case .Service, .Provisioning: return .unreachable
        default: return .other
        }
    }
}

/// Waits on the core's thread for the user's answer to "replace the chats?".
final class ReplaceAccountAnswer: Sendable {
    private let semaphore = DispatchSemaphore(value: 0)
    private let answer = Mutex(false)

    func give(_ replace: Bool) {
        answer.withLock { $0 = replace }
        semaphore.signal()
    }

    func wait() -> Bool {
        semaphore.wait()
        return answer.withLock { $0 }
    }
}

/// How far one connection with its own code got.
struct LinkAttempt: Sendable {
    var showedCode = false
    var answered = false
}

/// Hands what the core says on its own thread to the model on the main actor.
final class LinkObserverBridge: LinkObserver {
    private let onCode: @Sendable (String) -> Void
    private let onAnswered: @Sendable () -> Void
    private let onReplaceAsked: @Sendable (ReplaceAccountAnswer) -> Void
    /// Kept here, so that it is known when the call ends, whatever has reached the main actor by then.
    private let progress = Mutex(LinkAttempt())

    init(
        onCode: @escaping @Sendable (String) -> Void, onAnswered: @escaping @Sendable () -> Void,
        onReplaceAsked: @escaping @Sendable (ReplaceAccountAnswer) -> Void
    ) {
        self.onCode = onCode
        self.onAnswered = onAnswered
        self.onReplaceAsked = onReplaceAsked
    }

    var attempt: LinkAttempt { progress.withLock { $0 } }

    func code(url: String) {
        progress.withLock { $0.showedCode = true }
        onCode(url)
    }

    func answered() {
        progress.withLock { $0.answered = true }
        onAnswered()
    }

    func replaceAccount() -> Bool {
        let answer = ReplaceAccountAnswer()
        onReplaceAsked(answer)
        return answer.wait()
    }
}

/// The steps from the welcome screen to a linked account (decision 008).
@MainActor
@Observable
public final class LinkModel {
    public enum Path: Equatable, Sendable {
        case otherPhone
        case thisPhone
    }

    public enum Step: Equatable, Sendable {
        case welcome
        case choosePath
        case name
        /// Signal on this phone: scan the pairing code that flim.me/link shows.
        case scanPairing
        /// Signal on another phone: the code to scan.
        case code
        /// Signal on this phone: waiting while the user links in Signal.
        case waitingForSignal
        case done
        case failed(LinkFailure)
    }

    public static let maximumNameLength = 50

    public private(set) var step = Step.welcome
    public private(set) var path: Path?
    public var deviceName: String
    /// The text to draw as a QR code, the newest one.
    public private(set) var code: String?
    public private(set) var secondsLeft = 0
    /// The code was scanned and the main device answered: linking is being finished.
    public private(set) var answered = false
    /// The other account's chats would be erased: waiting for the user's answer.
    public private(set) var askingToReplace = false

    private let backend: any LinkingBackend
    private let helper: String
    private let now: @Sendable () -> Date
    private var rotation: CodeRotation?
    private var started = 0
    /// Counts "Show a new code": what an earlier one left open no longer matters.
    private(set) var round = 0
    private var pendingAnswer: ReplaceAccountAnswer?
    private var linked = false
    private let finished: @MainActor () -> Void

    public init(
        backend: any LinkingBackend, defaultName: String = "Flim on iPhone", helper: String = Endpoints.linkHelper,
        now: @escaping @Sendable () -> Date = { Date() }, finished: @escaping @MainActor () -> Void = {}
    ) {
        self.backend = backend
        self.deviceName = defaultName
        self.helper = helper
        self.now = now
        self.finished = finished
    }

    // MARK: Steps

    public func begin() { step = .choosePath }

    public func choose(_ path: Path) {
        self.path = path
        step = .name
    }

    /// The name given in Signal's list of linked devices.
    public var trimmedName: String {
        String(deviceName.trimmingCharacters(in: .whitespacesAndNewlines).prefix(Self.maximumNameLength))
    }

    public var canContinueFromName: Bool { !trimmedName.isEmpty }

    /// The name is asked first, so nothing waits for the user once Signal has answered.
    public func nameConfirmed() {
        guard canContinueFromName, let path else { return }
        switch path {
        case .otherPhone: showCode()
        case .thisPhone: step = .scanPairing
        }
    }

    /// Back one step. The welcome screen is the start.
    public func back() {
        switch step {
        case .choosePath: step = .welcome
        case .name: step = .choosePath
        case .scanPairing, .code, .failed: step = .name
        default: break
        }
    }

    public func linkAgain() {
        code = nil
        guard path != nil else { return begin() }
        step = .name
    }

    // MARK: Signal on another phone

    /// Starts the first code, and renews it from `tick`.
    public func showCode() {
        step = .code
        code = nil
        rotation = CodeRotation(startedAt: now())
        started = 0
        linked = false
        answered = false
        round += 1
        secondsLeft = Int(CodeRotation.period)
        startAttemptsUpToNow()
    }

    /// Called about once a second while the code is shown.
    public func tick() {
        guard step == .code, !answered, let rotation else { return }
        let current = now()
        secondsLeft = rotation.secondsLeft(at: current)
        startAttemptsUpToNow()
        if rotation.isExhausted(at: current) { code = nil }
    }

    /// After five codes: the screen stops and offers "Show a new code".
    public var codesRanOut: Bool {
        guard step == .code, !answered, let rotation else { return false }
        return rotation.isExhausted(at: now())
    }

    private func startAttemptsUpToNow() {
        guard let rotation else { return }
        let wanted = rotation.codesStarted(at: now())
        while started < wanted && !rotation.isExhausted(at: now()) {
            started += 1
            startAttempt()
        }
    }

    /// Each attempt is its own connection with its own code. The core call
    /// blocks until the code is scanned or the connection closes.
    private func startAttempt() {
        let backend = backend
        let name = trimmedName
        let observer = makeObserver()
        let round = round
        Task.detached { [weak self] in
            do {
                try backend.link(deviceName: name, observer: observer)
                await self?.linkSucceeded()
            } catch {
                await self?.attemptFailed(error, attempt: observer.attempt, round: round)
            }
        }
    }

    // MARK: Signal on this phone

    /// The page's pairing code was scanned. Waits while the user links in Signal.
    public func pairingScanned(_ text: String) {
        guard step == .scanPairing else { return }
        step = .waitingForSignal
        linked = false
        let backend = backend
        let helper = helper
        let name = trimmedName
        let observer = makeObserver()
        Task.detached { [weak self] in
            do {
                try backend.linkThroughHelper(helper: helper, pairingCode: text, deviceName: name, observer: observer)
                await self?.linkSucceeded()
            } catch {
                await self?.helperFailed(error)
            }
        }
    }

    // MARK: From the core

    private func makeObserver() -> LinkObserverBridge {
        LinkObserverBridge(
            onCode: { [weak self] url in Task { @MainActor in self?.receivedCode(url) } },
            onAnswered: { [weak self] in Task { @MainActor in self?.receivedAnswer() } },
            onReplaceAsked: { [weak self] answer in Task { @MainActor in self?.askToReplace(answer) } })
    }

    func receivedCode(_ url: String) {
        guard step == .code, !linked, !answered else { return }
        code = url
    }

    func receivedAnswer() {
        guard step == .code, !linked else { return }
        answered = true
        code = nil
    }

    func askToReplace(_ answer: ReplaceAccountAnswer) {
        pendingAnswer = answer
        askingToReplace = true
    }

    /// The user's answer to erasing the chats of another account.
    public func answerReplace(_ replace: Bool) {
        askingToReplace = false
        pendingAnswer?.give(replace)
        pendingAnswer = nil
    }

    /// The chats open at once: sync is shown there (decision 010).
    func linkSucceeded() {
        guard !linked else { return }
        linked = true
        code = nil
        step = .done
        finished()
    }

    /// A connection that showed its own code ended without linking.
    func attemptFailed(_ error: any Swift.Error, attempt: LinkAttempt, round: Int) {
        // Once one code has linked, the other connections end with an error.
        guard !linked else { return }
        if !attempt.answered {
            // A connection closing with its code not scanned is normal: the others,
            // or a new code, go on. One that never gave a code is a failure only
            // if there is nothing else to scan.
            guard round == self.round, !attempt.showedCode, code == nil, !answered, !codesRanOut else { return }
        }
        guard step == .code || step == .name else { return }
        step = .failed(LinkFailure.from(error, viaHelper: false))
    }

    /// The one connection through the helper ended without linking.
    func helperFailed(_ error: any Swift.Error) {
        guard !linked else { return }
        step = .failed(LinkFailure.from(error, viaHelper: true))
    }
}
