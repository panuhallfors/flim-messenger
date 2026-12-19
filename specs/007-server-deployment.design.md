---
decision: 007
slug: server-deployment
created: 2026-12-13
---

# 007 — Server deployment (design)

Companion to [`007-server-deployment.md`](007-server-deployment.md). **Replay-canonical** with that decision.

## Context

The relay stores push addresses and hashed tokens. The link helper stores nothing. Both are small, and both promise to keep no history, which holds only if the platform around them does the same.

## Product design

### Layers

1. **Cluster layer (UpCloud-specific).** Private network and router, managed Kubernetes, one worker node group, managed PostgreSQL on the private network, and dynamic TLS certificates for the public names.
2. **Service layer (provider-neutral where possible).** One reusable module for a Flim service: Deployment, Service, NetworkPolicy and optional one-off Jobs. The relay and the link helper are two uses of it. It refers to secrets by name and never contains their values.
3. **Environment layer.** One root for production that wires the two together.

Providers and modules are pinned to exact versions.

### The services

| | Push relay | Link helper |
|---|---|---|
| Public name | `push.flim.me` | `link.flim.me` |
| Database | Managed PostgreSQL | None, memory only |
| May connect out to | Database, APNs, FCM | Signal's servers |
| Secrets | Database address, APNs key, FCM account | None beyond an image pull secret |
| Interrupted by an upgrade | Rolling update, no interruption | Links in progress are lost, and the user starts again |

### Secrets

- The repository has an example Secret with placeholders. The operator fills in a copy outside git and applies it with kubectl.
- Cloud credentials come from environment variables.
- To change a secret: apply the new version and restart the service.

### State

OpenTofu state is stored in UpCloud's S3-compatible storage, with OpenTofu's state encryption on. The key is supplied at run time and not stored next to the state.

### Sizing

All of these are parameters. Starting values:

| Parameter | Value |
|---|---|
| Control plane | `dev-md` |
| Worker | one `DEV-1xCPU-2GB` |
| Replicas | 1 per service |
| Relay memory, request / limit | 192 MiB / 384 MiB |
| Link helper memory, request / limit | 64 MiB / 192 MiB |

The node must have room for both services plus one extra pod during an upgrade. If it does not, use the next larger worker rather than lowering limits until things fail.

### Images and upgrades

- Images are built and scanned in CI and pushed to GitHub Container Registry with an unchangeable version tag, never `latest`.
- Containers run as a non-root user with a read-only file system.
- **Relay:** rolling update with one extra pod, none unavailable, and `minReadySeconds: 90`, so the load balancer knows the new pod before the old one goes.
- **Link helper:** the old pod stops before the new one starts, so a session never ends up split between two pods.
- Database changes run as a Job before the version that needs them.

### Network and TLS

- HTTPS through UpCloud's managed load balancer, with its dynamic certificates. Plain HTTP redirects.
- The load balancer allows long-lived websocket connections for the link helper.
- A NetworkPolicy per service limits incoming traffic to the load balancer path, and outgoing traffic to the table above.
- The database cannot be reached from outside the private network.
- DNS is set by hand. If the domain limits certificate issuers, the one UpCloud uses must be allowed.

### No history, in the platform too

These rules are for the relay and the link helper. The transcription service has its own (decision 027).

- Load balancer access logs are off, or exclude client addresses, paths and tokens.
- No request tracing. Service logs contain only errors without identifiers, and are kept briefly.
- Metrics are totals only: requests, successes and failures, latency, resource use. Nothing per token, per session or per address.
- No backups of our own, and the fewest the platform allows: UpCloud backs up managed PostgreSQL whatever the plan, so the relay's database uses the plan with the shortest retention. A lost database means apps register again.
- Only operators can reach the cluster and database.
- CI fails if a manifest turns on access logs or adds per-request labels.

## Platform notes

- Paths: `servers/relay/`, `servers/link-helper/`, and `infra/` with `modules/cluster-upcloud`, `modules/service` and `envs/upcloud-prod`.
- Both services are written in Rust and share the repository's toolchain. The link helper uses the same Signal connection code as the core.
- Images: `ghcr.io/<owner>/<service>:<version>`.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the no-history rules are for the relay and the link helper
- 2026-12-20: backups: the fewest the platform allows, not none
