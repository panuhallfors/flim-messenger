// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The rainbow line under large titles and chat headers.
struct RainbowLine: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Capsule()
            .fill(LinearGradient(palette.line))
            .frame(height: palette.line.width)
            .padding(.horizontal, Metrics.screenMargin)
            .accessibilityHidden(true)
    }
}

/// The rainbow outline of a selected pill or segment, and of your own bubbles.
struct RainbowOutline<S: InsettableShape>: ViewModifier {
    let shape: S
    let rainbow: KeyPath<Palette, Rainbow>
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        content.overlay {
            shape.strokeBorder(LinearGradient(palette[keyPath: rainbow]), lineWidth: palette[keyPath: rainbow].width)
        }
    }
}

extension View {
    func rainbowOutline<S: InsettableShape>(
        _ shape: S, _ rainbow: KeyPath<Palette, Rainbow> = \.selectionOutline
    ) -> some View {
        modifier(RainbowOutline(shape: shape, rainbow: rainbow))
    }
}

/// The page: the canvas with its top tint, which fades out by 38 % of the height.
struct Canvas: View {
    @Environment(\.palette) private var palette

    var body: some View {
        GeometryReader { proxy in
            ZStack(alignment: .top) {
                Color(palette.canvas)
                LinearGradient(
                    colors: [Color(palette.canvasTint), Color(palette.canvasTint).opacity(0)],
                    startPoint: .top, endPoint: .bottom
                )
                .frame(height: proxy.size.height * 0.38)
            }
        }
        .ignoresSafeArea()
    }
}

/// A rounded, inset grouped card with dividers between its rows.
struct Card<Content: View>: View {
    @ViewBuilder var content: Content
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 0) { content }
            .background(LinearGradient(palette.surface), in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
            .overlay {
                RoundedRectangle(cornerRadius: Metrics.cardRadius).strokeBorder(Color(palette.surfaceBorder), lineWidth: 1)
            }
            .clipShape(RoundedRectangle(cornerRadius: Metrics.cardRadius))
            .shadow(color: Color(palette.surfaceShadow.last?.color ?? palette.surfaceBorder), radius: 12, y: 8)
            .padding(.horizontal, Metrics.screenMargin)
    }
}

/// The divider between rows of a card, inset to the text start.
struct RowDivider: View {
    var inset: Double = Metrics.dividerInset
    @Environment(\.palette) private var palette

    var body: some View {
        Rectangle().fill(Color(palette.divider)).frame(height: 1).padding(.leading, inset)
    }
}

/// A solid primary action: record, send, confirm. Never the accent.
struct PrimaryCircleButton: View {
    let systemImage: String
    let label: LocalizedStringKey
    var size: Double = Metrics.Composer.buttonSize
    let action: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: size * 0.42, weight: .semibold))
                .foregroundStyle(Color(palette.primaryOnFill))
                .frame(width: size, height: size)
                .background(Color(palette.primaryFill), in: Circle())
                .shadow(color: Color(palette.primaryShadow.color), radius: palette.primaryShadow.blur / 2, y: palette.primaryShadow.y)
                .frame(minWidth: Metrics.hitSize(for: size), minHeight: Metrics.hitSize(for: size))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

/// A primary capsule with a word, for sheets and calls to action.
struct PrimaryCapsuleButton: View {
    let title: LocalizedStringKey
    var systemImage: String?
    let action: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if let systemImage { Image(systemName: systemImage) }
                Text(title).font(.system(size: 16, weight: .semibold))
            }
            .foregroundStyle(Color(palette.primaryOnFill))
            .padding(.horizontal, 20)
            .frame(minHeight: Metrics.minimumTouchTarget)
            .background(Color(palette.primaryFill), in: Capsule())
        }
        .buttonStyle(.plain)
    }
}

/// A secondary round button in glass.
struct GlassCircleButton: View {
    let systemImage: String
    let label: LocalizedStringKey
    var size: Double = Metrics.Composer.buttonSize
    var surface: GlassSurface = .canvas
    let action: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: size * 0.42, weight: .regular))
                .foregroundStyle(Color(palette.icon))
                .frame(width: size, height: size)
                .glass(in: Circle(), on: surface)
                .frame(minWidth: Metrics.hitSize(for: size), minHeight: Metrics.hitSize(for: size))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}

/// A filter pill. The selected one has the rainbow outline and no fill.
struct FilterPill: View {
    let title: LocalizedStringKey
    let selected: Bool
    let action: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.system(size: 13.5, weight: .medium))
                .foregroundStyle(Color(palette.textBrief))
                .padding(.horizontal, 14)
                .padding(.vertical, 7)
                .background(Color(palette.glass.fill), in: Capsule())
                .overlay { Capsule().strokeBorder(Color(palette.surfaceBorder), lineWidth: 1) }
                .overlay { if selected { Capsule().strokeBorder(LinearGradient(palette.selectionOutline), lineWidth: palette.selectionOutline.width) } }
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A neutral avatar: a photo when there is one, otherwise initials or a group mark.
struct AvatarView: View {
    enum Content {
        case initials(String)
        case group
        case image(Image)
    }

    let content: Content
    var size: Double = Metrics.Avatar.row
    @Environment(\.palette) private var palette

    var body: some View {
        ZStack {
            switch content {
            case .image(let image):
                image.resizable().scaledToFill()
            case .initials(let text):
                Color(palette.avatarBackground)
                Text(text).font(.system(size: size * 0.41, weight: .semibold)).foregroundStyle(Color(palette.avatarForeground))
            case .group:
                Color(palette.avatarBackground)
                Image(systemName: "person.2").font(.system(size: size * 0.46)).foregroundStyle(Color(palette.avatarForeground))
            }
        }
        .frame(width: size, height: size)
        .clipShape(Circle())
        .accessibilityHidden(true)
    }
}

/// The unread mark: a count, or a dot when only "unread" is known.
struct UnreadMark: View {
    let count: Int?
    @Environment(\.palette) private var palette

    var body: some View {
        if let count, count > 0 {
            Text(count, format: .number)
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(Color(palette.canvas))
                .padding(.horizontal, 6)
                .frame(minWidth: 20, minHeight: 20)
                .background(Color(palette.unreadStrong), in: Capsule())
                .accessibilityLabel(Text("chats.unreadCount \(count)"))
        } else {
            Circle().fill(Color(palette.unreadStrong)).frame(width: 8, height: 8).accessibilityLabel(Text("chats.unread"))
        }
    }
}

/// The header of a sheet: glass ✕ on the left, primary ✓ or a word on the right.
struct SheetHeader: View {
    let title: LocalizedStringKey
    let close: () -> Void
    var confirm: (() -> Void)?
    var confirmEnabled = true

    var body: some View {
        HStack {
            GlassCircleButton(systemImage: "xmark", label: "common.close", action: close)
            Spacer()
            Text(title).font(.system(size: 17, weight: .semibold))
            Spacer()
            if let confirm {
                PrimaryCircleButton(systemImage: "checkmark", label: "common.done", action: confirm)
                    .opacity(confirmEnabled ? 1 : 0.4)
                    .disabled(!confirmEnabled)
            } else {
                Color.clear.frame(width: Metrics.Composer.buttonSize, height: Metrics.Composer.buttonSize)
            }
        }
        .padding(.horizontal, Metrics.screenMargin)
        .padding(.top, 16)
    }
}
