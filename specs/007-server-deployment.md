---
id: 007
slug: server-deployment
title: Server deployment
kind: technical
status:
  server: built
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
- Database backups of our own, and any retention of them beyond the fewest the platform allows.
- What the services do: decisions 008 and 022. Flim's transcription service joins this platform with decision 027, and has its own rules for logs and backups.

## Notes

- Exact UpCloud resource names and options are checked against its documentation when implementation starts.

Design: [`007-server-deployment.design.md`](007-server-deployment.design.md)

## Verification

### server

- Checks (2026-12-20, pass): `tofu validate` on `infra/modules/service`, `infra/modules/cluster-upcloud` and `infra/envs/upcloud-prod`; `tofu fmt -check`; `infra/checks/test.sh`, which passes on `infra/` and refuses seven manifests made to turn on access logs, tracing, per-request labels or log shipping. The module refuses an image without an unchangeable version tag.
- Built: the cluster layer, the service module (rolling or recreate, `minReadySeconds`, read-only file system, no rights, a NetworkPolicy per service), the environment for the relay, the link helper and the transcription service, Secrets as examples only, `servers/Dockerfile`, and `.github/workflows/ci.yml` with the checks above and a scan of each image before it is pushed.
- The services reach PostgreSQL over TLS with the certificate authority the operator supplies (`servers/flim-postgres`, tested against a local server with a certificate made for the test).
- Not done: `tofu plan` or `apply` against UpCloud, an image build (no container tool here), the workflow on GitHub, and a look at the load balancer's logging at UpCloud. UpCloud backs up managed PostgreSQL whatever the plan, so the relay's database gets the fewest backups the platform allows: choose the plan with the shortest retention and check on the first apply that nothing more is kept. The plan for the transcription service has to keep daily backups for 14 days (decision 027), which also needs checking on the first apply.
- After a review (2026-12-20): the load balancer is told to pass on the caller's address, which the limits need (`tofu validate` passes), and the image of the transcription service gets the manifest it could not be built without.

## History

- 2026-12-13: proposed
- 2026-12-13: the no-history rules are for the relay and the link helper
- 2026-12-13: accepted
- 2026-12-20: server built (not applied)
- 2026-12-20: changed in place, while the server is still being built: the relay gets the fewest backups the platform allows, because UpCloud's managed PostgreSQL cannot be run without them (Valkey can, but the relay stays on SQL)
- 2026-12-20: review fixes in the infrastructure and the images
