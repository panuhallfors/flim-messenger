#!/usr/bin/env swift
// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// Sends one doorbell-like push, for checking the notification extension before
// the relay exists (decision 022). Reads your APNs key; run it yourself.
//
//   swift send-push.swift KEY.p8 KEY_ID TEAM_ID DEVICE_TOKEN [--sandbox]
//
// --sandbox for a build run from Xcode, without it for an ad hoc build.

import CryptoKit
import Foundation

let arguments = CommandLine.arguments.dropFirst().filter { $0 != "--sandbox" }
guard arguments.count == 4 else {
    print("usage: send-push.swift KEY.p8 KEY_ID TEAM_ID DEVICE_TOKEN [--sandbox]")
    exit(2)
}
let (keyPath, keyID, teamID, device) = (arguments[1], arguments[2], arguments[3], arguments[4])

func base64URL(_ data: Data) -> String {
    data.base64EncodedString()
        .replacingOccurrences(of: "+", with: "-")
        .replacingOccurrences(of: "/", with: "_")
        .replacingOccurrences(of: "=", with: "")
}

let key = try P256.Signing.PrivateKey(
    pemRepresentation: String(contentsOfFile: keyPath, encoding: .utf8))
let header = try JSONSerialization.data(withJSONObject: ["alg": "ES256", "kid": keyID])
let claims = try JSONSerialization.data(
    withJSONObject: ["iss": teamID, "iat": Int(Date().timeIntervalSince1970)])
let signed = "\(base64URL(header)).\(base64URL(claims))"
let signature = try key.signature(for: Data(signed.utf8))

let host = CommandLine.arguments.contains("--sandbox") ? "api.sandbox.push.apple.com" : "api.push.apple.com"
var request = URLRequest(url: URL(string: "https://\(host)/3/device/\(device)")!)
request.httpMethod = "POST"
request.setValue("bearer \(signed).\(base64URL(signature.rawRepresentation))", forHTTPHeaderField: "authorization")
request.setValue("me.flim", forHTTPHeaderField: "apns-topic")
request.setValue("alert", forHTTPHeaderField: "apns-push-type")
request.setValue("10", forHTTPHeaderField: "apns-priority")
request.httpBody = Data(#"{"aps":{"alert":{"title":"Flim","body":"New message"},"mutable-content":1}}"#.utf8)

let (body, response) = try await URLSession.shared.data(for: request)
print((response as? HTTPURLResponse)?.statusCode ?? 0, String(decoding: body, as: UTF8.self))
