# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

variable "name" {
  description = "A prefix for the names of everything in the cluster layer."
  type        = string
  default     = "flim"
}

variable "zone" {
  description = "An EU zone of UpCloud, for the cluster, the databases and the load balancer."
  type        = string
}

variable "private_cidr" {
  description = "The private network that the cluster, the databases and the load balancer share."
  type        = string
  default     = "10.20.0.0/24"
}

variable "control_plane_plan" {
  type    = string
  default = "dev-md"
}

variable "control_plane_ip_filter" {
  description = "Who may reach the cluster's API. Only operators."
  type        = list(string)
}

variable "worker_plan" {
  type    = string
  default = "DEV-1xCPU-2GB"
}

variable "worker_count" {
  type    = number
  default = 1
}

variable "balancer_plan" {
  type    = string
  default = "development"
}

variable "database_plan" {
  description = "The plan of the relay's PostgreSQL service."
  type        = string
  default     = "1x1xCPU-2GB-25GB"
}

variable "transcription_database_plan" {
  description = "The plan of the transcription service's own PostgreSQL service. It needs daily backups kept for 14 days (decision 027)."
  type        = string
  default     = "1x1xCPU-2GB-25GB"
}

variable "services" {
  description = "The public names, each with the port on the worker that its service listens on."
  type = map(object({
    hostname  = string
    node_port = number
  }))
}
