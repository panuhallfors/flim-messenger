// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// A fill that changes a little from top to bottom (decision 006: at most 2 %).
public struct Fill: Equatable, Sendable {
    public var top: RGBA
    public var bottom: RGBA

    public init(top: RGBA, bottom: RGBA) {
        self.top = top
        self.bottom = bottom
    }

    public init(_ solid: RGBA) {
        self.init(top: solid, bottom: solid)
    }
}

/// A shadow: `0 y blur colour`.
public struct Shadow: Equatable, Sendable {
    public var y: Double
    public var blur: Double
    public var color: RGBA

    public init(y: Double, blur: Double, color: RGBA) {
        self.y = y
        self.blur = blur
        self.color = color
    }
}

/// A line of colour stops, left to right, at an angle in degrees (CSS: 90 is left to right).
public struct Rainbow: Equatable, Sendable {
    public var angle: Double
    public var stops: [RGBA]
    /// The line's or outline's thickness in points.
    public var width: Double

    public init(angle: Double, stops: [RGBA], width: Double) {
        self.angle = angle
        self.stops = stops
        self.width = width
    }
}

/// Glass, the translucent look of secondary controls.
public struct Glass: Equatable, Sendable {
    public var fill: RGBA
    public var border: RGBA
    public var highlight: RGBA
    /// With Reduce Transparency or Increase Contrast: opaque, with a visible border.
    public var opaqueFill: RGBA
    public var opaqueBorder: RGBA

    public init(fill: RGBA, border: RGBA, highlight: RGBA, opaqueFill: RGBA, opaqueBorder: RGBA) {
        self.fill = fill
        self.border = border
        self.highlight = highlight
        self.opaqueFill = opaqueFill
        self.opaqueBorder = opaqueBorder
    }
}

/// Every colour of decision 006, for one appearance. Names follow the table
/// there. The app turns each into a SwiftUI colour; nothing else holds a colour.
public struct Palette: Equatable, Sendable {
    public var canvas: RGBA
    public var canvasTint: RGBA
    public var surface: Fill
    public var surfaceBorder: RGBA
    public var bubbleBorder: RGBA
    public var surfaceShadow: [Shadow]
    public var divider: RGBA
    public var textPrimary: RGBA
    public var textSecondary: RGBA
    public var textTimestamp: RGBA
    public var textBrief: RGBA
    public var unreadStrong: RGBA
    public var unreadSoft: RGBA
    public var icon: RGBA
    public var avatarBackground: RGBA
    public var avatarForeground: RGBA
    public var accent: RGBA
    public var accentDraft: RGBA
    public var stripSurface: RGBA
    public var primaryFill: RGBA
    public var primaryOnFill: RGBA
    public var primaryShadow: Shadow
    public var controlAccent: RGBA
    public var controlOff: RGBA
    public var controlTrack: RGBA
    public var knob: RGBA
    public var knobShadow: Shadow
    public var sheetCanvas: RGBA
    public var sheetDim: RGBA
    public var waveformPlayed: RGBA
    public var waveformUnplayed: RGBA
    public var playerButton: RGBA
    public var link: RGBA
    public var critical: RGBA
    public var success: RGBA
    public var senderNames: [RGBA]
    /// Fill of your own bubbles.
    public var ownBubble: Fill
    public var ownOutline: Rainbow
    public var line: Rainbow
    public var selectionOutline: Rainbow
    public var glass: Glass
    /// Glass over photos and video.
    public var mediaGlass: Glass
    /// Chat header: near-opaque bar.
    public var headerBar: RGBA

    public static let light = Palette(
        canvas: RGBA(hex: 0xF7F7F9),
        canvasTint: RGBA(lightness: 0.962, chroma: 0.014, hue: 292),
        surface: Fill(top: RGBA(hex: 0xFFFFFF), bottom: RGBA(hex: 0xFCFCFE)),
        surfaceBorder: RGBA(red255: 16, 17, 20, alpha: 0.05),
        bubbleBorder: RGBA(red255: 16, 17, 20, alpha: 0.08),
        surfaceShadow: [
            Shadow(y: 1, blur: 2, color: RGBA(red255: 16, 17, 20, alpha: 0.04)),
            Shadow(y: 8, blur: 24, color: RGBA(red255: 16, 17, 20, alpha: 0.05)),
        ],
        divider: RGBA(hex: 0xEEEDF2),
        textPrimary: RGBA(hex: 0x101114),
        textSecondary: RGBA(hex: 0x6C6F7B),
        textTimestamp: RGBA(hex: 0x6E7180),
        textBrief: RGBA(hex: 0x3D3F4B),
        unreadStrong: RGBA(hex: 0x3F4150),
        unreadSoft: RGBA(hex: 0xB4B6C0),
        icon: RGBA(hex: 0x26272E),
        avatarBackground: RGBA(hex: 0xEEEEF2),
        avatarForeground: RGBA(hex: 0x4C4F5A),
        accent: RGBA(lightness: 0.60, chroma: 0.12, hue: 292),
        accentDraft: RGBA(lightness: 0.46, chroma: 0.13, hue: 292),
        stripSurface: RGBA(hex: 0xE6E6EC),
        primaryFill: RGBA(hex: 0x1F2027),
        primaryOnFill: RGBA(hex: 0xFFFFFF),
        primaryShadow: Shadow(y: 2, blur: 8, color: RGBA(red255: 0, 0, 0, alpha: 0.18)),
        controlAccent: RGBA(lightness: 0.50, chroma: 0.13, hue: 292),
        controlOff: RGBA(hex: 0xE3E3E8),
        controlTrack: RGBA(hex: 0xE6E6EC),
        knob: RGBA(hex: 0xFFFFFF),
        knobShadow: Shadow(y: 2, blur: 5, color: RGBA(red255: 0, 0, 0, alpha: 0.2)),
        sheetCanvas: RGBA(hex: 0xF2F2F5),
        sheetDim: RGBA(hex: 0xC9C9D1),
        waveformPlayed: RGBA(hex: 0x3F4150),
        waveformUnplayed: RGBA(hex: 0xC3C5CE),
        playerButton: RGBA(hex: 0xE6E6EC),
        link: RGBA(hex: 0x2A6FDB),
        critical: RGBA(hex: 0xD1293D),
        success: RGBA(hex: 0x1F9D5A),
        senderNames: [RGBA(hex: 0xB5482A), RGBA(hex: 0x1D7A6B), RGBA(hex: 0x3B5BB5), RGBA(hex: 0x8A5A00)],
        ownBubble: Fill(RGBA(hex: 0xFFFFFF)),
        ownOutline: Rainbow.selection(lift: 0, width: 2),
        line: Rainbow.line(lift: 0),
        selectionOutline: Rainbow.selection(lift: 0, width: 1.5),
        glass: Glass(
            fill: RGBA(red255: 255, 255, 255, alpha: 0.55), border: RGBA(red255: 255, 255, 255, alpha: 0.85),
            highlight: RGBA(red255: 255, 255, 255, alpha: 0.9), opaqueFill: RGBA(hex: 0xFFFFFF),
            opaqueBorder: RGBA(red255: 16, 17, 20, alpha: 0.35)),
        mediaGlass: Palette.photoGlass,
        headerBar: RGBA(red255: 255, 255, 255, alpha: 0.72))

    public static let dark = Palette(
        canvas: RGBA(hex: 0x101116),
        canvasTint: RGBA(lightness: 0.215, chroma: 0.03, hue: 292),
        surface: Fill(top: RGBA(hex: 0x1D1E26), bottom: RGBA(hex: 0x1B1C23)),
        surfaceBorder: RGBA(red255: 255, 255, 255, alpha: 0.07),
        bubbleBorder: RGBA(red255: 255, 255, 255, alpha: 0.10),
        surfaceShadow: [Shadow(y: 8, blur: 24, color: RGBA(red255: 0, 0, 0, alpha: 0.35))],
        divider: RGBA(red255: 255, 255, 255, alpha: 0.07),
        textPrimary: RGBA(hex: 0xF2F2F6),
        textSecondary: RGBA(hex: 0xA3A6B5),
        textTimestamp: RGBA(hex: 0x9093A3),
        textBrief: RGBA(hex: 0xC9CBD6),
        unreadStrong: RGBA(hex: 0xD6D7E0),
        unreadSoft: RGBA(hex: 0x5B5E6B),
        icon: RGBA(hex: 0xE6E7EE),
        avatarBackground: RGBA(hex: 0x272830),
        avatarForeground: RGBA(hex: 0xC9CBD6),
        accent: RGBA(lightness: 0.72, chroma: 0.12, hue: 292),
        accentDraft: RGBA(lightness: 0.78, chroma: 0.11, hue: 292),
        stripSurface: RGBA(hex: 0x060709),
        primaryFill: RGBA(hex: 0xF2F2F6),
        primaryOnFill: RGBA(hex: 0x101116),
        primaryShadow: Shadow(y: 2, blur: 8, color: RGBA(red255: 0, 0, 0, alpha: 0.18)),
        controlAccent: RGBA(lightness: 0.68, chroma: 0.13, hue: 292),
        controlOff: RGBA(hex: 0x3A3B42),
        controlTrack: RGBA(hex: 0x33343C),
        knob: RGBA(hex: 0xFFFFFF),
        knobShadow: Shadow(y: 2, blur: 5, color: RGBA(red255: 0, 0, 0, alpha: 0.2)),
        sheetCanvas: RGBA(hex: 0x131419),
        sheetDim: RGBA(hex: 0x060709),
        waveformPlayed: RGBA(hex: 0xD6D7E0),
        waveformUnplayed: RGBA(hex: 0x4A4C58),
        playerButton: RGBA(hex: 0x2C2D35),
        link: RGBA(hex: 0x7AA7FF),
        critical: RGBA(hex: 0xFF6B78),
        success: RGBA(hex: 0x43CF86),
        senderNames: [RGBA(hex: 0xFF8F70), RGBA(hex: 0x5FD0BD), RGBA(hex: 0x8FA8FF), RGBA(hex: 0xE3B766)],
        ownBubble: Fill(
            top: RGBA(lightness: 0.27, chroma: 0.035, hue: 292), bottom: RGBA(lightness: 0.26, chroma: 0.035, hue: 292)),
        ownOutline: Rainbow(
            angle: 105,
            stops: [
                RGBA(lightness: 0.80, chroma: 0.12, hue: 250), RGBA(lightness: 0.78, chroma: 0.13, hue: 292),
                RGBA(lightness: 0.80, chroma: 0.12, hue: 340), RGBA(lightness: 0.86, chroma: 0.10, hue: 55),
            ], width: 1.8),
        line: Rainbow.line(lift: 0.06),
        selectionOutline: Rainbow.selection(lift: 0.06, width: 1.5),
        glass: Glass(
            fill: RGBA(red255: 255, 255, 255, alpha: 0.08), border: RGBA(red255: 255, 255, 255, alpha: 0.14),
            highlight: RGBA(red255: 255, 255, 255, alpha: 0.10), opaqueFill: RGBA(hex: 0x1D1E26),
            opaqueBorder: RGBA(red255: 255, 255, 255, alpha: 0.45)),
        mediaGlass: Palette.photoGlass,
        headerBar: RGBA(red255: 30, 31, 39, alpha: 0.86))

    private static let photoGlass = Glass(
        fill: RGBA(red255: 255, 255, 255, alpha: 0.14), border: RGBA(red255: 255, 255, 255, alpha: 0.18),
        highlight: RGBA(red255: 255, 255, 255, alpha: 0.18), opaqueFill: RGBA(hex: 0x2C2D35),
        opaqueBorder: RGBA(red255: 255, 255, 255, alpha: 0.6))

    /// The colour for a group member's name, the same for the same person.
    public func senderName(index: Int) -> RGBA {
        senderNames[((index % senderNames.count) + senderNames.count) % senderNames.count]
    }
}

extension Rainbow {
    /// Under large titles and chat headers: 1.5 pt, left to right.
    static func line(lift: Double) -> Rainbow {
        Rainbow(
            angle: 90,
            stops: [
                RGBA(lightness: 0.66 + lift, chroma: 0.11, hue: 265), RGBA(lightness: 0.62 + lift, chroma: 0.13, hue: 295),
                RGBA(lightness: 0.68 + lift, chroma: 0.11, hue: 345),
            ], width: 1.5)
    }

    /// Around selected pills, segments and (light) your own bubbles.
    static func selection(lift: Double, width: Double) -> Rainbow {
        Rainbow(
            angle: 105,
            stops: [
                RGBA(lightness: 0.68 + lift, chroma: 0.11, hue: 250), RGBA(lightness: 0.66 + lift, chroma: 0.12, hue: 292),
                RGBA(lightness: 0.68 + lift, chroma: 0.11, hue: 340), RGBA(lightness: 0.76 + lift, chroma: 0.10, hue: 55),
            ], width: width)
    }
}
