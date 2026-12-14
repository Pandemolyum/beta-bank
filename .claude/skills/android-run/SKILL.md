---
name: android-run
description: Build the Angular app, sync it into the Capacitor Android project, and run it on a device or emulator.
argument-hint: "[device-id]"
disable-model-invocation: true
allowed-tools: Bash(npm *) Bash(adb devices*) Read
---

Run the app on Android.

1. In `app/`: `npm run build`. It also rebuilds the WASM package.
2. Pick the target: use `$ARGUMENTS` as the device id if given; otherwise list with `adb devices` and use the device named in CLAUDE.local.md, or ask.
3. `npm run android:run -- --target <device-id>`.
4. Report build errors verbatim; don't paper over Gradle failures.
