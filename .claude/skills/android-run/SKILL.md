---
name: android-run
description: Build the Angular app, sync it into the Capacitor Android project, and run it on a device or emulator.
argument-hint: "[device-id]"
disable-model-invocation: true
allowed-tools: Bash(npx ng *) Bash(npx cap *) Bash(npm *) Bash(adb devices*) Read
---

Run the app on Android.

1. If `beta-core` changed since the last WASM build, run `/build-wasm` first.
2. In `app/`: `npx ng build`.
3. `npx cap sync android`.
4. Pick the target: use `$ARGUMENTS` as the device id if given; otherwise list with `adb devices` and use the device named in CLAUDE.local.md, or ask.
5. `npx cap run android --target <device-id>`.
6. Report build errors verbatim; don't paper over Gradle failures.
