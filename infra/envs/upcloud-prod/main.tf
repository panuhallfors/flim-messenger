# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# Production on UpCloud (decision 007), with the transcription service of
# decision 027. UpCloud's credentials come from the environment
# (UPCLOUD_USERNAME and UPCLOUD_PASSWORD, or UPCLOUD_TOKEN). The Secrets the
# services need are applied with kubectl, from copies of infra/secrets/*.example
# kept outside the repository: no secret passes through OpenTofu.

provider "upcloud" {}

locals {
  services = {
    relay         = { hostname = "push.flim.me", node_port = 30080 }
    link-helper   = { hostname = "link.flim.me", node_port = 30081 }
    transcription = { hostname = "summaries.flim.me", node_port = 30082 }
  }

  # Everything on the private network is reached directly; the rest of the
  # internet only over HTTPS.
  private_ranges = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]
}

module "cluster" {
  source = "../../modules/cluster-upcloud"

  zone                    = var.zone
  control_plane_ip_filter = var.operator_addresses
  worker_plan             = var.worker_plan
  worker_count            = var.worker_count
  services                = local.services
}

data "upcloud_kubernetes_cluster" "this" {
  id = module.cluster.cluster_id
}

provider "kubernetes" {
  host                   = data.upcloud_kubernetes_cluster.this.host
  client_certificate     = data.upcloud_kubernetes_cluster.this.client_certificate
  client_key             = data.upcloud_kubernetes_cluster.this.client_key
  cluster_ca_certificate = data.upcloud_kubernetes_cluster.this.cluster_ca_certificate
}

# The workers, once they exist, are what the load balancer sends traffic to.
data "kubernetes_nodes" "workers" {
  depends_on = [module.cluster]
}

resource "upcloud_loadbalancer_static_backend_member" "workers" {
  for_each = {
    for pair in setproduct(keys(local.services), range(var.worker_count)) :
    "${pair[0]}-${pair[1]}" => { service = pair[0], index = pair[1] }
  }

  backend      = module.cluster.backend_ids[each.value.service]
  name         = each.key
  ip           = data.kubernetes_nodes.workers.nodes[each.value.index].status[0].addresses[0].address
  port         = local.services[each.value.service].node_port
  weight       = 100
  max_sessions = 1000
  enabled      = true
}

module "relay" {
  source = "../../modules/service"

  name              = "relay"
  image             = "ghcr.io/${var.image_owner}/relay:${var.relay_version}"
  port              = 8788
  node_port         = local.services.relay.node_port
  memory_request    = "192Mi"
  memory_limit      = "384Mi"
  strategy          = "rolling"
  min_ready_seconds = 90
  ingress_cidrs     = [module.cluster.private_cidr]

  env = {
    LISTEN      = "0.0.0.0:8788"
    TRUST_PROXY = "1"
    # The files are the Secret `relay-keys`, mounted below.
    APNS_KEY_FILE            = "/keys/apns.p8"
    FCM_SERVICE_ACCOUNT_FILE = "/keys/fcm.json"
    DATABASE_CA_FILE         = "/keys/database-ca"
  }
  secret_env = {
    DATABASE_URL = { secret = "relay", key = "database-url" }
    APNS_KEY_ID  = { secret = "relay", key = "apns-key-id" }
    APNS_TEAM_ID = { secret = "relay", key = "apns-team-id" }
    APNS_TOPIC   = { secret = "relay", key = "apns-topic" }
  }
  secret_files = [{ secret = "relay-keys", path = "/keys" }]

  egress = [
    # The database, on the private network.
    { cidr = module.cluster.private_cidr, ports = [tonumber(module.cluster.relay_database_port)] },
    # Apple and Google, over HTTPS.
    { cidr = "0.0.0.0/0", except = local.private_ranges, ports = [443] },
  ]
}

module "link_helper" {
  source = "../../modules/service"

  name           = "link-helper"
  image          = "ghcr.io/${var.image_owner}/link-helper:${var.link_helper_version}"
  port           = 8787
  node_port      = local.services.link-helper.node_port
  memory_request = "64Mi"
  memory_limit   = "192Mi"
  # The old pod stops before the new one starts, so a session is never split.
  strategy      = "recreate"
  ingress_cidrs = [module.cluster.private_cidr]

  env = {
    LISTEN       = "0.0.0.0:8787"
    TRUST_PROXY  = "1"
    ALLOW_ORIGIN = "https://flim.me"
  }

  egress = [
    # Signal's servers, over HTTPS.
    { cidr = "0.0.0.0/0", except = local.private_ranges, ports = [443] },
  ]
}

module "transcription" {
  source = "../../modules/service"

  name              = "transcription"
  image             = "ghcr.io/${var.image_owner}/transcription:${var.transcription_version}"
  port              = 8789
  node_port         = local.services.transcription.node_port
  memory_request    = "256Mi"
  memory_limit      = "768Mi"
  strategy          = "rolling"
  min_ready_seconds = 30
  ingress_cidrs     = [module.cluster.private_cidr]

  env = {
    LISTEN           = "0.0.0.0:8789"
    TRUST_PROXY      = "1"
    CORTECS_KEY_FILE = "/keys/cortecs"
    DATABASE_CA_FILE = "/keys/database-ca"
  }
  secret_env = {
    DATABASE_URL = { secret = "transcription", key = "database-url" }
  }
  secret_files = [{ secret = "transcription-keys", path = "/keys" }]

  egress = [
    { cidr = module.cluster.private_cidr, ports = [tonumber(module.cluster.transcription_database_port)] },
    # Cortecs, over HTTPS.
    { cidr = "0.0.0.0/0", except = local.private_ranges, ports = [443] },
  ]
}
