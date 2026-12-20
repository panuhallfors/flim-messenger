# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# The cluster layer (decision 007): a private network and router, managed
# Kubernetes with one worker group, two managed PostgreSQL services on the
# private network, and a load balancer with dynamic certificates. Nothing here
# turns on a record of requests.

resource "upcloud_router" "this" {
  name = "${var.name}-router"
}

resource "upcloud_network" "this" {
  name   = "${var.name}-private"
  zone   = var.zone
  router = upcloud_router.this.id

  ip_network {
    address            = var.private_cidr
    dhcp               = true
    dhcp_default_route = false
    family             = "IPv4"
  }
}

resource "upcloud_kubernetes_cluster" "this" {
  name                    = "${var.name}-cluster"
  zone                    = var.zone
  network                 = upcloud_network.this.id
  plan                    = var.control_plane_plan
  private_node_groups     = true
  control_plane_ip_filter = var.control_plane_ip_filter
}

resource "upcloud_kubernetes_node_group" "workers" {
  cluster    = upcloud_kubernetes_cluster.this.id
  name       = "workers"
  node_count = var.worker_count
  plan       = var.worker_plan
}

# The relay's database. Apps register again if it is lost, so nothing here
# depends on its backups. It cannot be reached from outside the private network.
resource "upcloud_managed_database_postgresql" "relay" {
  name  = "${var.name}-relay-db"
  title = "${var.name} relay"
  plan  = var.database_plan
  zone  = var.zone

  network {
    family = "IPv4"
    name   = "private"
    type   = "private"
    uuid   = upcloud_network.this.id
  }

  properties {
    public_access = false
    version       = "17"
  }
}

# The transcription service's database, a service of its own, because backups
# cover a whole service and invitation codes have to survive a fault.
resource "upcloud_managed_database_postgresql" "transcription" {
  name  = "${var.name}-transcription-db"
  title = "${var.name} transcription"
  plan  = var.transcription_database_plan
  zone  = var.zone

  network {
    family = "IPv4"
    name   = "private"
    type   = "private"
    uuid   = upcloud_network.this.id
  }

  properties {
    public_access = false
    version       = "17"
    # Daily, at a quiet hour.
    backup_hour   = 3
    backup_minute = 15
  }
}

resource "upcloud_loadbalancer" "this" {
  name              = "${var.name}-balancer"
  plan              = var.balancer_plan
  zone              = var.zone
  configured_status = "started"

  networks {
    name   = "public"
    type   = "public"
    family = "IPv4"
  }

  networks {
    name    = "private"
    type    = "private"
    family  = "IPv4"
    network = upcloud_network.this.id
  }
}

resource "upcloud_loadbalancer_dynamic_certificate_bundle" "this" {
  name      = "${var.name}-certificates"
  key_type  = "ecdsa"
  hostnames = [for service in var.services : service.hostname]
}

resource "upcloud_loadbalancer_backend" "this" {
  for_each     = var.services
  loadbalancer = upcloud_loadbalancer.this.id
  name         = each.key

  properties {
    health_check_type = "tcp"
    # A link helper keeps a connection open for as long as a link takes.
    timeout_tunnel = 3600
    # A brief is two requests to Cortecs, each of which may take two minutes.
    timeout_server = 300
  }
}

resource "upcloud_loadbalancer_frontend" "https" {
  loadbalancer         = upcloud_loadbalancer.this.id
  name                 = "https"
  mode                 = "http"
  port                 = 443
  default_backend_name = upcloud_loadbalancer_backend.this[keys(var.services)[0]].name

  networks {
    name = "public"
  }

  properties {
    http2_enabled  = true
    timeout_client = 3600
  }
}

resource "upcloud_loadbalancer_frontend_tls_config" "this" {
  frontend           = upcloud_loadbalancer_frontend.https.id
  name               = "certificates"
  certificate_bundle = upcloud_loadbalancer_dynamic_certificate_bundle.this.id
}

# Each public name goes to its own service.
resource "upcloud_loadbalancer_frontend_rule" "by_name" {
  for_each = { for index, name in keys(var.services) : name => index }

  frontend = upcloud_loadbalancer_frontend.https.id
  name     = "to-${each.key}"
  priority = 100 - each.value

  matchers {
    host {
      value = var.services[each.key].hostname
    }
  }

  actions {
    # The services limit by the source of a request, which only the load
    # balancer knows. It is not written down anywhere.
    set_forwarded_headers {
      active = true
    }
    use_backend {
      backend_name = upcloud_loadbalancer_backend.this[each.key].name
    }
  }
}

# Plain HTTP is sent on to HTTPS.
resource "upcloud_loadbalancer_frontend" "http" {
  loadbalancer         = upcloud_loadbalancer.this.id
  name                 = "http"
  mode                 = "http"
  port                 = 80
  default_backend_name = upcloud_loadbalancer_backend.this[keys(var.services)[0]].name

  networks {
    name = "public"
  }
}

resource "upcloud_loadbalancer_frontend_rule" "redirect" {
  frontend = upcloud_loadbalancer_frontend.http.id
  name     = "to-https"
  priority = 100

  actions {
    http_redirect {
      scheme = "https"
    }
  }
}
