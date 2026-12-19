# transcription

Flim's transcription service (decision 027), at `summaries.flim.me`. It makes the title, summary and transcript of a voice message through Cortecs, in the EU, with zero data retention, for people with an invitation code. It keeps the hashes of the codes and nothing about a brief: no audio, no text, no log of requests.

```sh
DATABASE_URL=postgres://… CORTECS_KEY_FILE=/path/outside/the/repo cargo run   # listens on 127.0.0.1:8789, or $LISTEN
cargo test                                                                      # starts a PostgreSQL of its own, and fakes Cortecs
```

| Variable | Meaning |
|---|---|
| `DATABASE_URL` | PostgreSQL of its own, not shared with the relay |
| `DATABASE_CA_FILE` | the certificate authority of the database service, a file; the address then says `sslmode=require` |
| `CORTECS_KEY_FILE` | path to a file holding Flim's key at Cortecs |
| `LISTEN` | address to listen on |
| `TRUST_PROXY` | `1` if the reverse proxy sets `X-Forwarded-For` |

## Admin tool

The same program, started as a one-off Kubernetes Job with `generate`, `revoke <id>` or `remove <id>`. Read the output with `kubectl logs`. Only `generate` prints a code, once.

The title and summary come from the shared library `core/flim-brief`, with a prompt of its own (`cortecs.rs`), separate from the one for custom servers. The routing fields sent to Cortecs (`preference`, `eu_native`, `allow_zero_data_retention`) are those of its documentation; the transcription request carries none of them, so zero data retention for it has to be set for the whole project at Cortecs. This has not been run against Cortecs.
