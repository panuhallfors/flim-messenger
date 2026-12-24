# iOS

The app, in two layers: `FlimKit` is a Swift package with the state, navigation and formatting, tested without a phone (`scripts/test-kit.sh`, also in the Linux container), and `Flim` holds the SwiftUI views and the platform code. `NotificationService` is the extension a push starts, and `Shared` is what both use.

## Build, on the Mac

Needs Xcode, rustup, and `brew install xcodegen protobuf cmake`.

```sh
cd ios
cp Local.xcconfig.example Local.xcconfig   # once; put in Flim's team id
scripts/build-core.sh                      # again after the core changes; also makes the Swift interface in FlimKit
scripts/make-sample-clip.sh                # once: the clip that checks a transcription server (decision 024)
xcodegen generate
open Flim.xcodeproj
```

After a problem in the simulator, `scripts/get-log.sh` copies the app's log to `build/flim.log`.

The first time, `me.flim`, `me.flim.notifications` and `group.me.flim` are registered in Flim's developer team (decision 005). Use a phone that does not hold a personal Flim.
