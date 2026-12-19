# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

output "dns" {
  description = "Set these by hand: a CNAME for each name, to the load balancer."
  value = {
    "push.flim.me"      = module.cluster.balancer_dns_name
    "link.flim.me"      = module.cluster.balancer_dns_name
    "summaries.flim.me" = module.cluster.balancer_dns_name
  }
}

output "database_hosts" {
  description = "For the Secrets: where each PostgreSQL service is."
  value = {
    relay         = "${module.cluster.relay_database_host}:${module.cluster.relay_database_port}"
    transcription = "${module.cluster.transcription_database_host}:${module.cluster.transcription_database_port}"
  }
}
