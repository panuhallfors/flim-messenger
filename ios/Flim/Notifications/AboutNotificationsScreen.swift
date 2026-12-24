// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Told once after linking, before the phone's own permission question (decision 022, board S04b).
struct AboutNotificationsScreen: View {
    let turnOn: () -> Void
    let skip: () -> Void
    @Environment(\.palette) private var palette
    private let textMargin = 24.0
    /// Where a row's text starts: its padding, the icon's disc and the gap.
    private let dividerInset = 64.0

    var body: some View {
        VStack(spacing: 12) {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text("doorbell.title").font(.flim(Typography.largeTitle)).tracking(Typography.largeTitle.tracking)
                        .foregroundStyle(Color(palette.textPrimary)).accessibilityAddTraits(.isHeader)
                        .padding(.horizontal, textMargin)
                    RainbowLine().padding(.horizontal, textMargin - Metrics.screenMargin).padding(.vertical, 16)
                    Text("doorbell.intro").font(.flim(Typography.bubbleText)).foregroundStyle(Color(palette.textSecondary))
                        .padding(.horizontal, textMargin)
                    section(Text("doorbell.arrival")) {
                        point("bolt", "doorbell.flim.title", "doorbell.flim")
                        RowDivider(inset: dividerInset)
                        point("stopwatch", "doorbell.signal.title", "doorbell.signal")
                    }
                    section(Text("doorbell.goodToKnow")) {
                        point("lock", "doorbell.relay.title", "doorbell.relay")
                        RowDivider(inset: dividerInset)
                        point("iphone.gen3", "doorbell.both.title", "doorbell.both")
                    }
                }
                .padding(.vertical, 20)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            VStack(spacing: 12) {
                WideButton(title: "doorbell.turnOn", action: turnOn)
                WideButton(title: "doorbell.notNow", primary: false, action: skip)
            }
            .padding(.horizontal, textMargin).padding(.bottom, 12)
        }
        .background(Canvas())
    }

    private func section<Rows: View>(_ title: Text, @ViewBuilder rows: () -> Rows) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            title.font(.flim(Typography.sectionHeader)).foregroundStyle(Color(palette.textSecondary))
                .accessibilityAddTraits(.isHeader).padding(.horizontal, textMargin)
            Card { rows() }
        }
        .padding(.top, 22)
    }

    private func point(_ image: String, _ title: LocalizedStringKey, _ text: LocalizedStringKey) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: image).font(.system(size: 16)).foregroundStyle(Color(palette.icon))
                .frame(width: 34, height: 34).background(Color(palette.avatarBackground), in: Circle())
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.flim(Typography.briefTitle)).foregroundStyle(Color(palette.textPrimary))
                Text(text).font(.flim(Typography.briefBody)).foregroundStyle(Color(palette.textSecondary))
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 16).padding(.vertical, 13)
        .accessibilityElement(children: .combine)
    }
}
