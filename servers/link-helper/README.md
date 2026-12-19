# link-helper

Holds Flim's linking connection while the user is in Signal (decision 008). The `/link` page starts a session, Flim gives its sealed key to it, and Signal's encrypted reply waits for Flim to pick it up. Sessions exist only in memory, and nothing about them is logged.

```sh
cargo run              # listens on 127.0.0.1:8787, or $LISTEN
cargo test
./run-temporary.sh USER@SERVER  # on a throwaway server, for a phone to reach
./check-signal.sh      # does Signal answer from here? Also: ./check-signal.sh root@SERVER
```

| Variable | Meaning |
|---|---|
| `LISTEN` | address to listen on |
| `ALLOW_ORIGIN` | the page's origin, the only one a browser may use the helper from (default `https://flim.me`) |
| `TRUST_PROXY` | `1` if the reverse proxy sets `X-Forwarded-For` |
| `SIGNAL_URL`, `SIGNAL_EXTRA_ROOT_FILE` | only for tests: a Signal of their own and its certificate authority |

The page is tested against this helper in `website/test`. The deployment is decision 007.
