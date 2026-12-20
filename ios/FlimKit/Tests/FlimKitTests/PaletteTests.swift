// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import FlimKit

/// Decision 006: tokens and readability.
@Suite("006 visual language") struct PaletteTests {
    @Test func oklchMatchesTheDesignedColours() {
        // Computed with an independent implementation of the OKLab conversion.
        #expect(RGBA(lightness: 0.962, chroma: 0.014, hue: 292).hex == 0xF2F1FB)
        #expect(RGBA(lightness: 0.215, chroma: 0.03, hue: 292).hex == 0x1A1726)
        #expect(RGBA(lightness: 0.50, chroma: 0.13, hue: 292).hex == 0x6652A6)
        #expect(RGBA(lightness: 1, chroma: 0, hue: 0).hex == 0xFFFFFF)
    }

    /// Relative luminance as WCAG defines it, and the contrast between two opaque colours.
    private func contrast(_ a: RGBA, _ b: RGBA) -> Double {
        func luminance(_ c: RGBA) -> Double {
            func linear(_ v: Double) -> Double { v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4) }
            return 0.2126 * linear(c.red) + 0.7152 * linear(c.green) + 0.0722 * linear(c.blue)
        }
        let (high, low) = (max(luminance(a), luminance(b)), min(luminance(a), luminance(b)))
        return (high + 0.05) / (low + 0.05)
    }

    @Test(arguments: [Palette.light, Palette.dark])
    func bodyAndSmallTextReadWithAtLeast4_5To1(palette: Palette) {
        let backgrounds = [palette.canvas, palette.surface.top, palette.surface.bottom]
        for background in backgrounds {
            for text in [palette.textPrimary, palette.textSecondary, palette.textTimestamp, palette.textBrief] {
                #expect(contrast(text, background) >= 4.5)
            }
        }
        #expect(contrast(palette.primaryOnFill, palette.primaryFill) >= 4.5)
        #expect(contrast(palette.link, palette.surface.top) >= 4.5)
        #expect(contrast(palette.critical, palette.surface.top) >= 4.5)
    }

    @Test(arguments: [Palette.light, Palette.dark])
    func unreadIsStrongerThanRead(palette: Palette) {
        #expect(contrast(palette.unreadStrong, palette.canvas) > contrast(palette.unreadSoft, palette.canvas))
    }

    @Test func primaryActionsAreNeverTheAccent() {
        for palette in [Palette.light, Palette.dark] {
            #expect(palette.primaryFill != palette.controlAccent)
            #expect(palette.primaryFill != palette.accent)
        }
    }

    @Test func ownBubblesDifferFromOthersInBothAppearances() {
        // Light: the rainbow outline is 2 pt; dark: a tint and a brighter outline.
        #expect(Palette.light.ownOutline.width == 2)
        #expect(Palette.dark.ownOutline.width == 1.8)
        #expect(Palette.dark.ownBubble.top != Palette.dark.surface.top)
        #expect(Palette.light.ownOutline.stops.count == 4)
    }

    @Test func darkRainbowIsLighterThanLight() {
        func lightness(_ c: RGBA) -> Double { 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue }
        for (light, dark) in zip(Palette.light.line.stops, Palette.dark.line.stops) {
            #expect(lightness(dark) > lightness(light))
        }
    }

    @Test func groupSenderColoursAreStablePerPerson() {
        let palette = Palette.light
        #expect(palette.senderName(index: 1) == palette.senderName(index: 1 + palette.senderNames.count))
        #expect(palette.senderName(index: -1) == palette.senderNames.last)
    }

    @Test func smallControlsGetAHitAreaOf44() {
        #expect(Metrics.hitSize(for: Metrics.Composer.buttonSize) == 44)
        #expect(Metrics.hitSize(for: Metrics.Strip.pillHeight) == 44)
        #expect(Metrics.hitSize(for: Metrics.BottomBar.height) == 48)
    }
}
