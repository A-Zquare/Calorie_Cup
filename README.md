# Calorie Cup 🍵

**Offline-first, Rust-first AI-powered personal nutrition and weight-loss companion for Android.**

> *"Don't force users to follow a perfect diet. Adapt the nutrition plan to their actual lifestyle."*

Calorie Cup helps users track food naturally (including South/North Indian everyday foods like dosa, idli, sambar, chutney, rice, chapathi, dal, and eggs), monitor calories and protein, maintain a healthy non-extreme deficit, track walking via Android Health Connect, manage tight daily food budgets, and receive smart adaptive meal/water/walk reminders.

---

## 1. Architecture & Technology Stack

- **Language & UI:** Rust + [Dioxus 0.7.10](https://dioxuslabs.com/) (`mobile` feature, reactive signals, custom SVG charts, light & dark themes)
- **Database:** Local SQLite via `rusqlite 0.44` (`bundled` + `backup`), normalized 12-table schema with foreign keys, indexes, transactions, and versioned migrations
- **Async & Networking:** `tokio 1.48` + `reqwest 0.13` (`rustls` TLS — zero OpenSSL cross-compile friction on Android)
- **AI (BYOK):** Groq-only initial provider behind an extensible `AIProvider` trait, supporting up to **3 independent Groq API keys** (`PrimaryFirst` or `RoundRobin` failover, `Retry-After` cooldowns, HTTP error classification, zero plaintext keys in SQLite/logs)
- **Android Native Bridge (`android/MainActivity.kt` + `src/native/android.rs`):** Minimal Kotlin + JNI bridge extending `WryActivity`:
  - **Android Keystore AES-256-GCM** encrypted credential storage for BYOK Groq keys (`filesDir/calorie_cup_keystore.enc`)
  - Local scheduled notifications (`NotificationCompat`, `AlarmManager`, `ReminderReceiver`, `POST_NOTIFICATIONS` permission)
  - Android Health Connect (`androidx.health.connect:connect-client:1.1.0`) for steps, walking distance, exercise sessions, and active calories burned, with automatic manual fallback

---

## 2. Project Structure

```text
Calorie_Cup/
├── Cargo.toml                  # Rust dependencies & mobile/desktop/web features
├── Dioxus.toml                 # Dioxus 0.7 Android config, permissions, Gradle deps
├── .env.example                # Local AI & DB configuration template
├── android/
│   └── MainActivity.kt         # Kotlin JNI bridge: Notifications + Health Connect
├── assets/
│   └── icons/icon.png          # App launcher icon
├── src/
│   ├── main.rs                 # Entry point + android_logger
│   ├── lib.rs                  # Library root for shared host tests & mobile binary
│   ├── app.rs                  # Root Dioxus shell, theme stylesheet, navigation, modals
│   ├── models/                 # Domain models (User, Nutrition, Food, Weight, Activity, AI, Notifications)
│   ├── core/
│   │   ├── nutrition/          # Mifflin-St Jeor BMR, TDEE, safe calorie floor & deficit, macro aggregation
│   │   ├── food/               # 48-item Indian staple seed DB + offline NL parser
│   │   ├── weight/             # Weekly rolling averages, monthly trends, plateau detection
│   │   ├── activity/           # Step/distance/calorie helpers, anti-double-counting, hydration
│   │   └── budget/             # Budget-aware & cooking-aware Indian meal recommendation engine
│   ├── database/               # SQLite connection, WAL mode, migrations, repositories, JSON export & backup
│   ├── ai/                     # AiProvider trait, Gemini, Groq, Proxy, prompts, validators, context builder
│   ├── notifications/          # Quiet hours, adaptive meal timings, snooze, redundant reminder suppression
│   ├── native/                 # NativeBridge trait + Android JNI bridge + desktop fallback
│   ├── services/               # AppService orchestrator & weekly/monthly analytics reports
│   ├── state/                  # Reactive Dioxus AppState context
│   ├── theme/                  # Light & Dark design tokens + CSS
│   ├── components/             # Reusable charts (SVG ring/line/bar), dashboard cards, review card, nav bar
│   ├── screens/                # Onboarding, Dashboard, Food & Budget, AI Coach, Progress, Profile, Settings
│   └── utils/                  # Date, formatting, numeric helpers
└── tests/
    └── core_and_db_tests.rs    # Unit & SQLite integration tests
```

---

## 3. Prerequisites & Verified Android Build Setup

Verified on Linux (`x86_64`) with:
- **Rust:** `1.101.0` (`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android`)
- **Dioxus CLI (`dx`):** `0.7.10` (must match `dioxus` crate version `0.7.10`)
- **JDK:** OpenJDK 21 (`JAVA_HOME`)
- **Android SDK:** `platforms;android-35`, `build-tools;35.0.1`, `platform-tools`
- **Android NDK:** `ndk;27.3.13750724` (`ANDROID_NDK_HOME`)

Set the environment variables before building:

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$HOME/Android/Sdk/platform-tools:$PATH"
export JAVA_HOME="$HOME/.gradle/jdks/eclipse_adoptium-21-amd64-linux.2"
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/27.3.13750724"
```

Verify your toolchain with:

```bash
dx doctor
```

---

## 4. Building, Testing, and Installing on Android

### Run Unit & Integration Tests (Host)

```bash
cargo test --test core_and_db_tests
```

### Build Android APK

For physical ARM64 Android devices (`aarch64-linux-android`):

```bash
dx bundle --android --target aarch64-linux-android --package-types apk
```

Or debug build:

```bash
dx build --android --target aarch64-linux-android
```

### Install on a Physical Android Device

Enable **USB Debugging** on your Android phone, connect via USB, verify `adb devices`, and run:

```bash
adb install -r target/dx/calorie_cup/debug/android/app/app/build/outputs/apk/debug/app-debug.apk
```

(Or `dx serve --android --target aarch64-linux-android` when a device is attached.)

---

## 5. AI BYOK Configuration & Security Limitations

- **Initial Provider:** Groq (`AIProvider` trait remains extensible for Gemini or OpenAI-compatible providers in future releases).
- **Up to 3 Independent Groq Keys:** Configure up to 3 API keys under **Profile → AI Settings (BYOK)** with Primary-first or Round-robin rotation, automatic failover on 429/401/5xx/timeouts, and per-key health indicators.
- **Android Keystore Encryption:** On Android devices, keys are encrypted via `AndroidKeyStore` (AES-256-GCM) and never stored in plaintext inside SQLite, `SharedPreferences`, or logs. After saving, only a masked preview (e.g. `gsk_••••1234`) is shown in the UI.
- **BYOK Security Limitations:** Because BYOK credentials reside on the user's own device (for personal use, without a Calorie Cup backend), anyone with root/debugger access to the unlocked device could inspect memory during live API calls, and users remain responsible for their own Groq quota/billing. Never commit `.env` or embed keys into source code or distributed APKs.
