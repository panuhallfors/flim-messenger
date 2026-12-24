// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

extension Color {
    init(_ rgba: RGBA) {
        self.init(.sRGB, red: rgba.red, green: rgba.green, blue: rgba.blue, opacity: rgba.alpha)
    }
}

extension ShapeStyle where Self == Color {
    static func flim(_ rgba: RGBA) -> Color { Color(rgba) }
}

/// The palette of the current appearance, from the environment (decision 006).
private struct PaletteKey: EnvironmentKey {
    static let defaultValue = Palette.light
}

extension EnvironmentValues {
    var palette: Palette {
        get { self[PaletteKey.self] }
        set { self[PaletteKey.self] = newValue }
    }
}

/// Puts the palette that matches the colour scheme into the environment.
struct ThemeModifier: ViewModifier {
    @Environment(\.colorScheme) private var colorScheme

    func body(content: Content) -> some View {
        content.environment(\.palette, colorScheme == .dark ? .dark : .light)
    }
}

extension View {
    func flimTheme() -> some View { modifier(ThemeModifier()) }
}

extension LinearGradient {
    /// CSS angles run clockwise from "up"; 90 is left to right, 105 slightly downward.
    init(_ rainbow: Rainbow) {
        let radians = rainbow.angle * .pi / 180
        let direction = UnitPoint(x: 0.5 + sin(radians) / 2, y: 0.5 - cos(radians) / 2)
        let opposite = UnitPoint(x: 1 - direction.x, y: 1 - direction.y)
        self.init(colors: rainbow.stops.map(Color.init), startPoint: opposite, endPoint: direction)
    }

    init(_ fill: Fill) {
        self.init(colors: [Color(fill.top), Color(fill.bottom)], startPoint: .top, endPoint: .bottom)
    }
}

extension Font {
    /// The design's size, scaled with Dynamic Type relative to the body style.
    static func flim(_ style: FlimKit.TextStyle) -> Font {
        let weight: Font.Weight =
            switch style.weight {
            case ..<450: .regular
            case ..<550: .medium
            case ..<625: .semibold
            case ..<675: .semibold
            default: .bold
            }
        let font = Font.system(size: style.size, weight: weight)
        return style.tabularDigits ? font.monospacedDigit() : font
    }
}
