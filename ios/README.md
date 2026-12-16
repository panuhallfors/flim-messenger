# iOS

So far a bare app for the checks before the real screens: link, fetch, send, and the notification extension.

## Build, on the Mac

Needs Xcode, rustup, and `brew install xcodegen protobuf cmake`.

```sh
cd ios
cp Local.xcconfig.example Local.xcconfig   # once; put in Flim's team id
scripts/build-core.sh                      # again after the core changes
xcodegen generate
open Flim.xcodeproj
```

The first time, `me.flim`, `me.flim.notifications` and `group.me.flim` are registered in Flim's developer team (decision 005). Use a phone that does not hold a personal Flim.
