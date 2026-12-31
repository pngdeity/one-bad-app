# Tasks

<!-- Agent contract
     Read this file before asking what to work on.
     Claim a task by appending (@agent-id) to its line, before starting.
     Remove a task only when its Verification command succeeds. Your belief that
     it works is not evidence.
     Add work you discover under the tier it belongs to, with an ID and a
     Verification command. Default to P2 when unsure.
     Do not reprioritize someone else's task. Record the concern in its Details
     and leave the priority alone.
-->

## P0

## P1

- [ ] Compile and test Android Pixel 10 APK on a host with Android SDK 35
  - **ID**: android-apk-build
  - **Tags**: android, pixel-10
  - **Details**: Build and install the debug APK (`android/`) on a Pixel 10 to tune accelerometer drop-detection thresholds and speaker volume in the field.
  - **Acceptance**: `gradle assembleDebug` succeeds and free-fall drops on carpet, table, and bed accurately report depth and play the voice clip.
  - **Verification**: `cd android && gradle assembleDebug`
  - **Files**: `android/`
  - **Touches**: `android/`

## P2

- [ ] Verify iScale crunch audio loudness and crack overlay on physical Pixel 10
  - **ID**: iscale-hardware-tuning
  - **Tags**: iscale, audio, haptics
  - **Details**: Confirm glass-crunch transient peak level and vibration feel convincing on a Pixel 10 speaker and haptics motor.
  - **Acceptance**: Adult overload triggers vibration and crisp shatter audio without clipping.
  - **Verification**: `cargo test -p suite-core`
  - **Files**: `crates/suite-core/src/scale.rs`, `web/src/iscale/`
  - **Touches**: `crates/suite-core/src/scale.rs`

## P3

- [ ] Explore recreating remaining lower-third joke icons (Hammer App, Pregnancy Test)
  - **ID**: extra-sketch-apps
  - **Tags**: future, icons
  - **Details**: The sketch briefly shows app icons for Hammer App and Pregnancy Test without on-screen UIs; optionally add icon cards or easter eggs.
  - **Blocked**: needs-user-decision — confirm whether icon-only gags are wanted in the SpringBoard launcher.
