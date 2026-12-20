// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Rows of the chat list report where they are, so a chat can grow out of its
/// row and return to it (decision 011).
struct RowFramesKey: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]

    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { _, new in new }
    }
}

extension View {
    func reportsRowFrame(chatID: String) -> some View {
        background {
            GeometryReader { proxy in
                Color.clear.preference(key: RowFramesKey.self, value: [chatID: proxy.frame(in: .global)])
            }
        }
    }
}

/// The popup that holds an open chat, with the strip under it. One progress
/// value, from 0 (the row) to 1 (open), drives the frame, the content and the
/// strip, with a spring that can be interrupted at any moment (decision 011).
struct ChatPopup<Content: View>: View {
    let origin: Origin
    let otherChatsUnread: Bool
    let keyboardUp: Bool
    let close: () -> Void
    @ViewBuilder var content: Content

    @State private var progress = 0.0
    @State private var closing = false
    @State private var hint = StripHint()
    @State private var emphasised = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize

    private var crossfade: Bool { ChatTransition.usesCrossfade(reduceMotion: reduceMotion, smooth: true) }

    var body: some View {
        GeometryReader { proxy in
            let screen = Frame(x: 0, y: 0, width: proxy.size.width, height: proxy.size.height)
            let stripHeight = StripContent.height(keyboardUp: keyboardUp, textScale: 1)
            let moving = ChatTransition.frame(progress: progress, origin: origin, screen: screen)
            ZStack(alignment: .topLeading) {
                Color(palette.stripSurface).ignoresSafeArea().opacity(progress)
                VStack(spacing: 0) {
                    content
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .opacity(crossfade ? 1 : moving.chatContentOpacity)
                        .clipShape(RoundedRectangle(cornerRadius: moving.cornerRadius))
                    strip(height: stripHeight)
                        .opacity(progress)
                }
                .frame(
                    width: crossfade ? screen.width : moving.frame.width,
                    height: crossfade ? screen.height : moving.frame.height, alignment: .top
                )
                .offset(x: crossfade ? 0 : moving.frame.x, y: crossfade ? 0 : moving.frame.y)
                .opacity(crossfade ? progress : moving.opacity)
                edgeSwipe(screenWidth: screen.width)
            }
        }
        .onAppear {
            animate(to: 1, duration: ChatTransition.openDuration)
            if hint.take() { emphasised = true }
        }
        .accessibilityAction(.escape) { dismiss() }
    }

    private func strip(height: Double) -> some View {
        Button(action: dismiss) {
            HStack(spacing: 8) {
                Image(systemName: "chevron.up").font(.system(size: 14, weight: .semibold))
                if StripContent.make(otherChatsUnread: otherChatsUnread, largestTextSize: typeSize >= .accessibility3).showsName {
                    Text("chat.stripLabel").font(.system(size: 15, weight: emphasised ? .bold : .semibold))
                }
                if otherChatsUnread {
                    Circle().fill(Color(palette.unreadStrong)).frame(width: Metrics.Strip.dotSize, height: Metrics.Strip.dotSize)
                }
            }
            .foregroundStyle(Color(palette.icon))
            .padding(.horizontal, 16)
            .frame(height: Metrics.Strip.pillHeight)
            .glass(in: Capsule())
            .frame(maxWidth: .infinity, minHeight: height)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("chat.backToChats")
        .simultaneousGesture(
            DragGesture(minimumDistance: 8)
                .onChanged { drag in
                    guard !closing else { return }
                    progress = 1 - ChatTransition.closingProgress(translation: -drag.translation.height)
                }
                .onEnded { drag in
                    let velocity = -drag.velocity.height
                    if ChatTransition.shouldClose(translation: -drag.translation.height, velocity: velocity) {
                        dismiss()
                    } else {
                        animate(to: 1, duration: ChatTransition.openDuration)
                    }
                })
    }

    /// The edge swipe back is ours, and only starts at the edge of the screen.
    private func edgeSwipe(screenWidth: Double) -> some View {
        HStack {
            edgeStrip(fromLeading: true, screenWidth: screenWidth)
            Spacer()
            edgeStrip(fromLeading: false, screenWidth: screenWidth)
        }
        .allowsHitTesting(progress > 0.5)
    }

    private func edgeStrip(fromLeading: Bool, screenWidth: Double) -> some View {
        Color.clear
            .frame(width: EdgeSwipe.edgeWidth)
            .contentShape(Rectangle())
            .highPriorityGesture(
                DragGesture(minimumDistance: 6, coordinateSpace: .global)
                    .onChanged { drag in
                        guard !closing else { return }
                        let inward = fromLeading ? drag.translation.width : -drag.translation.width
                        progress = 1 - min(max(inward / screenWidth, 0), 1)
                    }
                    .onEnded { drag in
                        let inward = fromLeading ? drag.translation.width : -drag.translation.width
                        let speed = fromLeading ? drag.velocity.width : -drag.velocity.width
                        if inward > screenWidth / 2 || speed > 600 { dismiss() } else { animate(to: 1, duration: ChatTransition.openDuration) }
                    })
    }

    private func dismiss() {
        guard !closing else { return }
        closing = true
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        animate(to: 0, duration: ChatTransition.closeDuration)
        Task {
            try? await Task.sleep(for: .seconds(ChatTransition.closeDuration + 0.05))
            close()
        }
    }

    private func animate(to value: Double, duration: Double) {
        withAnimation(reduceMotion ? .easeInOut(duration: duration) : .spring(duration: duration, bounce: 0.05)) {
            progress = value
        }
    }
}
