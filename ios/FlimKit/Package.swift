// swift-tools-version: 6.0
// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import PackageDescription

// In the container the tests link the core as a shared library from
// `FLIM_CORE_LIB_DIR`. In the app the core comes from the xcframework.
let coreLibrary: [LinkerSetting] =
    ProcessInfo.processInfo.environment["FLIM_CORE_LIB_DIR"].map {
        [.unsafeFlags(["-L\($0)", "-lflim_core", "-Xlinker", "-rpath", "-Xlinker", $0])]
    } ?? []

let package = Package(
    name: "FlimKit",
    platforms: [.iOS("26.0"), .macOS("26.0")],
    products: [
        .library(name: "FlimKit", targets: ["FlimKit"]),
        .library(name: "FlimCoreBindings", targets: ["FlimCoreBindings"]),
    ],
    targets: [
        .target(name: "flim_coreFFI"),
        // Made by UniFFI, so it is built in Swift 5 mode.
        .target(
            name: "FlimCoreBindings", dependencies: ["flim_coreFFI"],
            swiftSettings: [.swiftLanguageMode(.v5)], linkerSettings: coreLibrary),
        .target(name: "FlimKit", dependencies: ["FlimCoreBindings"]),
        .testTarget(name: "FlimKitTests", dependencies: ["FlimKit"]),
    ])
