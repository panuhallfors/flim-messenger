# relay

The push relay (decision 022): stores where to send a push and the hashes of the tokens that ring it, and nothing about who rang whom, or when. It never connects to Signal and sends nothing on its own initiative.

```sh
DATABASE_URL=postgres://… cargo run   # listens on 127.0.0.1:8788, or $LISTEN
cargo test                            # starts a PostgreSQL of its own; needs the server programs installed
```

Settings, all from the environment (files are paths kept outside the repository):

| Variable | Meaning |
|---|---|
| `DATABASE_URL` | PostgreSQL |
| `DATABASE_CA_FILE` | the certificate authority of the database service, a file; the address then says `sslmode=require` |
| `LISTEN` | address to listen on |
| `TRUST_PROXY` | `1` if the reverse proxy sets `X-Forwarded-For` |
| `APNS_KEY_FILE`, `APNS_KEY_ID`, `APNS_TEAM_ID`, `APNS_TOPIC` | Apple's push key (the same key works for both push services) |
| `FCM_SERVICE_ACCOUNT_FILE` | Google's service account |

There is no access log, and `cargo test` checks that the stored data holds no times or addresses. The senders for Apple and Google are written to their documented interfaces and have not been run against them.
