# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

output "namespace" {
  value = kubernetes_namespace_v1.this.metadata[0].name
}

output "node_port" {
  value = var.node_port
}
