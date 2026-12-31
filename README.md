# One Bad App

Faithful single-codebase recreations of the four facetious iPhone apps depicted on screen in Julian Smith's 2010 comedy sketch *One Bad App*:

- **iScale** (`./iscale/`) — Pure white mechanical bathroom-scale dial (`280 / 0 / 20 / 40`, red needle) with Rust spring-damper physics. Stand on it past `140 lb` to crunch the glass and cut to dead black. Hidden modes: **Baby Mode (12–18 Weeks)** and **Manual Scale (0–300 lb / kg)**.
- **iBeltBuckle** (`./ibeltbuckle/`) — Silent, zero-chrome iOS 3.x Photos swipe carousel with exact `15 px` black gutters cycling through all 3 video belt buckles (black leather + silver plaque, 5-stripe B/W webbing + clamp buckle, and chrome American flag + cruiser medallion). Hidden menu supports custom buckle photo uploads.
- **How Deep Is This Hole?** (`./hole/`) — Matte dark `#111316` screen snapping to oversized bold `4"` 200 ms after impact with a pure-Rust MacinTalk `Fred`-style Klatt formant voice (*"Four... inches."*). Works for real via free-fall accelerometer drops, hold-and-release pebble drop timer ($T = \sqrt{2d/g} + d/c$), and mic acoustic pebble drop.
- **Is It My Birthday?** (`./birthday/`) — Portrait iOS 3.x steel-blue `UINavigationBar`, pinstripe grouped UI, and dark-bezeled 2-column `UIDatePicker` spinning drum (always starting at `January 1`) with Rust-synthesized mechanical tick clicks and deadpan result readout.

**Live demo (GitHub Pages):** <https://pngdeity.github.io/one-bad-app/>

## Architecture

```
crates/
  hole-core/   # Pure Rust: free-fall & pebble kinematics, acoustic detector, Klatt formant TTS
  suite-core/  # Pure Rust: iScale spring physics + crunch SFX, Birthday logic + picker tick SFX
  hole-wasm/   # wasm-bindgen bridge compiling all core engines to one tiny WASM binary
web/           # Shared Vite + TypeScript multi-page static suite (SpringBoard launcher + 4 apps)
android/       # Thin native Kotlin shell for Pixel 10 (WebViewAssetLoader, 400 Hz IMU, haptics)
scripts/
  build-web.sh # Builds WASM -> Vite multi-page web/dist -> syncs into android/app/src/main/assets/www
```

Scaffolded with the `pngdeity/template` Copier template (CI workflows, formatting, lint configs, task tracking).

## Hidden Controls

Every app keeps zero extraneous chrome on screen by default. Open the hidden settings drawer via:
- **Triple-tap** anywhere on the screen
- **Long-press (600 ms)** in the top-left corner
- Press **`M`**, **`Esc`**, or **`?`** on keyboard (or tap **`(i)`** in *Is It My Birthday?*)

All apps also support URL query parameters for static webpage embeds:
- `?frame=iphone` — wraps the app in a classic iPhone bezel (coral bumper case on *iBeltBuckle*)
- `?badge=1` — displays the sketch's lower-third status overlay card

## Local Build & Verification

All external packages install locally to this workspace (`node_modules/`, Cargo `target/`).

```bash
# Rust checks & unit tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build WASM + static 5-page web suite + sync Android assets
./scripts/build-web.sh

# Web lint & tests
npx biome check .
npm test
```

## Android Build & Obtainium (Pixel 10)

Each of the 4 apps builds as its own standalone Android APK (`com.onebadapp.{hole,iscale,ibeltbuckle,birthday}`) with its own adaptive launcher icon and native launch theme. Pushing a `v*` tag triggers [`.github/workflows/android-release.yml`](.github/workflows/android-release.yml) and attaches all 4 APKs to a GitHub Release.

### Install via Obtainium

In **Obtainium** → **Add App**, paste `https://github.com/pngdeity/one-bad-app` and set the **Filter APKs by regular expression** field for each app:

| App | Package ID | Obtainium APK Regex Filter |
| --- | --- | --- |
| How Deep Is This Hole? | `com.onebadapp.hole` | `how-deep-is-this-hole-.*\.apk` |
| iScale | `com.onebadapp.iscale` | `iscale-.*\.apk` |
| iBeltBuckle | `com.onebadapp.ibeltbuckle` | `ibeltbuckle-.*\.apk` |
| Is It My Birthday? | `com.onebadapp.birthday` | `is-it-my-birthday-.*\.apk` |

*(Initial releases use Gradle's ephemeral debug signing config because Android rejects literally unsigned APKs.)*

### Build Locally

After running `./scripts/build-web.sh`, open `android/` in Android Studio or run:

```bash
gradle -p android assembleHoleRelease assembleIscaleRelease assembleIbeltbuckleRelease assembleBirthdayRelease
```

`syncWebAssets` copies `web/dist/` into `assets/www/` automatically before `preBuild`.

## License

MIT — see [LICENSE](LICENSE).
