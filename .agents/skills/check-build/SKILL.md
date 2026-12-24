---
name: check-build
description: >-
  Read the log of the iOS build the user ran on the Mac (ios/build/errors.log),
  fix what it reports, and remind them of the build command. Use when the user
  runs /check-build, says "built", or asks to check the build errors.
---

# Checking the iOS build

Xcode runs on the Mac, in the same checkout, so do not try to build from the container. The user runs the build; you read the log.

## The command

Always give this to the user, when asking for a build and after making fixes. It is run in `ios/`. Keep comments out of it: the user's zsh passes `#` on as an argument.

```sh
xcodebuild -project Flim.xcodeproj -scheme Flim \
  -destination 'generic/platform=iOS Simulator' ARCHS=arm64 build 2>&1 \
  | grep -E "(error|warning):|BUILD (SUCCEEDED|FAILED)" | sort -u > build/errors.log
```

`ARCHS=arm64` is needed because the core is built for Apple silicon simulators only. Run these first when they apply, also in `ios/`:

- The core changed, or `ios/build/FlimCore.xcframework` is missing: `scripts/build-core.sh`
- Files were added, removed or renamed, or `project.yml` changed: `xcodegen generate`

## Reading the log

1. Check that `ios/build/errors.log` is current: compare its modification time with `date` and with the newest changed Swift file. If it is missing or older than the last fix, give the command and stop.
2. An empty log means that the build is still running (`sort` writes at the end). Say so and stop.
3. Read the lines that start with a path (`/Users/.../ios/...:line:column:`). The others are excerpts of the same messages.
4. Fix the errors at their cause, following `AGENTS.md`. Look for the same mistake elsewhere, since the compiler stops before it has seen every file.
5. Fix warnings that hide a bug, such as a method that "nearly matches" a protocol requirement. List the others briefly and leave them unless asked.
6. Say what you fixed and what needs a check on a phone, then give the command again. You cannot confirm a fix before the next build.

With `BUILD SUCCEEDED` and nothing to fix, say so; no command is needed.
