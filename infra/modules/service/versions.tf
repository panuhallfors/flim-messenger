# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

terraform {
  required_version = ">= 1.9.0"
  required_providers {
    kubernetes = {
      source  = "hashicorp/kubernetes"
      version = "= 2.38.0"
    }
  }
}
