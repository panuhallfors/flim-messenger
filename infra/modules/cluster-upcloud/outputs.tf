# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

output "cluster_id" {
  value = upcloud_kubernetes_cluster.this.id
}

output "private_cidr" {
  value = var.private_cidr
}

output "balancer_dns_name" {
  description = "Where each public name points in DNS (a CNAME)."
  value       = [for n in upcloud_loadbalancer.this.networks : n.dns_name if n.type == "public"][0]
}

output "relay_database_host" {
  value = upcloud_managed_database_postgresql.relay.service_host
}

output "relay_database_port" {
  value = upcloud_managed_database_postgresql.relay.service_port
}

output "transcription_database_host" {
  value = upcloud_managed_database_postgresql.transcription.service_host
}

output "transcription_database_port" {
  value = upcloud_managed_database_postgresql.transcription.service_port
}

output "backend_ids" {
  description = "The load balancer's backend of each service, which the workers are added to once they exist."
  value       = { for name, backend in upcloud_loadbalancer_backend.this : name => backend.id }
}

output "cluster_name" {
  value = upcloud_kubernetes_cluster.this.name
}
