// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Where glass sits: on the normal canvas, or over photos and video.
enum GlassSurface {
    case canvas
    case media
}

/// Glass for secondary controls, search fields, the strip pill, banners and the
/// bottom bar. With Reduce Transparency or Increase Contrast it is an opaque
/// surface with a visible border (decision 006).
struct GlassBackground<S: InsettableShape>: ViewModifier {
    let shape: S
    let surface: GlassSurface
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorSchemeContrast) private var contrast

    private var glass: FlimKit.Glass { surface == .media ? palette.mediaGlass : palette.glass }
    private var opaque: Bool { reduceTransparency || contrast == .increased }

    func body(content: Content) -> some View {
        if opaque {
            content
                .background(Color(glass.opaqueFill), in: shape)
                .overlay { shape.strokeBorder(Color(glass.opaqueBorder), lineWidth: 1) }
        } else {
            content
                .glassEffect(.regular, in: shape)
                .overlay { shape.strokeBorder(Color(glass.border), lineWidth: 1) }
        }
    }
}

extension View {
    func glass<S: InsettableShape>(in shape: S, on surface: GlassSurface = .canvas) -> some View {
        modifier(GlassBackground(shape: shape, surface: surface))
    }
}
