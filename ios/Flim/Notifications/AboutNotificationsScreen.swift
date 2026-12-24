// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Told once after linking, before the phone's own permission question (decision 022, board S04b).
struct AboutNotificationsScreen: View {
    let turnOn: () -> Void
    let skip: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 20) {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Text("doorbell.title").font(.flim(Typography.largeTitle)).foregroundStyle(Color(palette.textPrimary))
                    point("bolt", "doorbell.flim")
                    point("clock", "doorbell.signal")
                    point("lock", "doorbell.relay")
                    point("iphone.gen3", "doorbell.both")
                }
                .padding(Metrics.screenMargin)
            }
            VStack(spacing: 10) {
                PrimaryCapsuleButton(title: "doorbell.turnOn", action: turnOn)
                Button("doorbell.notNow", action: skip).foregroundStyle(Color(palette.textSecondary)).frame(minHeight: Metrics.minimumTouchTarget)
            }
            .padding(.horizontal, Metrics.screenMargin).padding(.bottom, 12)
        }
        .background(Canvas())
    }

    private func point(_ image: String, _ text: LocalizedStringKey) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: image).frame(width: 28).foregroundStyle(Color(palette.icon))
            Text(text).foregroundStyle(Color(palette.textPrimary)).fixedSize(horizontal: false, vertical: true)
        }
    }
}
