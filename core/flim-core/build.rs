// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

fn main() {
    let platform = std::env::var("CARGO_CFG_TARGET_OS").expect("set by cargo");
    println!("cargo:rustc-env=FLIM_PLATFORM={platform}");
}
