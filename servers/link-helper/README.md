# link-helper

Holds Flim's linking connection while the user is in Signal (decision 008). Sessions exist only in memory.

```sh
cargo run              # listens on 127.0.0.1:8787, or $LISTEN
./run-temporary.sh root@SERVER   # on a throwaway server, for a phone to reach
./check-signal.sh      # does Signal answer from here? Also: ./check-signal.sh root@SERVER
```

So far it has the part the proof needs. The pairing with the `/link` page, the limits per source address and the deployment are not written yet.
