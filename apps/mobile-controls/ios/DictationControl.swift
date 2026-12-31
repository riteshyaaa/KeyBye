import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Only the visible companion owns capture. Supply peak amplitudes from its
/// input tap, in chronological order. No background session or audio file.
@available(iOS 16.0, *)
struct DictationControl: View {
    enum Phase {
        case idle, opening, listening(Date, [Float]), transcribing
        case ready(String), failure(String)
    }

    let phase: Phase
    let start: () -> Void
    let stop: () -> Void
    let cancel: () -> Void
    let clear: () -> Void
    @Environment(\.scenePhase) private var scene

    private let ink = Color(red: 0.067, green: 0.161, blue: 0.145)
    private let mint = Color(red: 0.635, green: 0.949, blue: 0.769)

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if case let .ready(text) = phase {
                Text(text).textSelection(.enabled)
            }
            if case let .failure(action) = phase {
                Text(action).accessibilityLabel("Dictation failed. " + action)
            }
            HStack(spacing: 12) {
                switch phase {
                case .idle, .failure:
                    Button(action: start) { Label("Dictate", systemImage: "mic.fill") }
                case .opening:
                    ProgressView()
                    Button("Cancel", action: cancel)
                case let .listening(begin, peaks):
                    Text(begin, style: .timer).monospacedDigit().fixedSize()
                    HStack(spacing: 3) {
                        ForEach(Array(peaks.suffix(15).enumerated()), id: \.offset) { _, peak in
                            Capsule()
                                .frame(width: 3, height: 3 + 22 * height(peak))
                        }
                    }
                    .foregroundStyle(mint)
                    .accessibilityHidden(true)
                    Button(action: stop) { Label("Stop", systemImage: "stop.fill") }
                case .transcribing:
                    ProgressView()
                    Text("Transcribing")
                case let .ready(text):
                    Button("Copy for 2 min") {
                        UIPasteboard.general.setItems(
                            [[UTType.plainText.identifier: text]],
                            options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(120)]
                        )
                    }
                    Button("Clear", action: clear)
                }
            }
            .padding(.horizontal, 18)
            .frame(minHeight: 54)
            .background(ink, in: Capsule())
            .foregroundStyle(.white)
            .tint(mint)
        }
        .onChange(of: scene) { value in
            if value != .active { endCapture() }
        }
        .onDisappear(perform: endCapture)
    }

    private func height(_ peak: Float) -> CGFloat {
        peak.isFinite ? CGFloat(max(0, min(1, peak))).squareRoot() : 0
    }

    private func endCapture() {
        switch phase {
        case .opening, .listening: cancel()
        default: break
        }
    }
}
