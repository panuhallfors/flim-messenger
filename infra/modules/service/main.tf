# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only
#
# One Flim service (decision 007): a Deployment, a Service and a NetworkPolicy,
# and optional one-off Jobs. It refers to secrets by name and never holds
# their values. There is nothing here that logs requests or labels them.

locals {
  labels = { "app.kubernetes.io/name" = var.name }

  security_context = {
    run_as_non_root            = true
    run_as_user                = 10001
    read_only_root_filesystem  = true
    allow_privilege_escalation = false
  }
}

resource "kubernetes_namespace_v1" "this" {
  metadata {
    name   = var.name
    labels = local.labels
  }
}

resource "kubernetes_deployment_v1" "this" {
  # Database changes run before the version that needs them.
  depends_on = [kubernetes_job_v1.this]

  metadata {
    name      = var.name
    namespace = kubernetes_namespace_v1.this.metadata[0].name
    labels    = local.labels
  }

  spec {
    replicas          = var.replicas
    min_ready_seconds = var.min_ready_seconds

    strategy {
      type = var.strategy == "rolling" ? "RollingUpdate" : "Recreate"
      dynamic "rolling_update" {
        for_each = var.strategy == "rolling" ? [1] : []
        content {
          max_surge       = "1"
          max_unavailable = "0"
        }
      }
    }

    selector {
      match_labels = local.labels
    }

    template {
      metadata {
        labels = local.labels
      }

      spec {
        automount_service_account_token = false
        enable_service_links            = false

        security_context {
          run_as_non_root = true
          seccomp_profile {
            type = "RuntimeDefault"
          }
        }

        container {
          name  = var.name
          image = var.image

          port {
            container_port = var.port
          }

          dynamic "env" {
            for_each = var.env
            content {
              name  = env.key
              value = env.value
            }
          }

          dynamic "env" {
            for_each = var.secret_env
            content {
              name = env.key
              value_from {
                secret_key_ref {
                  name = env.value.secret
                  key  = env.value.key
                }
              }
            }
          }

          dynamic "volume_mount" {
            for_each = var.secret_files
            content {
              name       = "secret-${volume_mount.value.secret}"
              mount_path = volume_mount.value.path
              read_only  = true
            }
          }

          volume_mount {
            name       = "tmp"
            mount_path = "/tmp"
          }

          resources {
            requests = {
              memory = var.memory_request
            }
            limits = {
              memory = var.memory_limit
            }
          }

          security_context {
            run_as_user                = local.security_context.run_as_user
            read_only_root_filesystem  = true
            allow_privilege_escalation = false
            capabilities {
              drop = ["ALL"]
            }
          }

          readiness_probe {
            tcp_socket {
              port = var.port
            }
            period_seconds = 5
          }
        }

        volume {
          name = "tmp"
          empty_dir {
            medium     = "Memory"
            size_limit = "16Mi"
          }
        }

        dynamic "volume" {
          for_each = var.secret_files
          content {
            name = "secret-${volume.value.secret}"
            secret {
              secret_name = volume.value.secret
            }
          }
        }
      }
    }
  }
}

resource "kubernetes_service_v1" "this" {
  metadata {
    name      = var.name
    namespace = kubernetes_namespace_v1.this.metadata[0].name
    labels    = local.labels
  }

  spec {
    type                    = "NodePort"
    selector                = local.labels
    external_traffic_policy = "Cluster"
    port {
      port        = var.port
      target_port = var.port
      node_port   = var.node_port
    }
  }
}

resource "kubernetes_network_policy_v1" "this" {
  metadata {
    name      = var.name
    namespace = kubernetes_namespace_v1.this.metadata[0].name
  }

  spec {
    pod_selector {
      match_labels = local.labels
    }
    policy_types = ["Ingress", "Egress"]

    ingress {
      dynamic "from" {
        for_each = var.ingress_cidrs
        content {
          ip_block {
            cidr = from.value
          }
        }
      }
      ports {
        port     = var.port
        protocol = "TCP"
      }
    }

    # The name service, so that addresses can be looked up.
    egress {
      to {
        namespace_selector {
          match_labels = { "kubernetes.io/metadata.name" = "kube-system" }
        }
      }
      ports {
        port     = 53
        protocol = "UDP"
      }
      ports {
        port     = 53
        protocol = "TCP"
      }
    }

    dynamic "egress" {
      for_each = var.egress
      content {
        to {
          ip_block {
            cidr   = egress.value.cidr
            except = egress.value.except
          }
        }
        dynamic "ports" {
          for_each = egress.value.ports
          content {
            port     = ports.value
            protocol = "TCP"
          }
        }
      }
    }
  }
}

resource "kubernetes_job_v1" "this" {
  for_each = var.jobs

  metadata {
    name      = "${var.name}-${each.key}"
    namespace = kubernetes_namespace_v1.this.metadata[0].name
    labels    = local.labels
  }

  spec {
    backoff_limit = 0
    template {
      metadata {
        labels = local.labels
      }
      spec {
        restart_policy                  = "Never"
        automount_service_account_token = false

        container {
          name    = each.key
          image   = var.image
          command = each.value.command

          dynamic "env" {
            for_each = var.env
            content {
              name  = env.key
              value = env.value
            }
          }

          dynamic "env" {
            for_each = var.secret_env
            content {
              name = env.key
              value_from {
                secret_key_ref {
                  name = env.value.secret
                  key  = env.value.key
                }
              }
            }
          }

          dynamic "volume_mount" {
            for_each = var.secret_files
            content {
              name       = "secret-${volume_mount.value.secret}"
              mount_path = volume_mount.value.path
              read_only  = true
            }
          }

          security_context {
            run_as_user                = local.security_context.run_as_user
            read_only_root_filesystem  = true
            allow_privilege_escalation = false
            capabilities {
              drop = ["ALL"]
            }
          }
        }

        dynamic "volume" {
          for_each = var.secret_files
          content {
            name = "secret-${volume.value.secret}"
            secret {
              secret_name = volume.value.secret
            }
          }
        }
      }
    }
  }

  wait_for_completion = true
  depends_on          = [kubernetes_namespace_v1.this]
}
