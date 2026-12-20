// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// In place of the composer, a message request asks what to do (board S16).
struct RequestBar: View {
    let model: TrustModel
    let close: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 12) {
            Text("request.explanation").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center)
            HStack(spacing: 10) {
                Button("request.block") { Task { await model.block() } }.buttonStyle(.bordered).tint(Color(palette.critical))
                Button("common.delete") { Task { await model.deleteRequest(); if model.finished { close() } } }.buttonStyle(.bordered).tint(Color(palette.critical))
                PrimaryCapsuleButton(title: "request.accept") { Task { await model.accept() } }
            }
        }
        .padding(16)
    }
}

/// A blocked person or group: "You blocked this person" and Unblock, after asking.
struct BlockedBar: View {
    let model: TrustModel
    let isGroup: Bool
    @State private var asking = false
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 10) {
            Text(isGroup ? "blocked.group" : "blocked.person").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
            PrimaryCapsuleButton(title: "blocked.unblock") { asking = true }
        }
        .padding(16)
        .confirmationDialog(isGroup ? "blocked.unblockGroup.message" : "blocked.unblockPerson.message", isPresented: $asking, titleVisibility: .visible) {
            Button("blocked.unblock") { Task { await model.unblock() } }
            Button("common.cancel", role: .cancel) {}
        }
    }
}

/// The safety number (board S42): a code to scan and sixty digits.
struct SafetyNumberScreen: View {
    let model: SafetyNumberModel
    @State private var scanning = false
    @State private var scanDenied = false
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "safety.title", close: { dismiss() })
            ScrollView {
                VStack(spacing: 18) {
                    if model.unavailable {
                        Text("safety.unavailable").foregroundStyle(Color(palette.textSecondary)).padding(30)
                    } else {
                        if let code = model.code, let image = QRCodeView.image(for: code) {
                            Image(uiImage: image).interpolation(.none).resizable().scaledToFit().frame(width: 220, height: 220)
                                .padding(14).background(Color.white, in: RoundedRectangle(cornerRadius: 20))
                                .accessibilityLabel("safety.qrLabel")
                        }
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: 3), spacing: 8) {
                            ForEach(Array(model.digits.enumerated()), id: \.offset) { _, group in
                                Text(group).font(.system(size: 17, weight: .medium, design: .monospaced))
                            }
                        }
                        .padding(.horizontal, 30)
                        if let comparison = model.comparison {
                            Label(comparison == .match ? "safety.match" : "safety.mismatch", systemImage: comparison == .match ? "checkmark.seal" : "exclamationmark.triangle")
                                .foregroundStyle(Color(comparison == .match ? palette.success : palette.critical)).font(.system(size: 15.5, weight: .semibold))
                        }
                        if scanDenied { Text("link.pair.cameraDenied").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
                        PrimaryCapsuleButton(title: "safety.scan", systemImage: "qrcode.viewfinder") { scanning = true }
                        Toggle("safety.verified", isOn: Binding(get: { model.verified }, set: { value in Task { await model.setVerified(value) } }))
                            .tint(Color(palette.controlAccent)).padding(.horizontal, 30)
                    }
                }
                .padding(.top, 20)
            }
        }
        .background(Color(palette.sheetCanvas))
        .task { await model.load() }
        .fullScreenCover(isPresented: $scanning) {
            ZStack(alignment: .topTrailing) {
                QRScanner(
                    found: { code in
                        scanning = false
                        if let bytes = code.bytes { Task { await model.compare(scanned: bytes) } }
                    },
                    denied: { scanning = false; scanDenied = true }
                ).ignoresSafeArea()
                GlassCircleButton(systemImage: "xmark", label: "common.close", surface: .media) { scanning = false }.padding(20)
            }
        }
    }
}

/// Settings › Privacy › Blocked.
struct BlockedListScreen: View {
    let model: BlockedListModel
    @Environment(\.palette) private var palette

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if model.isEmpty {
                    Text("blocked.empty").foregroundStyle(Color(palette.textSecondary)).frame(maxWidth: .infinity).padding(40)
                } else {
                    Text("blocked.count \(model.people.count) \(model.groups.count)").font(.flim(Typography.footnote))
                        .foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                    Card {
                        ForEach(Array((model.people + model.groups).enumerated()), id: \.element.id) { index, entry in
                            if index > 0 { RowDivider() }
                            HStack(spacing: 13) {
                                AvatarView(content: entry.isGroup ? .group : .initials(entry.name.initials))
                                Text(Words.name(entry.name)).font(.flim(Typography.rowName))
                                Spacer()
                                if entry.chatID != nil { Button("blocked.unblock") { Task { await model.unblock(entry) } }.font(.system(size: 15, weight: .semibold)) }
                            }
                            .padding(12)
                        }
                    }
                }
            }
            .padding(.top, 16)
        }
        .background(Canvas())
        .navigationTitle("blocked.title")
        .task { await model.load() }
    }
}
