# LTFishing Rust Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite LTFishing from a 2,094-LOC Python/Tkinter/OpenCV desktop tool (200.7 MB `cx_Freeze` bundle) into a standalone Pure Rust Windows x64 executable (`LTFishing.exe`) preserving 100% of active runtime behavior while removing dead code and fixing Tkinter thread-safety issues.

**Architecture:** Organize a 3-crate Cargo workspace under `rust/`: `ltfishing-core` (pure deterministic crypto, settings migration, BGR pixel vision, coordinate scaling, cross-chunk pattern scanning, and trait-abstracted fishing FSM), `ltfishing-win` (Windows Win32 process discovery, `VirtualQueryEx`/`ReadProcessMemory` scanner, GDI `PrintWindow` capture, and `SendMessageW` clicker), and `ltfishing-app` (`boot` version check + `eframe`/`egui` 470×490 UI with `mpsc` worker communication + single-exe UAC/icon packaging). Verify `ltfishing-core` against Golden Characterization Fixtures exported from the existing Python implementation before moving to live Win32 integration and UI.

**Tech Stack:** Rust stable (`x86_64-pc-windows-msvc`), `windows` (Win32 APIs), `eframe` / `egui` (`glow` backend), `rsa` + `sha2` + `aes-gcm` + `base64`, `ureq`, `serde` + `serde_json`, `sysinfo`, `winreg`, `winresource`.

**Spec:** [DECISIONS.md](file:///d:/LDPlayer/LTFishing/rust/DECISIONS.md), [GLOSSARY.md](file:///d:/LDPlayer/LTFishing/rust/GLOSSARY.md), [MAP.md](file:///d:/LDPlayer/LTFishing/rust/MAP.md).

## Global Constraints

- Target platform: Windows 10/11 64-bit (`x86_64-pc-windows-msvc`) using existing Visual Studio 2022 Community VC++ tools.
- Keep `src/` Python codebase untouched and read-only as the reference baseline until user approves cutover (ADR-001).
- Zero OpenCV, NumPy, Pillow, or Python runtime dependencies in the Rust build (ADR-001, ADR-003).
- Enforce `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` at every Wave gate (ADR-005).
- Zero `unwrap()`, `expect()`, or `panic!` on fallible runtime paths; propagate `Result` or return safe defaults. Every `unsafe` Win32 FFI block must be minimal, isolated in `ltfishing-win` / `ltfishing-app::boot`, and carry an explicit `// SAFETY:` comment (ADR-005).
- Preserve all Vietnamese UI copy, error messages, window dimensions (`470x490`), pink background (`#efa7b5`), rarity colors, and UAC `requireAdministrator` elevation (ADR-002, ADR-006).
- Match Python `math.ceil(x)` and `int(round(x))` (banker's rounding: ties to even) in all coordinate and crop calculations.
- Mandatory user checkpoints after Wave 1, Wave 2, and Wave 3; update `rust/MAP.md` as each unit finishes.

## Review Focus

1. **Crypto wire parity (`pycryptodome` vs Rust `rsa`/`aes-gcm`)**: `TranscryptService.py` uses `PKCS1_OAEP(SHA256)` for both digest and MGF1, `RSAEncryptBytes` base64-encodes raw bytes *before* RSA encryption (and base64-encodes ciphertext), and `AESEncrypt` appends the 16-byte GCM tag to ciphertext before base64 — pinned by Task 1.2 against `rust/fixtures/crypto_vectors.json`.
2. **Cross-chunk pattern boundary & deduplication**: A 14-byte pattern straddling the `64 MB` chunk boundary (`overlap = 14`) or sitting completely inside the overlap window must be matched **exactly once** (never missed, never duplicated) — pinned by Task 1.4 (`test_cross_chunk_boundary_and_no_duplicates`).
3. **Coordinate & DPI rounding / bounds clamping**: Python uses `math.ceil(x * scale)` and `int(round(...))` (ties-to-even) plus clamping `newX`/`newY`/`newW`/`newH` on tiny or resized emulator viewports (`img_w`, `img_h`) — pinned by Task 1.3 (`test_banker_rounding_and_tiny_frame_clamping`).
4. **Legacy `LETONG` pickle migration edge cases**: Handle valid protocol 5 `SHORT_BINUNICODE` pickle (`198` bytes), missing file, truncated/corrupted binary, and out-of-range rod slot (`0`, `19`, `-1`, non-numeric) safely defaulting to `1` — pinned by Task 1.1 (`test_legacy_letong_migration_cases`).
5. **Fishing FSM transitions, timeouts & cancellation**: `failed_count == 3` triggers `solve_problem`, `failed_count == 5` emits `'Lỗi thả cần 5 lần'` and stops, `state == 9` executes `store_fish` on first arrival vs card/popup/trash fallback on repeats, `store_fish` 5-second timeout calls `tap_store_button` and exits cleanly, and `stop_flag` interrupts waits immediately without deadlock — pinned by Task 1.5 (`test_fsm_failure_thresholds_and_timeouts`).

---

## Workspace File Map

```text
d:\LDPlayer\LTFishing\
├── .gitignore                              (update in Task 0.1: add rust/target/)
├── rust/
│   ├── Cargo.toml                          (workspace manifest)
│   ├── DECISIONS.md                        (existing spec)
│   ├── GLOSSARY.md                         (existing spec)
│   ├── MAP.md                              (existing spec)
│   ├── fixtures/                           (generated read-only by Task 0.2)
│   │   ├── crypto_vectors.json
│   │   ├── vision_vectors.json
│   │   ├── click_vectors.json
│   │   ├── pattern_vectors.json
│   │   └── letong_sample.bin
│   ├── scripts/
│   │   └── export_fixtures.py              (Task 0.2)
│   └── crates/
│       ├── ltfishing-core/
│       │   ├── Cargo.toml
│       │   ├── src/
│       │   │   ├── lib.rs
│       │   │   ├── config.rs               (Task 1.1)
│       │   │   ├── settings.rs             (Task 1.1)
│       │   │   ├── crypto.rs               (Task 1.2)
│       │   │   ├── emu.rs                  (Task 1.1)
│       │   │   ├── vision.rs               (Task 1.3)
│       │   │   ├── coords.rs               (Task 1.3)
│       │   │   ├── pattern.rs              (Task 1.4)
│       │   │   ├── timer.rs                (Task 1.5)
│       │   │   └── fsm.rs                  (Task 1.5)
│       │   └── tests/
│       │       └── golden_fixtures.rs      (Tasks 1.2, 1.3, 1.4)
│       ├── ltfishing-win/
│       │   ├── Cargo.toml
│       │   ├── src/
│       │   │   ├── lib.rs
│       │   │   ├── process.rs              (Task 2.1)
│       │   │   ├── memory.rs               (Task 2.2)
│       │   │   ├── capture.rs              (Task 2.3)
│       │   │   └── click.rs                (Task 2.4)
│       │   └── examples/
│       │       └── probe_emu.rs            (Task 2.5)
│       └── ltfishing-app/
│           ├── Cargo.toml
│           ├── build.rs                    (Task 3.3)
│           ├── app.manifest                (Task 3.3)
│           └── src/
│               ├── main.rs                 (Task 3.1, 3.2, 3.3)
│               ├── boot.rs                 (Task 3.1)
│               └── ui.rs                   (Task 3.2)
```

---

## Wave 0 — Toolchain Setup & Golden Fixtures

### Task 0.1: Install Rust Stable MSVC & Scaffold Cargo Workspace

**Files:**
- Modify: `d:\LDPlayer\LTFishing\.gitignore`
- Create: `d:\LDPlayer\LTFishing\rust\Cargo.toml`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\Cargo.toml`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\Cargo.toml`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\lib.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\Cargo.toml`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\main.rs`

**Interfaces:**
- Produces: Compilable Cargo workspace with 3 member crates (`ltfishing-core`, `ltfishing-win`, `ltfishing-app`) targeting `x86_64-pc-windows-msvc`.

- [ ] **Step 1: Install Rust toolchain (`rustup` + `stable-x86_64-pc-windows-msvc` + `rustfmt` + `clippy`)**

Run:
```powershell
winget install -e --id Rustlang.Rustup --accept-package-agreements --accept-source-agreements
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
rustup default stable-x86_64-pc-windows-msvc
rustup component add rustfmt clippy
rustc --version; cargo --version; cargo clippy --version; cargo fmt --version
```
Expected: All 4 tools print versions cleanly with `msvc` host triple and exit code 0.

- [ ] **Step 2: Create workspace `rust/Cargo.toml` and minimal crate stubs**

Define `[workspace]` (`resolver = "2"`, members `crates/ltfishing-core`, `crates/ltfishing-win`, `crates/ltfishing-app`), `[workspace.package]` (`edition = "2021"`, `version = "3.1.0"`), `[workspace.dependencies]` (`serde`, `serde_json`, `thiserror`, `rsa`, `sha2`, `aes-gcm`, `base64`, `ureq`, `windows`, `eframe`, `egui`, `sysinfo`, `winreg`, `winresource`), and `[profile.release]` (`lto = true`, `codegen-units = 1`, `strip = true`, `opt-level = "z"`). Add `rust/target/` to `.gitignore`.

- [ ] **Step 3: Verify empty workspace builds and passes fmt/clippy**

Run:
```powershell
cargo fmt --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --check
cargo clippy --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace
```
Expected: Exit code 0 with zero warnings.

- [ ] **Step 4: Commit**

```powershell
git add .gitignore rust/Cargo.toml rust/crates/
git commit -m "chore(rust): scaffold cargo workspace for LTFishing migration"
```

---

### Task 0.2: Export Golden Characterization Fixtures from Python (`src/`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\scripts\export_fixtures.py`
- Create: `d:\LDPlayer\LTFishing\rust\fixtures\crypto_vectors.json`
- Create: `d:\LDPlayer\LTFishing\rust\fixtures\vision_vectors.json`
- Create: `d:\LDPlayer\LTFishing\rust\fixtures\click_vectors.json`
- Create: `d:\LDPlayer\LTFishing\rust\fixtures\pattern_vectors.json`
- Create: `d:\LDPlayer\LTFishing\rust\fixtures\letong_sample.bin`

**Interfaces:**
- Consumes: `src/applicationProperties.py`, `src/TranscryptService.py`, `src/util.py`, `src/ImageServiceWin.py`, `src/ClickService.py`, `src/ProcessService.py`, `src/LETONG`.
- Produces: Deterministic JSON & binary fixtures consumed by `ltfishing-core` tests.

- [ ] **Step 1: Write `rust/scripts/export_fixtures.py` (imports `src/` read-only)**

Script must export:
1. `crypto_vectors.json`: 3 encrypted payload envelopes (`encryptRequest(...)` outputs + expected plaintext JSON dicts, including Unicode Vietnamese strings), plus version comparison cases (`("3.1.0", "3.1.0") -> false`, `("3.1.0", "3.2.0") -> true`, `("3.1.0", "3.1.1") -> true`, `("3.1.0", "2.9.9") -> false`, `("3.1.0", "3.10.0") -> true`).
2. `vision_vectors.json`: synthetic BGR frames (1280×720 and scaled e.g. 960×540, 1281×721) exercising exact `cropImg` dimensions/offsets and all 13 `ImageServiceWin` boolean checks + `storeFish` rarity color classification (`White`, `Green`, `Blue`, `Purple`, `Vvip`, `Trash`, `Card`).
3. `click_vectors.json`: expected `(new_x, new_y)` client coordinates for both `LD` and `MEMU` across `(1280, 720)`, `(960, 540)`, `(1600, 900)`, `(1279, 719)` and all 18 inventory slots.
4. `pattern_vectors.json`: synthetic memory buffers (hex/base64) with patterns at start, middle, overlap boundary, and non-matching suffix, with expected `match + 238` addresses.
5. `letong_sample.bin`: verbatim copy of `src/LETONG` (198 bytes).

- [ ] **Step 2: Run `export_fixtures.py` and verify generated outputs**

Run:
```powershell
python d:\LDPlayer\LTFishing\rust\scripts\export_fixtures.py
Get-ChildItem d:\LDPlayer\LTFishing\rust\fixtures | Select-Object Name, Length
```
Expected: All 5 fixture files exist with non-zero byte counts; `git diff src/` is empty.

- [ ] **Step 3: Commit**

```powershell
git add rust/scripts/export_fixtures.py rust/fixtures/
git commit -m "test(rust): export python golden characterization fixtures"
```

---

## Wave 1 — Pure Core (`ltfishing-core`)

### Task 1.1: Config Constants, Emulator Model & Settings Migration (`LETONG` → `settings.json`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\config.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\emu.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\settings.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`

**Interfaces:**
- Produces:
  - `config`: `APP_NAME`, `BASE_URL`, `VERSION_URL`, `LANDING_PAGE_URL`, `VERSION`, `BAD_VERSION`, `FACEBOOK_SUPPORT_URL`, `PRIVATE_KEY_PEM`, `PUBLIC_KEY_PEM` (verbatim from `src/applicationProperties.py`).
  - `emu`: `pub enum EmuType { Ld, Memu }`, `pub struct EmuProcess { pub display_name: String, pub create_time: f64, pub emu_type: EmuType, pub headless_pid: Option<u32>, pub hwnd: Option<isize>, pub render_hwnd: Option<isize> }`.
  - `settings`:
    - `pub struct Settings { pub rod_position: u8 }` (`Default` => `1`)
    - `pub fn parse_legacy_letong(bytes: &[u8]) -> Option<u8>`
    - `pub fn load_settings(settings_path: &Path, legacy_letong_path: Option<&Path>) -> Settings`
    - `pub fn save_settings(settings_path: &Path, settings: &Settings) -> Result<(), SettingsError>`

- [ ] **Step 1: Write failing unit tests in `settings.rs` (including Review Focus #4)**

Tests to include:
- `test_legacy_letong_migration_cases`:
  1. Valid `include_bytes!("../../../fixtures/letong_sample.bin")` -> `Some(1)`.
  2. Valid protocol 5 pickle with 14th token `"18"` -> `Some(18)`.
  3. Out-of-range 14th token (`"0"`, `"19"`, `"-1"`, `"abc"`) -> `None`.
  4. Corrupted/truncated pickle bytes -> `None`.
  5. `load_settings` prefers existing `settings.json` over `LETONG`; migrates from `LETONG` when `settings.json` is absent; defaults to `rod_position = 1` when both are missing or corrupt.
- `test_save_and_reload_settings_roundtrip`: saves `rod_position = 7` to temp dir and reloads `7`; clamps out-of-range `0`/`25` to `1..=18`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core settings`
Expected: FAIL (module `settings` not defined).

- [ ] **Step 3: Implement `config.rs`, `emu.rs`, and `settings.rs`**

In `parse_legacy_letong(bytes: &[u8]) -> Option<u8>`: scan the Python pickle protocol 5 frame (`\x80\x05...`) for `SHORT_BINUNICODE` (`0x8c`, 1-byte length) or `BINUNICODE` (`0x8d`, 4-byte LE length) or fallback UTF-8 token scanning; split ASCII whitespace; parse index `13` (14th item) as `u8`; accept only `1..=18`. Export modules in `lib.rs`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core`
Expected: PASS (all `settings` tests green).

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-core/
git commit -m "feat(core): add config constants, emulator model, and LETONG settings migration"
```

---

### Task 1.2: Crypto & Version Comparison (`crypto.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\crypto.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\tests\golden_fixtures.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`

**Interfaces:**
- Consumes: `config::{VERSION, PRIVATE_KEY_PEM, PUBLIC_KEY_PEM}` (Task 1.1).
- Produces:
  - `pub fn is_new_version_released(current: &str, latest: &str) -> bool`
  - `pub fn rsa_decrypt_string(b64_ciphertext: &str, private_key_pem: &str) -> Result<String, CryptoError>`
  - `pub fn rsa_encrypt_bytes(plain_bytes: &[u8], public_key_pem: &str) -> Result<String, CryptoError>`
  - `pub fn aes_gcm_decrypt(key: &[u8], iv: &[u8], b64_ciphertext_and_tag: &str) -> Result<String, CryptoError>`
  - `pub fn aes_gcm_encrypt(key: &[u8], iv: &[u8], plaintext: &str) -> Result<String, CryptoError>`
  - `pub fn decrypt_response_json(response_json: &str) -> Result<serde_json::Value, CryptoError>`
  - `pub fn encrypt_request(plaintext: &str) -> Result<serde_json::Value, CryptoError>`

- [ ] **Step 1: Write failing golden fixture tests in `tests/golden_fixtures.rs` (Review Focus #1)**

Tests:
- `test_version_comparison_against_python_vectors`: assert every `(current, latest, expected)` tuple in `fixtures/crypto_vectors.json` matches `is_new_version_released`.
- `test_decrypt_python_envelopes`: decrypt all 3 envelopes generated by Python `util.encryptRequest` in `fixtures/crypto_vectors.json` using `decrypt_response_json` and assert exact `serde_json::Value` equality (including Vietnamese UTF-8 characters).
- `test_rust_encrypt_decrypt_roundtrip`: call `encrypt_request` then `decrypt_response_json` and assert roundtrip equality.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core --test golden_fixtures`
Expected: FAIL (`crypto` module missing).

- [ ] **Step 3: Implement `crypto.rs` matching `pycryptodome` wire format**

Important implementation rules pinned to `src/TranscryptService.py` & `src/util.py`:
- Parse PKCS#8 `PRIVATE_KEY_PEM` via `rsa::pkcs8::DecodePrivateKey` and SPKI `PUBLIC_KEY_PEM` via `rsa::pkcs8::DecodePublicKey`.
- `Oaep::<sha2::Sha256>::new()` matches `PKCS1_OAEP.new(key, hashAlgo=SHA256)`.
- `rsa_encrypt_bytes` base64-encodes `plain_bytes` first, then RSA-OAEP encrypts the ASCII base64 bytes, then base64-encodes the ciphertext (mirroring `TranscryptService.RSAEncryptBytes` & `util.decryptResponse` which double-decodes).
- `aes_gcm_decrypt` base64-decodes input, splits last 16 bytes as GCM tag (`raw[..len-16]`, `raw[len-16..]`), decrypts with 32-byte key (`Aes256Gcm`) and 12-byte nonce (`iv`).
- `is_new_version_released` splits on `.`, parses integers lexicographically (`Vec<u64>`), returns `false` on malformed version strings (never panics).

- [ ] **Step 4: Run test to verify pass**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core --test golden_fixtures`
Expected: PASS (100% vector parity with Python).

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-core/
git commit -m "feat(core): implement RSA-OAEP/AES-GCM crypto and version check with Python parity"
```

---

### Task 1.3: Pure BGR Vision & Coordinate Scaling (`vision.rs`, `coords.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\vision.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\coords.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\tests\golden_fixtures.rs`

**Interfaces:**
- Consumes: `emu::EmuType` (Task 1.1).
- Produces:
  - `vision`:
    - `#[derive(Copy, Clone, Debug, Eq, PartialEq)] pub struct BgrColor(pub [u8; 3]);`
    - `pub enum FishRarity { White, Green, Blue, Purple, Vvip, Big, Trash }`
    - `pub struct BgrFrame { pub width: u32, pub height: u32, pub data: Vec<u8> }` (`width * height * 3` bytes BGR)
    - `pub fn banker_round_i32(v: f64) -> i32` (matches Python `round()` ties-to-even)
    - `pub fn color_match(pixel: BgrColor, target: BgrColor, tol: u8) -> bool`
    - `pub fn from_bgra_cropped(bgra: &[u8], buf_w: u32, buf_h: u32, crop_left: u32, crop_top: u32, crop_right: u32, crop_bot: u32) -> Result<BgrFrame, VisionError>`
    - Methods on `BgrFrame`: `crop(&self, x: i32, y: i32, w: i32, h: i32) -> Option<BgrFrame>`, `pixel(&self, x: u32, y: u32) -> Option<BgrColor>`, `is_popup_fish(&self) -> bool`, `is_vvip_type(&self) -> bool`, `is_crowned(&self) -> bool`, `is_in_closeable_screen(&self) -> bool`, `is_popup_appear(&self) -> bool`, `is_trash(&self) -> bool`, `is_card(&self) -> bool`, `is_opening_card(&self) -> bool`, `is_balo_appear(&self) -> bool`, `classify_fish(&self, is_big_fish: bool) -> FishClassification` (`Trash`, `Card`, `Rarity(FishRarity)`).
  - `coords`:
    - `pub struct LogicalPoint { pub x: i32, pub y: i32 }`
    - `pub enum ClickAction { Fishing, Jump, Store, Repair, OkOpenCard, OpenCard, OpenAllCard, OpenBalo, CloseBalo, ClosePopup, InventorySlot(u8) }`
    - `pub fn scale_click(emu_type: EmuType, win_w: u32, win_h: u32, pt: LogicalPoint) -> (i32, i32)`
    - `pub fn action_point(action: ClickAction) -> Option<LogicalPoint>`

- [ ] **Step 1: Write failing unit & golden fixture tests (Review Focus #3)**

Add to `tests/golden_fixtures.rs` and `vision.rs`/`coords.rs` unit tests:
- `test_vision_against_python_vectors`: verify every crop dimension and boolean predicate (`is_popup_fish`, `is_trash`, `is_card`, `is_opening_card`, `is_popup_appear`, `is_balo_appear`, `is_crowned`, `classify_fish`) against `fixtures/vision_vectors.json`.
- `test_click_scaling_against_python_vectors`: verify every `(emu_type, win_w, win_h, x, y)` and inventory slot `1..=18` matches `fixtures/click_vectors.json`.
- `test_banker_rounding_and_tiny_frame_clamping`: test `banker_round_i32(2.5) == 2`, `banker_round_i32(3.5) == 4`, `banker_round_i32(0.5) == 0`, and `BgrFrame` with tiny dimensions (`10x10`, `0x0`) returns safe clamped crops or `false` without panicking or out-of-bounds panic.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core vision`
Expected: FAIL (`vision`/`coords` modules missing).

- [ ] **Step 3: Implement `vision.rs` and `coords.rs`**

Pin exact logic from `src/ImageServiceWin.py` and `src/ClickService.py`:
- `crop`: `scale_x = img_w / 1280.0`, `scale_y = img_h / 720.0`; `new_x = (x * scale_x).ceil() as usize` clamped to `0..=(img_w - 1)`; `new_w = ((w * scale_x).ceil() as usize).max(1)` clipped to `img_w - new_x`.
- `is_popup_fish`: crop `(1200, 170, 9, 9)`, check all pixels in row 0 match `FISH_POPUP_WHITE` (`tol=5`).
- `classify_fish`: check `is_trash()` -> `Trash`, `is_card()` -> `Card`, else crop `(1024, 262, 9, 9)`: if `is_big_fish` -> `Big`, else if `is_vvip_type()` -> `Vvip`, else center pixel `(4, 4)` (fallback `(0, 0)`) checked against `PURPLE` (`tol=20`), `BLUE` (`tol=20`), `GREEN` (`tol=20`), else `White`.
- `scale_click`: `new_x = ((pt.x as f64) * (win_w as f64 / 1280.0)).ceil() as i32 + offset_x`, `new_y = ... + offset_y` (`Memu: (+1, +32)`, `Ld: (0, 0)`).

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-core/
git commit -m "feat(core): implement pure BGR pixel vision and 1280x720 coordinate scaling"
```

---

### Task 1.4: Chunked Wildcard RAM Pattern Scanner (`pattern.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\pattern.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\tests\golden_fixtures.rs`

**Interfaces:**
- Produces:
  - `pub const PATTERN_PREFIX: [u8; 6] = [0x20, 0x41, 0xCD, 0xCC, 0x4C, 0x3E];`
  - `pub const PATTERN_SUFFIX: [u8; 2] = [0x00, 0x00];`
  - `pub const PATTERN_LEN: usize = 14;`
  - `pub const OFFSET_BALO: usize = 238;`
  - `pub const DEFAULT_CHUNK_SIZE: usize = 64 * 1024 * 1024;`
  - `pub struct MemoryRegion { pub base: usize, pub size: usize, pub protect: u32 }`
  - `pub trait MemoryReader { fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize; }`
  - `pub fn scan_bytes_for_balo(base_addr: usize, data: &[u8]) -> Vec<usize>`
  - `pub fn scan_regions_chunked<R: MemoryReader>(reader: &R, regions: &[MemoryRegion], chunk_buf: &mut [u8]) -> Vec<usize>`

- [ ] **Step 1: Write failing tests in `pattern.rs` and `tests/golden_fixtures.rs` (Review Focus #2)**

Tests:
- `test_pattern_vectors_against_python`: verify `fixtures/pattern_vectors.json`.
- `test_cross_chunk_boundary_and_no_duplicates`: use a small `chunk_buf` (e.g., 64 bytes) and place 3 patterns: (a) starting at index 58 and crossing chunk 1→2 boundary (`58 + 14 = 72 > 64`), (b) sitting completely inside the 14-byte overlap window (`step = chunk_size - 14`), and (c) at the end of the region (`reg_size - 14`). Assert all 3 addresses (`addr + OFFSET_BALO`) are returned sorted with **zero duplicates** and zero missed matches.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core pattern`
Expected: FAIL (`pattern` module missing).

- [ ] **Step 3: Implement `pattern.rs`**

In `scan_regions_chunked`: assert/guard `chunk_buf.len() > PATTERN_LEN`; advance `cur += chunk_size - PATTERN_LEN`; deduplicate or only record matches whose start index `idx` is `< valid_step` (on non-final chunks, or `results.sort_unstable(); results.dedup();` after scanning all regions) so an overlap-window hit is never emitted twice.

- [ ] **Step 4: Run test to verify pass**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-core/
git commit -m "feat(core): implement chunked wildcard pattern scanner with overlap deduplication"
```

---

### Task 1.5: Fishing Finite State Machine & Timer (`fsm.rs`, `timer.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\timer.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\fsm.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-core\src\lib.rs`

**Interfaces:**
- Consumes: `coords::ClickAction`, `vision::{BgrFrame, FishClassification, FishRarity}` (Task 1.3).
- Produces:
  - `timer`: `pub fn format_online_time(seconds: u64) -> String`
  - `fsm`:
    - `pub trait EmulatorBackend { fn capture_frame(&mut self) -> Result<BgrFrame, String>; fn click(&mut self, action: ClickAction) -> Result<(), String>; fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String>; fn read_i32(&self, addr: usize) -> Result<i32, String>; }`
    - `pub trait Clock { fn sleep(&self, dur: Duration); fn now(&self) -> Instant; }`
    - `pub struct FishingStats { pub success_count: u32, pub fail_count: u32, pub white_count: u32, pub green_count: u32, pub blue_count: u32, pub purple_count: u32, pub vvip_count: u32, pub big_count: u32 }`
    - `pub enum UiEvent { ConnectionStatus(String), FishStatus(String), Stats(FishingStats), Stopped }`
    - `pub struct FishingEngine { ... }`
    - Methods: `pub fn locate_balo(&mut self, backend: &mut dyn EmulatorBackend, clock: &dyn Clock, rod_slot: u8, emit: &mut dyn FnMut(UiEvent)) -> Result<usize, String>`, `pub fn run_loop(&mut self, backend: &mut dyn EmulatorBackend, clock: &dyn Clock, balo_addr: usize, stop_flag: &AtomicBool, emit: &mut dyn FnMut(UiEvent))`

- [ ] **Step 1: Write failing unit tests in `timer.rs` and `fsm.rs` (Review Focus #5)**

Tests:
- `test_format_online_time`: `0 -> "00:00:00"`, `59 -> "00:00:59"`, `3661 -> "01:01:01"`, `360000 -> "100:00:00"`.
- `test_locate_balo_disambiguation_and_rod_equip`: mock backend returning 3 candidates (`0x1000`, `0x2000`, `0x3000`), where only `0x2000` toggles `300 -> 0 -> 300`; assert `0x2000` is chosen, rod slot clicked if `offsetRod == 0`, and failure message `'Hãy mở màn hình chứa chấm than !'` if balo icon missing.
- `test_fsm_failure_thresholds_and_timeouts`:
  1. `state == 0` repeated: at `failed_count == 3` calls `capture_frame` (`solve_problem`), at `failed_count == 5` emits `FishStatus("Lỗi thả cần 5 lần")` and exits loop.
  2. `state == 9` first arrival invokes `store_fish`, increments rarity counter (`White`/`Green`/`Blue`/`Purple`/`Vvip`/`Big`), and on subsequent `state == 0` increments `success_count`.
  3. `state == 8` and `state == 12` followed by `state == 0` increment `fail_count`.
  4. `store_fish` 5-second timeout calls `ClickAction::Store` and returns without hanging.
  5. Setting `stop_flag` mid-loop terminates cleanly and emits `UiEvent::Stopped`.
  6. States `1, 3, 4, 5, 6, 7, 11, 15, 16, 17, 18, 20, 24, 25` emit exact Vietnamese status strings and clicks from `GLOSSARY.md`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core fsm`
Expected: FAIL (`fsm`/`timer` modules missing).

- [ ] **Step 3: Implement `timer.rs` and `fsm.rs`**

Use `std::time::{Duration, Instant}` via `Clock` trait so unit tests run in milliseconds with a deterministic fake clock (no real sleeping in tests). Preserve exact delays (`DELAY = 300ms`, `DELAY_LONGER = 600ms`, `POLL_INTERVAL = 40ms`, `STORE_WAIT_TIMEOUT = 5s`, `STATE_20_SLEEP = 5s`). Check `stop_flag` before/during long sleeps (`chunked sleep` every `50ms` when `stop_flag` is checked) so stopping the bot responds immediately.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core`
Expected: PASS.

- [ ] **Step 5: Checkpoint 1 — Run full Wave 1 verification gate & update `MAP.md`**

Run:
```powershell
cargo fmt --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --check
cargo clippy --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-core
```
Expected: 100% pass, zero warnings. Update Wave 0 & Wave 1 rows in `rust/MAP.md` to `done`, commit, and **STOP to present Checkpoint 1 report to user for approval**.

---

## Wave 2 — Windows & Emulator Layer (`ltfishing-win`)

### Task 2.1: LDPlayer & MEmu Process Discovery (`process.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\process.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\Cargo.toml`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\lib.rs`

**Interfaces:**
- Consumes: `ltfishing_core::emu::{EmuProcess, EmuType}` (Task 1.1).
- Produces:
  - `pub struct EmuInventory { pub emus: Vec<EmuProcess>, pub headless: Vec<EmuProcess>, pub named_windows: Vec<EmuProcess> }`
  - `pub fn discover_emulators() -> EmuInventory`
  - `pub fn resolve_headless_pid(inv: &EmuInventory, emu_name: &str) -> Option<u32>`
  - `pub fn is_device_locked() -> bool`

- [ ] **Step 1: Write unit tests for pure parsing helpers in `process.rs`**

Test `parse_ldconsole_list2_line`, `parse_leidian_comment("--comment leidian2") -> Some(2)`, and `resolve_headless_pid` 3-tier fallback logic (direct `headless_pid` -> same `EmuType` creation-time index -> global index fallback).

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win process`
Expected: FAIL.

- [ ] **Step 3: Implement `process.rs` mirroring `src/ProcessService.py:14-329`**

Implement:
- `find_ldconsole_paths()`: running `dnplayer.exe` directory + Registry `HKCU\Software\XuanZhi`, `HKLM\SOFTWARE\XuanZhi`, `HKLM\SOFTWARE\WOW6432Node\XuanZhi` (`InstallDir`) + default `C:\LDPlayer` / `D:\LDPlayer` paths.
- `ldconsole.exe list2` with `Command::creation_flags(0x0800_0000)` (`CREATE_NO_WINDOW`) and timeout handling.
- `sysinfo` scan for `dnplayer.exe`, `memu.exe`, `*headless.exe` (`ld9boxheadless.exe`, `ldvboxheadless.exe`, `vboxheadless.exe`, `memuheadless.exe`), and `logonui.exe`.
- Win32 `EnumWindows` / `GetWindowThreadProcessId` / `GetWindowTextW` / `GetClassNameW` / `FindWindowExW` filtering `IGNORED_WINDOW_TITLES`, sorted ascending by `create_time`. All `unsafe` blocks documented with `// SAFETY:`.

- [ ] **Step 4: Run tests & clippy**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-win/
git commit -m "feat(win): implement LDPlayer and MEmu process/window discovery"
```

---

### Task 2.2: Win32 Memory Reader & Fishing Memory (`memory.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\memory.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\lib.rs`

**Interfaces:**
- Consumes: `ltfishing_core::pattern::{MemoryReader, MemoryRegion, scan_regions_chunked, DEFAULT_CHUNK_SIZE}` (Task 1.4).
- Produces:
  - `pub struct ProcessHandle { ... }` (RAII `CloseHandle` on `Drop`)
  - `impl ProcessHandle { pub fn open_read(pid: u32) -> Result<Self, WinError>; pub fn pid(&self) -> u32; pub fn read_i32(&self, addr: usize) -> Result<i32, WinError>; pub fn scan_balo_addresses(&mut self) -> Vec<usize>; }`
  - `pub struct FishingMemory<'a> { pub handle: &'a ProcessHandle, pub balo_addr: usize }`
  - `impl<'a> FishingMemory<'a> { pub fn fish_state(&self) -> Result<i32, WinError>; pub fn balo_state(&self) -> Result<i32, WinError>; pub fn is_not_holding_rod(&self) -> Result<bool, WinError>; }`

- [ ] **Step 1: Write unit test for region protection filter (`is_scannable_mbi`) & RAII error path**

Test `classify_mbi(state, protect)` matches `MEM_COMMIT (0x1000)`, rejects `PAGE_GUARD (0x100)` and `PAGE_NOACCESS (0x01)` / `0`, routes `0x40` to primary and `0x04` to fallback; test `ProcessHandle::open_read(0)` returns `Err` cleanly.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win memory`
Expected: FAIL.

- [ ] **Step 3: Implement `memory.rs`**

Open process with `PROCESS_VM_READ | PROCESS_QUERY_INFORMATION`; walk `0..0x7FFF_FFFF_0000` with `VirtualQueryEx`; reuse a single `Vec<u8>` (`64 * 1024 * 1024`) owned by `ProcessHandle` (allocated lazily on first scan) passed into `ltfishing_core::pattern::scan_regions_chunked`. Read offsets `0`, `324`, `549` as little-endian `i32`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-win/
git commit -m "feat(win): add RAII Win32 VirtualQueryEx/ReadProcessMemory scanner and FishingMemory"
```

---

### Task 2.3: GDI Screen Capture & Lock Screen Utilities (`capture.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\capture.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\lib.rs`

**Interfaces:**
- Consumes: `ltfishing_core::emu::{EmuProcess, EmuType}`, `ltfishing_core::vision::{BgrFrame, banker_round_i32, from_bgra_cropped}` (Task 1.1, 1.3).
- Produces:
  - `pub struct WinCapture { ... }`
  - `impl WinCapture { pub fn new(entry: Option<&EmuProcess>, emu_name: &str) -> Result<Self, WinError>; pub fn capture_screen(&mut self) -> Result<BgrFrame, WinError>; pub fn window_size(&self) -> (u32, u32); }`
  - `pub fn is_screen_capturable() -> bool`
  - `pub fn lock_workstation()`

- [ ] **Step 1: Write unit test for crop offset calculation (`compute_crop_bounds`)**

Test LDPlayer DPI crop offsets (`34 / scale`, `1 / scale`), MEmu crop offsets (`left=1, top=32`), and `render_hwnd` dynamic crop clamping.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win capture`
Expected: FAIL.

- [ ] **Step 3: Implement `capture.rs`**

Wrap `GetWindowDC`/`ReleaseDC`, `CreateCompatibleDC`/`DeleteDC`, and `CreateCompatibleBitmap`/`DeleteObject` in tiny RAII guard structs so GDI handles can **never** leak on early error return. Call `PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT /* 2 */)`, extract top-down/bottom-up `GetDIBits` (`biHeight = -h` for top-down BGRX matching `GetBitmapBits`), and crop directly via `from_bgra_cropped`. Implement `is_screen_capturable` via `GetDesktopWindow` + `BitBlt` (no Pillow needed) and `lock_workstation` via `LockWorkStation()`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-win/
git commit -m "feat(win): implement RAII GDI PrintWindow capture and workstation lock helpers"
```

---

### Task 2.4: Win32 Render Window Clicker (`click.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\click.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\src\lib.rs`

**Interfaces:**
- Consumes: `ltfishing_core::emu::{EmuProcess, EmuType}`, `ltfishing_core::coords::{ClickAction, action_point, scale_click}` (Task 1.1, 1.3).
- Produces:
  - `pub struct WinClicker { ... }`
  - `impl WinClicker { pub fn new(entry: Option<&EmuProcess>, emu_name: &str) -> Result<Self, WinError>; pub fn click_action(&mut self, action: ClickAction) -> Result<(), WinError>; pub fn click_logical(&mut self, x: i32, y: i32) -> Result<(), WinError>; }`

- [ ] **Step 1: Write unit test for `makelong(x, y)` & `parse_emu_name`**

Test `make_lparam(1020, 440)` bit packing (`((y as u32 & 0xFFFF) << 16) | (x as u32 & 0xFFFF)`) and `parse_emu_name("LDPlayer - LD")`, `parse_emu_name("(MEmu) - MEMU")`.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win click`
Expected: FAIL.

- [ ] **Step 3: Implement `click.rs` mirroring `src/ClickService.py`**

Implement `find_render_hwnd` (`RenderWindow` -> `subWin` -> any class `'TheRender'` -> first child -> parent), `_refreshMetricsIfNeeded` via `GetClientRect` (applying MEmu `(-39, -31)` adjustment if `hwnd == parent_hwnd`), and `SendMessageW(WM_LBUTTONDOWN, MK_LBUTTON)` -> `sleep(80ms)` -> `SendMessageW(WM_LBUTTONUP, 0)`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-win/
git commit -m "feat(win): implement Win32 SendMessage clicker targeting emulator render HWND"
```

---

### Task 2.5: Live Emulator Probe Example & Wave 2 Checkpoint

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-win\examples\probe_emu.rs`

**Interfaces:**
- Consumes: `ltfishing-win::{process, memory, capture, click}`, `ltfishing-core::vision::BgrFrame`.

- [ ] **Step 1: Write `examples/probe_emu.rs`**

Non-destructive read-only diagnostic CLI that: (1) lists discovered LDPlayer/MEmu instances and headless PIDs, (2) captures 1 frame from the first emulator and reports viewport resolution + `is_balo_appear()`, and (3) if `--scan` is passed (running as Administrator), runs `scan_balo_addresses` and prints elapsed scan time in ms and candidate count.

- [ ] **Step 2: Checkpoint 2 — Run workspace fmt, clippy, tests & build probe**

Run:
```powershell
cargo fmt --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --check
cargo clippy --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace
cargo build --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-win --example probe_emu
```
Expected: All pass with zero warnings. Update Wave 2 rows in `rust/MAP.md`, commit, and **STOP to report Wave 2 results (and optional live `probe_emu` check with the user) before Wave 3**.

---

## Wave 3 — Desktop App, UI & Packaging (`ltfishing-app`)

### Task 3.1: Boot Version Check & Native Dialogs (`boot.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\boot.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\Cargo.toml`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\main.rs`

**Interfaces:**
- Consumes: `ltfishing_core::config::{VERSION_URL, BAD_VERSION, LANDING_PAGE_URL}`, `ltfishing_core::crypto::{decrypt_response_json, is_new_version_released}`.
- Produces: `pub enum BootDecision { Proceed, Exit }` and `pub fn run_boot_check() -> BootDecision`.

- [ ] **Step 1: Write unit tests for `evaluate_version_payload`**

Test: (a) `name == "DEPRECATED"` -> `Deprecated`, (b) `tagName > VERSION` -> `UpdateAvailable`, (c) `tagName <= VERSION` -> `UpToDate`, (d) missing fields / malformed JSON -> `Proceed` (fail-open matching `src/boot.py`).

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-app boot`
Expected: FAIL.

- [ ] **Step 3: Implement `boot.rs`**

Perform GET `VERSION_URL` with `ureq` (`timeout = 2s`), call `decrypt_response_json`, show UTF-16 `MessageBoxW` (`'Không hỗ trợ'` / `'Tool không còn được hỗ trợ'` -> `Exit`; `'Phiên bản mới'` / `'Đã có phiên bản mới.\nBạn có muốn cập nhật không?'` `MB_YESNO` -> if `IDYES`, open `LANDING_PAGE_URL` via `ShellExecuteW` and return `Exit`). On any network/decrypt error, silently return `Proceed`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-app/
git commit -m "feat(app): implement boot version check with Win32 dialogs and fail-open"
```

---

### Task 3.2: `eframe`/`egui` Vietnamese Desktop UI & Worker Architecture (`ui.rs`)

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\ui.rs`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\main.rs`

**Interfaces:**
- Consumes: `ltfishing_core::{config, settings, fsm, timer, emu}`, `ltfishing_win::{process, memory, capture, click}`.
- Produces: `pub fn run_ui(exe_dir: PathBuf) -> Result<(), eframe::Error>`.

- [ ] **Step 1: Write unit test for `ShutdownTimerInput` & channel event handling**

Test `compute_shutdown_seconds(hours, mins, secs)` clamping/overflow safety and `AppState::apply_ui_event` updating counters and status labels cleanly on `UiEvent`.

- [ ] **Step 2: Run test to verify failure**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-app ui`
Expected: FAIL.

- [ ] **Step 3: Implement `ui.rs` preserving exact layout, colors, and Vietnamese labels**

Key requirements:
- Fixed inner window `470.0 × 490.0`, non-resizable, title `"LT Fishing"`, window icon decoded from `include_bytes!("../../../../src/assets/icons8-shark-lineal-color-96.ico")`, background `#efa7b5`.
- Load Windows font (`C:\Windows\Fonts\segoeui.ttf`, fallback `arial.ttf`) at startup into `egui::FontDefinitions` for crisp Vietnamese rendering.
- Top banner `"CREATED BY LE TONG"`; controls: `"Làm mới"`, emulator selector dropdown, `"Kết nối"`, `"Bắt đầu"`, `"Tạm dừng"`, `"Vị trí cần"` dropdown `1..=18` (loaded via `load_settings` with `LETONG` migration), `"Đặt lại"`, `"Khóa máy"`, `"Tắt máy"`, `"Báo lỗi"` (`ShellExecuteW` `FACEBOOK_SUPPORT_URL`).
- Timer `HH:MM:SS`, `"Thành công  N"`, `"Thất bại  N"`, 6 colored rarity counters (`#FFFFFF`, `#a8e464`, `#60c4dc`, `#e894ec`, `#bdb9fe`, `#FFD700`), `connection_info` & `fish_info` labels (`"Đang chờ..."`).
- Modal `"Shutdown Option"` (`"Tắt máy sau"`, `"Giờ"`, `"Phút"`, `"Giây"`, `"Xác nhận"` running `shutdown -s -t <secs>` with `CREATE_NO_WINDOW`, `"Xóa hẹn giờ"` running `shutdown -a`).
- Lock screen monitor (`is_device_locked` + `is_screen_capturable`).
- Worker threads (`connect`, `fishing` via `WinBackend` implementing `EmulatorBackend`) communicating exclusively over `mpsc::Receiver<UiEvent>` + `ctx.request_repaint()`, and saving `settings.json` on window close.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml -p ltfishing-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add rust/crates/ltfishing-app/
git commit -m "feat(app): implement thread-safe eframe/egui Vietnamese UI and worker loop"
```

---

### Task 3.3: Windows Packaging (UAC Manifest, Icon, Single Release `.exe`) & Checkpoint 3

**Files:**
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\build.rs`
- Create: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\app.manifest`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\Cargo.toml`
- Modify: `d:\LDPlayer\LTFishing\rust\crates\ltfishing-app\src\main.rs`

**Interfaces:**
- Produces: Single standalone `rust/target/release/LTFishing.exe` (`#![windows_subsystem = "windows"]`, shark icon embedded, UAC `requireAdministrator`).

- [ ] **Step 1: Add `app.manifest`, `build.rs` (`winresource`), and `#![windows_subsystem = "windows"]`**

Configure `build.rs` to embed `../../src/assets/icons8-shark-lineal-color-96.ico` and `app.manifest` (`<requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>`) on `CARGO_CFG_TARGET_OS == "windows"`. Set package binary name `[[bin]] name = "LTFishing"`.

- [ ] **Step 2: Build release executable & run full workspace verification gate**

Run:
```powershell
cargo fmt --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --check
cargo clippy --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --workspace
cargo build --manifest-path d:\LDPlayer\LTFishing\rust\Cargo.toml --release -p ltfishing-app
Get-Item d:\LDPlayer\LTFishing\rust\target\release\LTFishing.exe | Select-Object Name, Length
```
Expected: All checks pass with zero warnings; `LTFishing.exe` builds as a single standalone file (~3–8 MB vs 200.7 MB Python bundle).

- [ ] **Step 3: Checkpoint 3 — Update `MAP.md` and present final verification & cutover report**

Confirm `git status` shows `src/` untouched, update Wave 3 rows in `rust/MAP.md` to `done`, commit packaging files, and **present the release binary metrics + cutover checklist for user sign-off**.
