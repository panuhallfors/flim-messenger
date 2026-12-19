# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

terraform {
  required_version = ">= 1.9.0"
  required_providers {
    upcloud = {
      source  = "UpCloudLtd/upcloud"
      version = "= 5.20.0"
    }
  }
}
