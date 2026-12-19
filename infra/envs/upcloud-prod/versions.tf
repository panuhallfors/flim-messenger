# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

terraform {
  required_version = ">= 1.9.0"

  # The state is in UpCloud's S3-compatible storage and is encrypted by
  # OpenTofu. Neither the storage address nor the encryption key is here: see
  # README.md, "State".
  backend "s3" {}

  required_providers {
    upcloud = {
      source  = "UpCloudLtd/upcloud"
      version = "= 5.20.0"
    }
    kubernetes = {
      source  = "hashicorp/kubernetes"
      version = "= 2.38.0"
    }
  }
}
