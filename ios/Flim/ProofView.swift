// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import CoreImage.CIFilterBuiltins
import SwiftUI

struct ProofView: View {
    @Bindable var model: ProofModel
    @State private var reply = ""
    @AppStorage("helperAddress") private var helperAddress = ""
    @State private var pairingCode = ""
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        List {
            if let failure = model.failure {
                Text(failure).foregroundStyle(.red)
            }
            if model.isLinked {
                linked
            } else if let url = model.linkingURL {
                if model.codeIsForAnotherScreen {
                    Section("proof.carry") {
                        Text(url).font(.caption.monospaced()).textSelection(.enabled)
                        Button("proof.copy") { UIPasteboard.general.string = url }
                    }
                } else {
                    Section("proof.scan") {
                        QRCode(text: url)
                    }
                }
            } else {
                Button("proof.link") { Task { await model.link() } }
                Section("proof.helper") {
                    TextField("proof.helperAddress", text: $helperAddress)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    TextField("proof.pairingCode", text: $pairingCode)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    Button("proof.linkHelper") {
                        Task { await model.linkThroughHelper(helperAddress, pairingCode: pairingCode) }
                    }
                    .disabled(helperAddress.isEmpty || pairingCode.isEmpty)
                }
            }
            Section("proof.log") {
                Text(model.log).font(.caption.monospaced()).textSelection(.enabled)
            }
            if let token = model.pushToken {
                Section("proof.pushToken") {
                    Text(token).font(.caption.monospaced()).textSelection(.enabled)
                }
            }
        }
        .disabled(model.isBusy && model.linkingURL == nil)
        .overlay {
            if model.isBusy && model.linkingURL == nil {
                ProgressView()
            }
        }
        .task(id: scenePhase) {
            if scenePhase == .active {
                await model.reload()
            }
        }
    }

    @ViewBuilder private var linked: some View {
        Button("proof.fetch") { Task { await model.fetch() } }
        if let newest = model.messages.first {
            HStack {
                TextField("proof.reply", text: $reply)
                Button("proof.send") {
                    let text = reply
                    reply = ""
                    Task { await model.send(text, to: newest.chatId) }
                }
                .disabled(reply.isEmpty)
            }
        }
        Section("proof.messages") {
            ForEach(model.messages, id: \.self) { message in
                VStack(alignment: .leading) {
                    Text(verbatim: String(message.sender.prefix(8))).font(.caption)
                    Text(verbatim: message.body)
                }
            }
        }
        Button("proof.unlink", role: .destructive) { Task { await model.unlink() } }
    }
}

private struct QRCode: View {
    let text: String

    var body: some View {
        if let image {
            Image(decorative: image, scale: 1)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .padding()
                .background(.white)
        }
    }

    private var image: CGImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        guard let output = filter.outputImage else { return nil }
        return CIContext().createCGImage(output, from: output.extent)
    }
}
