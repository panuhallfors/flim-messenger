# Copyright 2026 Panu Hällfors
# SPDX-License-Identifier: AGPL-3.0-only

variable "name" {
  description = "The name of the service, also its namespace."
  type        = string
}

variable "image" {
  description = "The image with its version, for example ghcr.io/owner/relay:0.1.0. Never latest."
  type        = string
  validation {
    condition     = can(regex(":[A-Za-z0-9][A-Za-z0-9._-]*$", var.image)) && !endswith(var.image, ":latest")
    error_message = "The image needs an unchangeable version tag, not latest."
  }
}

variable "port" {
  description = "The port the service listens on in its container."
  type        = number
}

variable "node_port" {
  description = "The port on the worker that the load balancer sends to."
  type        = number
}

variable "memory_request" {
  type = string
}

variable "memory_limit" {
  type = string
}

variable "replicas" {
  type    = number
  default = 1
}

variable "strategy" {
  description = "rolling: a new pod is ready before the old one goes. recreate: the old pod stops first."
  type        = string
  validation {
    condition     = contains(["rolling", "recreate"], var.strategy)
    error_message = "The strategy is rolling or recreate."
  }
}

variable "min_ready_seconds" {
  type    = number
  default = 0
}

variable "env" {
  description = "Settings that are not secret."
  type        = map(string)
  default     = {}
}

variable "secret_env" {
  description = "Settings taken from a Secret that the operator applied with kubectl: the variable, the Secret and its key. Only names are here, never values."
  type = map(object({
    secret = string
    key    = string
  }))
  default = {}
}

variable "secret_files" {
  description = "Secrets shown to the program as files: the Secret and the folder it is mounted at."
  type = list(object({
    secret = string
    path   = string
  }))
  default = []
}

variable "ingress_cidrs" {
  description = "Where the load balancer's traffic comes from."
  type        = list(string)
}

variable "egress" {
  description = "Where the service may connect to, besides the name service."
  type = list(object({
    cidr   = string
    except = optional(list(string), [])
    ports  = list(number)
  }))
  default = []
}

variable "jobs" {
  description = "One-off Jobs, for example a database change that runs before the version that needs it."
  type = map(object({
    command = list(string)
  }))
  default = {}
}
