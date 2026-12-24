// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// AVCaptureSession is not marked Sendable, and it has to be started and stopped off the main thread.
@preconcurrency import AVFoundation
import CoreImage
import FlimKit
import SwiftUI

/// A code the camera read: its text, and its raw bytes when it holds bytes (Signal's safety number code).
struct ScannedCode {
    let text: String?
    let bytes: Data?
}

/// Scans a QR code. The camera is asked for only when a screen needs it:
/// the pairing code of flim.me/link (decision 008) and a safety number (decision 015).
struct PairingScanner: View {
    let found: (String) -> Void
    let denied: () -> Void

    var body: some View {
        QRScanner(found: { code in if let text = code.text { found(text) } }, denied: denied)
    }
}

struct QRScanner: UIViewControllerRepresentable {
    let found: (ScannedCode) -> Void
    let denied: () -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(found: found, denied: denied)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {}

    final class ScannerController: UIViewController, @preconcurrency AVCaptureMetadataOutputObjectsDelegate {
        private let session = AVCaptureSession()
        private let found: (ScannedCode) -> Void
        private let denied: () -> Void
        private var reported = false

        init(found: @escaping (ScannedCode) -> Void, denied: @escaping () -> Void) {
            self.found = found
            self.denied = denied
            super.init(nibName: nil, bundle: nil)
        }

        required init?(coder: NSCoder) { nil }

        override func viewDidLoad() {
            super.viewDidLoad()
            Task { @MainActor in
                guard await AVCaptureDevice.requestAccess(for: .video) else { return denied() }
                start()
            }
        }

        private func start() {
            guard let device = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: device),
                session.canAddInput(input)
            else { return denied() }
            session.addInput(input)
            let output = AVCaptureMetadataOutput()
            guard session.canAddOutput(output) else { return denied() }
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: .main)
            output.metadataObjectTypes = [.qr]
            let preview = AVCaptureVideoPreviewLayer(session: session)
            preview.videoGravity = .resizeAspectFill
            preview.frame = view.bounds
            view.layer.addSublayer(preview)
            let session = session
            Task.detached { session.startRunning() }
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            view.layer.sublayers?.forEach { $0.frame = view.bounds }
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            let session = session
            Task.detached { session.stopRunning() }
        }

        func metadataOutput(
            _ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection
        ) {
            guard !reported, let object = objects.first as? AVMetadataMachineReadableCodeObject else { return }
            reported = true
            var bytes: Data?
            if let descriptor = object.descriptor as? CIQRCodeDescriptor {
                bytes = QRPayload.byteModeData(payload: descriptor.errorCorrectedPayload, version: descriptor.symbolVersion)
            }
            found(ScannedCode(text: object.stringValue, bytes: bytes))
        }
    }
}
