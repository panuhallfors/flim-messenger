# infra

Flim's small servers on one Kubernetes cluster in the EU (decision 007), written for OpenTofu. This has been checked with `tofu validate` and the checks below. It has **not** been planned or applied against UpCloud, and the resource options need checking against UpCloud's documentation on the first real plan.

```
modules/cluster-upcloud   the cluster layer: private network, Kubernetes, two PostgreSQL services, load balancer
modules/service           one Flim service: Deployment, Service, NetworkPolicy, optional Jobs
envs/upcloud-prod         wires them: push.flim.me, link.flim.me, summaries.flim.me
secrets/*.example.yaml    the Secrets, with placeholders
checks/                   the no-history check, and a test that it fails on broken manifests
```

## Bringing it up

1. Credentials in the environment: `UPCLOUD_TOKEN` (or `UPCLOUD_USERNAME` and `UPCLOUD_PASSWORD`), and the object storage keys as `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`.
2. Copy `envs/upcloud-prod/terraform.tfvars.example` to `terraform.tfvars` and `backend.hcl.example` to `backend.hcl`, and fill them in. Both are ignored by git.
3. **State.** It is kept in UpCloud's S3-compatible storage and encrypted by OpenTofu. The key is given at run time, not stored next to the state:
   ```sh
   export TF_ENCRYPTION='key_provider "pbkdf2" "k" { passphrase = "…" }
   method "aes_gcm" "m" { keys = key_provider.pbkdf2.k }
   state { method = method.aes_gcm.m }'
   ```
4. `tofu init -backend-config=backend.hcl`, then only the cluster and the namespaces, because the services do not start without their Secrets:
   ```sh
   tofu apply -target=module.cluster \
     -target=module.relay.kubernetes_namespace_v1.this \
     -target=module.link_helper.kubernetes_namespace_v1.this \
     -target=module.transcription.kubernetes_namespace_v1.this
   ```
5. Copy `secrets/*.example.yaml` outside the repository, fill them in and `kubectl apply -f` them. No secret passes through OpenTofu. Then `tofu apply` for the rest.
6. Set the DNS names by hand, from the `dns` output. If the domain limits certificate issuers, allow the one UpCloud uses.

## Upgrading

Change the version in `terraform.tfvars` and apply. Only that service restarts. The relay gets a new pod before the old one goes (`minReadySeconds: 90`); the link helper stops the old pod first.

## Checks

```sh
infra/checks/test.sh        # passes on this folder, and must refuse seven broken manifests
infra/checks/no-history.sh infra
```

## Known gaps

- The load balancer has no setting for access logs in the provider version used here, so they are off unless UpCloud turns them on by default. Check this on the first apply, with the load balancer's page at UpCloud.
- The relay's database is managed PostgreSQL, which UpCloud backs up by itself. It cannot be turned off, so `database_plan` should be the plan with the shortest retention, which is the fewest backups the platform allows.
- The transcription database needs daily backups kept for 14 days (decision 027): check that the plan in `transcription_database_plan` keeps them that long.
- The services connect to PostgreSQL with TLS unless the address says `sslmode=disable`, trusting only the authority in `database-ca` (`servers/flim-postgres`, tested against a local server with a certificate made for the test). Not tried against UpCloud's service.
- The services limit by the address that the load balancer puts last in `X-Forwarded-For` (`set_forwarded_headers`). Check on the first apply that it is the caller's.
- The images are built by `servers/Dockerfile` in CI. It has not been run here (no container tool).
