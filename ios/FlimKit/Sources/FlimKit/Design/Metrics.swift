// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// Sizes, in points, from decision 006. Text sizes scale with Dynamic Type in the app.
public enum Metrics {
    public static let screenMargin = 20.0
    public static let cardRadius = 18.0
    public static let bubbleRadius = 20.0
    public static let bubbleTailRadius = 7.0
    public static let bannerRadius = 24.0
    public static let sheetTopRadius = 34.0
    public static let callEventRadius = 18.0
    /// Hit areas are never smaller than this.
    public static let minimumTouchTarget = 44.0
    public static let dividerInset = 74.0

    /// The size of the area that takes a tap on a control drawn at `drawn` points.
    public static func hitSize(for drawn: Double) -> Double {
        max(drawn, minimumTouchTarget)
    }

    public enum Composer {
        public static let plusSize = 40.0
        public static let fieldHeight = 42.0
        public static let fieldRadius = 21.0
        public static let buttonSize = 42.0
    }

    public enum Strip {
        public static let heightKeyboardDown = 78.0
        public static let heightKeyboardUp = 54.0
        public static let pillHeight = 36.0
        public static let dotSize = 6.0
    }

    public enum Header {
        public static let avatar = 38.0
    }

    public enum BottomBar {
        public static let height = 48.0
    }

    public enum Avatar {
        public static let row = 46.0
    }
}

/// A text style: size in points, weight as a CSS number, and the extras.
public struct TextStyle: Equatable, Sendable {
    public var size: Double
    public var weight: Int
    public var tracking: Double = 0
    public var lineHeightMultiple: Double?
    public var tabularDigits = false
}

/// The system font throughout (decision 006). Sizes are the design's.
public enum Typography {
    public static let largeTitle = TextStyle(size: 30, weight: 700, tracking: -0.8)
    public static let heroName = TextStyle(size: 26, weight: 700)
    public static let rowName = TextStyle(size: 17, weight: 650)
    public static let preview = TextStyle(size: 15, weight: 400, lineHeightMultiple: 1.35)
    public static let timestamp = TextStyle(size: 12.5, weight: 400, tabularDigits: true)
    public static let timestampUnread = TextStyle(size: 12.5, weight: 600, tabularDigits: true)
    public static let bubbleText = TextStyle(size: 15.5, weight: 400)
    public static let bubbleTime = TextStyle(size: 10.5, weight: 600)
    public static let briefTitle = TextStyle(size: 15.5, weight: 600)
    public static let briefBody = TextStyle(size: 14.5, weight: 400, lineHeightMultiple: 1.4)
    public static let sectionHeader = TextStyle(size: 13, weight: 600)
    public static let footnote = TextStyle(size: 13, weight: 400)
    /// The preview line is cut after this many lines.
    public static let previewLines = 2
}
