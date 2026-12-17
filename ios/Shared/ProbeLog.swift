// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

@preconcurrency import Darwin
import Foundation

/// Measurements for the checks of decisions 002 and 022: numbers only, never
/// anything about a message.
enum ProbeLog {
    private static func file() throws -> URL {
        try SharedCore.directory().appending(path: "probe.log")
    }

    /// The process's highest physical footprint so far, which is what iOS limits.
    static func peakMegabytes() -> Double {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        guard result == KERN_SUCCESS else { return 0 }
        return Double(info.ledger_phys_footprint_peak) / 1_048_576
    }

    static func add(_ line: String) {
        let entry = "\(Date().formatted(.iso8601)) \(line)\n"
        guard let url = try? file() else { return }
        let old = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        try? Data((old + entry).suffix(8000).utf8).write(to: url, options: .atomic)
    }

    static func read() -> String {
        guard let url = try? file() else { return "" }
        return (try? String(contentsOf: url, encoding: .utf8)) ?? ""
    }
}
