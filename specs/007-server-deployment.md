---
id: 007
slug: server-deployment
title: Server deployment
kind: technical
status:
  server: accepted
created: 2026-12-13
amends: []
---

# 007 — Server deployment

## Intent

Flim's small servers, the push relay (decision 022) and the link helper (decision 008), run as containers on one Kubernetes cluster in the EU. One OpenTofu apply brings it all up, and the platform around the services keeps their no-history promise.

## Acceptance

- [ ] An operator can bring everything up on a fresh UpCloud account by supplying credentials and parameters, adding the secrets with kubectl, and running one `tofu apply`.
- [ ] Both services are reachable over HTTPS at their own addresses.
- [ ] Upgrading a service means changing its version number and applying. Upgrading one does not restart the other.
- [ ] Nothing in the deployment of these two services records who pinged whom, who linked a device, or when. No logs contain tokens, push addresses or client IP addresses.
- [ ] Each service can reach only what it needs.
- [ ] The servers can be torn down and rebuilt from the repository. If the database is lost, apps register again on their own.
- [ ] No secret is committed to the repository or passes through OpenTofu.

## Non-goals

- A staging environment on day one.
- Several replicas, several regions, autoscaling or guaranteed uptime.
- Other cloud providers on day one.
- Database backups.
- What the services do: decisions 008 and 022. Flim's transcription service joins this platform with decision 027, and has its own rules for logs and backups.

## Notes

- Exact UpCloud resource names and options are checked against its documentation when implementation starts.

Design: [`007-server-deployment.design.md`](007-server-deployment.design.md)

## Verification

### server

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: the no-history rules are for the relay and the link helper
- 2026-12-13: accepted
