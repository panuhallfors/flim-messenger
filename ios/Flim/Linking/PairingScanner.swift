// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import SwiftUI

/// Scans the pairing code that flim.me/link shows. The camera is asked for
/// only on this path (decision 008).
struct PairingScanner: UIViewControllerRepresentable {
    let found: (String) -> Void
    let denied: () -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(found: found, denied: denied)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {}

    final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
        private let session = AVCaptureSession()
        private let found: (String) -> Void
        private let denied: () -> Void
        private var reported = false

        init(found: @escaping (String) -> Void, denied: @escaping () -> Void) {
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
            guard !reported, let text = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
            reported = true
            found(text)
        }
    }
}
