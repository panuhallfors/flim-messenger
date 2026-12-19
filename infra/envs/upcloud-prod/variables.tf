# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

variable "zone" {
  description = "An EU zone of UpCloud."
  type        = string
}

variable "operator_addresses" {
  description = "The addresses (CIDR) that may reach the cluster's API."
  type        = list(string)
}

variable "image_owner" {
  description = "The owner in ghcr.io/<owner>/<service>."
  type        = string
}

variable "relay_version" {
  type = string
}

variable "link_helper_version" {
  type = string
}

variable "transcription_version" {
  type = string
}

variable "worker_count" {
  type    = number
  default = 1
}

variable "worker_plan" {
  type    = string
  default = "DEV-1xCPU-2GB"
}
