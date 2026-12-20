// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// A rectangle in points, in the coordinates of the screen.
public struct Frame: Equatable, Sendable {
    public var x: Double
    public var y: Double
    public var width: Double
    public var height: Double

    public init(x: Double, y: Double, width: Double, height: Double) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }

    public var midY: Double { y + height / 2 }
}

/// Where a chat grows out of and shrinks back to (decision 011).
public enum Origin: Equatable, Sendable {
    /// The row it was opened from, at its place now.
    case row(Frame)
    /// The row has scrolled off the screen: shrink towards that edge and fade.
    case offscreen(above: Bool)
    /// There was no row (a notification, or search): rise from the strip.
    case strip
}

/// How the chat's frame and content are drawn at one moment of the movement.
/// `progress` is 0 for the row and 1 for the open chat; everything follows it.
public struct TransitionFrame: Equatable, Sendable {
    public var frame: Frame
    public var cornerRadius: Double
    /// The row's own content: visible at first, gone by a third of the way.
    public var rowContentOpacity: Double
    /// The chat's content: appears from the middle on.
    public var chatContentOpacity: Double
    /// The whole popup, which only fades when it moves towards an edge or the strip.
    public var opacity: Double
}

public enum ChatTransition {
    /// Opening takes about this long without a gesture, in seconds.
    public static let openDuration = 0.22
    public static let closeDuration = 0.16

    /// The most the strip can be dragged up for a full closing, in points.
    public static let scrubDistance = 360.0

    /// The frame for `progress`, from where it starts to the screen.
    public static func frame(progress: Double, origin: Origin, screen: Frame, rowCornerRadius: Double = 18) -> TransitionFrame {
        let p = min(max(progress, 0), 1)
        let start: Frame
        var fadesWithMovement = false
        switch origin {
        case .row(let row):
            start = row
        case .offscreen(let above):
            start = Frame(x: screen.x, y: above ? screen.y : screen.y + screen.height, width: screen.width, height: 0)
            fadesWithMovement = true
        case .strip:
            start = Frame(x: screen.x, y: screen.y + screen.height, width: screen.width, height: 0)
            fadesWithMovement = true
        }
        func mix(_ a: Double, _ b: Double) -> Double { a + (b - a) * p }
        return TransitionFrame(
            frame: Frame(
                x: mix(start.x, screen.x), y: mix(start.y, screen.y), width: mix(start.width, screen.width),
                height: mix(start.height, screen.height)),
            cornerRadius: mix(rowCornerRadius, 0),
            rowContentOpacity: 1 - min(p / (1.0 / 3), 1),
            chatContentOpacity: max((p - 0.5) / 0.5, 0),
            opacity: fadesWithMovement ? min(p / 0.5, 1) : 1)
    }

    /// What a drag up on the strip leads to. Letting go past halfway, or with a
    /// quick flick upwards, closes; otherwise the chat springs back open.
    /// `translation` is how far the finger has moved up (positive), `velocity`
    /// the speed of the finger upwards in points per second.
    public static func closingProgress(translation: Double) -> Double {
        min(max(translation, 0) / scrubDistance, 1)
    }

    public static func shouldClose(translation: Double, velocity: Double) -> Bool {
        if velocity > flickSpeed { return true }
        if velocity < -flickSpeed { return false }
        return closingProgress(translation: translation) > 0.5
    }

    public static let flickSpeed = 600.0

    /// With Reduce Motion, or a phone that cannot keep the movement smooth, the
    /// chat only fades in and out.
    public static func usesCrossfade(reduceMotion: Bool, smooth: Bool) -> Bool {
        reduceMotion || !smooth
    }
}

/// The strip under an open chat (decision 011).
public struct StripContent: Equatable, Sendable {
    public var showsName: Bool
    /// A small still dot: something is unread in other chats.
    public var showsDot: Bool

    /// With the largest text sizes only the caret is shown, never the name alone.
    public static func make(otherChatsUnread: Bool, largestTextSize: Bool) -> StripContent {
        StripContent(showsName: !largestTextSize, showsDot: otherChatsUnread)
    }

    /// The strip is never smaller than a comfortable touch size, with the keyboard up too.
    public static func height(keyboardUp: Bool, textScale: Double) -> Double {
        max(keyboardUp ? Metrics.Strip.heightKeyboardUp : Metrics.Strip.heightKeyboardDown, Metrics.minimumTouchTarget)
            * max(textScale, 1)
    }
}

/// The very first time a chat is opened, the strip's label is emphasised once.
public struct StripHint: Equatable, Sendable {
    public private(set) var shown: Bool

    public init(shown: Bool = false) { self.shown = shown }

    /// True the first time only.
    public mutating func take() -> Bool {
        defer { shown = true }
        return !shown
    }
}

/// The edge swipe back is provided by Flim and only starts at the edge of the screen (decision 011).
public enum EdgeSwipe {
    public static let edgeWidth = 20.0

    public static func starts(atX x: Double, screenWidth: Double) -> Bool {
        x <= edgeWidth || x >= screenWidth - edgeWidth
    }
}
