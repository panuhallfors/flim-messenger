// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The record button: pressing starts recording at once (decision 017). It is
/// the primary action, so it is solid and never the accent.
struct RecordButton: View {
    let model: RecordingModel
    @Environment(\.palette) private var palette
    @State private var pressing = false

    var body: some View {
        Image(systemName: "mic")
            .font(.system(size: 18, weight: .semibold))
            .foregroundStyle(Color(palette.primaryOnFill))
            .frame(width: Metrics.Composer.buttonSize, height: Metrics.Composer.buttonSize)
            .background(Color(palette.primaryFill), in: Circle())
            .shadow(color: Color(palette.primaryShadow.color), radius: 4, y: 2)
            .frame(minWidth: Metrics.minimumTouchTarget, minHeight: Metrics.minimumTouchTarget)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        if !pressing {
                            pressing = true
                            UIImpactFeedbackGenerator(style: .light).impactOccurred()
                            Task { await model.press() }
                        }
                        model.dragged(left: -drag.translation.width)
                    }
                    .onEnded { _ in
                        pressing = false
                        Task { await model.release() }
                    })
            .accessibilityLabel("chat.recordVoiceMessage")
            .accessibilityAddTraits(.isButton)
            // Recording works with taps alone for a screen reader.
            .accessibilityAction { Task { await model.press(); await model.release() } }
    }
}

/// What replaces the composer while a voice message is being recorded (boards S21 and S22).
struct RecordingBar: View {
    let model: RecordingModel
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        HStack(spacing: 12) {
            switch model.state {
            case .paused(let clip):
                GlassCircleButton(systemImage: "trash", label: "common.delete") { model.cancel() }
                Text(VoiceTime.text(clip.duration)).font(.system(size: 17, weight: .semibold).monospacedDigit())
                Text("recording.paused").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                Spacer()
                PrimaryCircleButton(systemImage: "paperplane", label: "chat.send") { Task { await model.send() } }
            case .handsFree:
                GlassCircleButton(systemImage: "trash", label: "recording.cancel") { model.cancel() }
                indicator
                Spacer()
                Text("recording.tapToSend").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                PrimaryCircleButton(systemImage: "stop.fill", label: "recording.stopAndSend") { Task { await model.send() } }
            default:
                indicator
                Spacer()
                Label(model.willCancel ? "recording.releaseToCancel" : "recording.slideToCancel", systemImage: "chevron.left")
                    .font(.flim(Typography.footnote)).foregroundStyle(Color(model.willCancel ? palette.critical : palette.textSecondary))
                Spacer()
                RecordButton(model: model).scaleEffect(1.4)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .task(id: model.isRecording) {
            while model.isRecording {
                model.tick()
                try? await Task.sleep(for: .milliseconds(100))
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.willResignActiveNotification)) { _ in model.interrupted() }
        .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.interruptionNotification)) { _ in model.interrupted() }
    }

    private var indicator: some View {
        HStack(spacing: 8) {
            Circle().fill(Color(palette.critical)).frame(width: 10, height: 10)
            Text(VoiceTime.text(model.elapsed)).font(.system(size: 17, weight: .semibold).monospacedDigit())
            WaveformView(bars: Waveform.bars(Array(model.levels.suffix(60)), count: 24), played: 1, animated: !reduceMotion).frame(width: 90, height: 24)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(Text("recording.inProgress \(VoiceTime.text(model.elapsed))"))
    }
}

import AVFoundation

/// The bars of a waveform; the part already played is darker.
struct WaveformView: View {
    let bars: [Float]
    var played: Double
    var animated = true
    @Environment(\.palette) private var palette

    var body: some View {
        GeometryReader { proxy in
            HStack(alignment: .center, spacing: 2) {
                ForEach(Array(bars.enumerated()), id: \.offset) { index, level in
                    Capsule()
                        .fill(Color(Double(index) / Double(max(bars.count, 1)) < played ? palette.waveformPlayed : palette.waveformUnplayed))
                        .frame(width: max((proxy.size.width - 2 * CGFloat(bars.count - 1)) / CGFloat(max(bars.count, 1)), 1), height: max(proxy.size.height * CGFloat(level), 3))
                }
            }
            .frame(maxHeight: .infinity)
        }
    }
}
