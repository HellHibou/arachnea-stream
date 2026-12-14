# Arachnea Server

This directory is the Rust backend Cargo workspace. It contains the stream application backend, shared scraper primitives, DNS resolution, outbound HTTP helpers, and proxy routing crates.

## Crates

| Crate | Purpose |
| --- | --- |
| `arachnea-stream` | Backend executable crate, stream service facade, and Tauri application configuration/assets. |
| `arachnea-core` | Shared controller and persistence primitives, including generic REST and Tauri controller backends. |
| `arachnea-scrapyfy` | Generic YAML-driven scraper engine. |
| `arachnea-dns` | DNS resolver core with policy, cache, upstream transports, local records, blocklists, Smart DNS, DNSSEC-related features, recursive resolution, and optional UDP/TCP server support. |
| `arachnea-http` | Outbound HTTP client facade built on `rquest`, with optional Cloudflare-oriented engines such as Ghostwire, chaser-cf, and a Tauri/Wry solver path. |
| `arachnea-proxy` | Proxy routing core, proxy-chain support, outbound transports, egress pools, client connectors, and optional HTTP/HTTPS/SOCKS server listeners. |

## Runtime Assets

- `services/` contains source scraper configuration.
- `data/` contains local runtime data such as credentials.
- `crates/arachnea-stream/tauri.conf.json`, `crates/arachnea-stream/capabilities/`, and `crates/arachnea-stream/icons/` are used by the Tauri application build.
- `arachnea-stream` passes its Tauri context, embedded frontend assets, URI scheme, and API prefix into the generic Tauri controller from `arachnea-core`.
- DNS and proxy configuration examples live in `crates/arachnea-dns/config-sample/` and `crates/arachnea-proxy/config-sample/`.

## Public accounts and profile data

Stream requires an authenticated public account for catalogue and media access.
Create/reset/delete accounts in the independent administrator **Users** view;
temporary passwords require replacement before content access. Sessions persist
with a 30-day idle timeout. Administrator Settings controls the global profile
limit (default 3) in `data/config.json`.

Public accounts, sessions, profiles, preferences, homes, sections and bookmarks
share `data/profiles.sqlite3` under the resolved application data root. The new
layout starts with a fresh database. For an existing installation, stop the
application and move the old `profiles.sqlite3` and its SQLite sidecars out of
`data/` before restarting. Set up the public accounts and profiles again.

Follow the [Stream backup and restore procedure](crates/arachnea-stream/README.md#profile-backup-and-restore)
for the configuration and database files to keep together.

## Install Prerequisites

The workspace constrains `tauri-macros` to `2.6.3` through `arachnea-core` to
keep Tauri 2.11 builds compatible with fresh dependency resolution. Macros 2.7
and newer can emit `Error::UnexpectedMenuKind`, introduced in Tauri 2.12 and
absent from 2.11.6. Revisit this compatibility constraint when upgrading Tauri.

Git is required to prepare BoringSSL patches. Bindgen also needs a libclang
shared library matching the Rust host architecture. On Windows, the release
tooling checks that DLL, offers installation through `LLVM.LLVM` when missing,
and supplies `LIBCLANG_PATH` to the build process. See the
[release provisioning documentation](../build-release/README.md#usage).

Install Rust with `rustup`, Node.js with npm, Tauri's native platform requirements, and CMake. BoringSSL-based dependencies additionally need Go, Perl and a C++ compiler: BoringSSL's CMake runs `find_package(Perl REQUIRED)` and generates `err_data.c` with `go run`, so a missing one fails the configure step with `Os { code: 2, kind: NotFound }` (NASM is also required on Windows). Reopen the shell after installing CMake and verify `cmake --version`.

Windows PowerShell:

```powershell
winget install --id Rustlang.Rustup -e
winget install --id Kitware.CMake -e
winget install --id GoLang.Go -e
winget install --id StrawberryPerl.StrawberryPerl -e
winget install --id NASM.NASM -e
rustup default stable-msvc
```

Install Microsoft C++ Build Tools with `Desktop development with C++`, and keep Strawberry Perl's `C:\Strawberry\c\bin` (a GCC toolchain) off `PATH` so CMake keeps detecting MSVC. If `cmake` is not found after using the MSI installer, add `C:\Program Files\CMake\bin` to `PATH`. With Chocolatey, use `choco install cmake --installargs 'ADD_CMAKE_TO_PATH=System'`.

macOS:

```bash
xcode-select --install
brew install cmake go
```

Linux Debian/Ubuntu:

```bash
sudo apt update
sudo apt install -y build-essential cmake pkg-config libssl-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev golang-go perl git clang libclang-dev
```

## Design Principles

- Keep reusable core logic independent from local server listeners.
- Keep shared crates independent from application crates; application-specific Tauri config and generated context stay in `arachnea-stream`.
- Make profiles expand into inspectable effective configuration instead of hidden behavior.
- Keep configuration types usable from code or `serde`; server crates may use TOML as their first file format.
- Preserve hostnames whenever the upstream protocol can carry them, and resolve locally only when required.
- Keep privacy, security, anti-censorship, and geolocation features explicit and composable rather than magical profile side effects.
- Avoid leaking secrets in logs, traces, errors, or documentation examples.
- Reject unsafe public proxy or recursive DNS exposure by default unless ACLs or explicit unsafe options are configured.

## Commands

Run these commands from `server/`. The workspace Cargo configuration requires Cargo 1.91 or newer and stores intermediate build artifacts in `server/target/tmp`, which Cargo creates automatically, including after `cargo clean`. Final executables remain under `server/target/debug` or `server/target/release` (with a target-triple subdirectory when selected).

Cargo also sets `TMP` and `TEMP` to the absolute path of `server/target/tmp` for its child processes, including build scripts and the application launched by `cargo run`. This applies on all hosts and overrides inherited values without changing the user or system environment. It works around observed Windows MSVC `D8050` failures with temporary files outside the project; the underlying cause remains unconfirmed. `TMPDIR` is unchanged. For direct Cargo commands, `CARGO_TARGET_DIR` only redirects final outputs; set `CARGO_BUILD_BUILD_DIR` separately to redirect intermediate artifacts. Changing that setting does not change `TMP` or `TEMP`, so their configured directory must still exist before compilation if Cargo no longer creates it as its build directory.

- `cargo build` - Build the backend workspace.
- `cargo check --workspace` - Type-check the backend workspace.
- `cargo test --workspace` - Run local backend tests; Stream live integration checks are ignored by default. From `server/`, run `cargo test -p arachnea-stream --lib stream_scraper::tests::test_all_services -- --exact --ignored --nocapture` explicitly. Set `ARACHNEA_TEST_QUERY_SOURCE` to one service ID/path, or leave it undefined/use `*` for all YAML files. See [service integration checks](crates/arachnea-stream/README.md#service-integration-checks).
- `cargo run -p arachnea-stream --bin arachnea` - Run the `arachnea` backend executable. Pass application flags after Cargo’s `--` separator: `cargo run -p arachnea-stream --bin arachnea -- --server --server-port 8080 --network local`. `--network local` restricts access to loopback; use `--network public` to accept public clients. Values follow their options as separate arguments.
- `cd crates/arachnea-stream && cargo tauri build` - Build the Tauri desktop application and release bundles.
- `cargo build-doc` - Generate backend documentation without external dependencies.
- `cargo show-doc` - Generate backend documentation without external dependencies and open it in the browser.

## Cross-Platform Builds

Install only the targets you need:

```bash
rustup target add x86_64-pc-windows-msvc
rustup target add aarch64-pc-windows-msvc
rustup target add x86_64-apple-darwin aarch64-apple-darwin
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
```

Useful checks from the workspace root:

```bash
cargo check -p arachnea-core --target x86_64-pc-windows-msvc
cargo check -p arachnea-stream --target x86_64-pc-windows-msvc
```

Tauri bundles are safest on native OS runners:

```bash
cd crates/arachnea-stream
cargo tauri build
cargo tauri build --target x86_64-pc-windows-msvc
cargo tauri build --target aarch64-pc-windows-msvc
cargo tauri build --target universal-apple-darwin
cargo tauri build --target x86_64-unknown-linux-gnu
```

For macOS/Linux to Windows MSVC Tauri builds, use Tauri's documented `cargo-xwin` runner:

```bash
cargo install cargo-xwin
rustup target add x86_64-pc-windows-msvc
cd crates/arachnea-stream
cargo tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc
```

## DNS Quick Start

```powershell
cargo run -p arachnea-dns --example system_relay -- www.google.lu
cargo run -p arachnea-dns --features doh --example single_forwarder -- www.rtlplay.be
cargo run -p arachnea-dns --features doh,dnssec --example secure -- www.google.lu
cargo run -p arachnea-dns -- validate-config crates/arachnea-dns/config-sample/system_relay.toml
cargo run -p arachnea-dns -- serve --config crates/arachnea-dns/config-sample/system_relay.toml
```

## Proxy Quick Start

```powershell
cargo run -p arachnea-proxy --example tower_http_get -- example.com /
cargo run -p arachnea-proxy --example hyper_service -- example.com /
cargo run -p arachnea-proxy --features rquest --example rquest_loopback -- http://example.com/
cargo run -p arachnea-proxy -- validate-config crates/arachnea-proxy/config-sample/direct.toml
cargo run -p arachnea-proxy -- serve --config crates/arachnea-proxy/config-sample/direct.toml
```

The proxy binds to loopback by default. Public binds without ACLs are rejected unless `allow_unsafe_public_bind_without_acl = true` is configured explicitly.

## Documentation Map

- `README.md` gives the server workspace overview, shared commands, and quick starts.
- `docs/TODO.md` tracks remaining DNS, HTTP, and proxy work imported into this workspace.
- `CHANGELOG.md` records meaningful server workspace changes.
- Crate `README.md` files hold crate-specific design context, capabilities, commands, and known gaps.
- Crate `AGENTS.md` files are AI-agent-only implementation instructions.

## Application proxy configuration

The Stream executable starts a shared Scrapyfy proxy on IPv4 loopback by default.
Configure **Arachnéa Proxy** from the administration settings page. User proxy
access is disabled by default; internal scraper traffic continues on an automatic
loopback port with a process-only API key. Enabling user access requires a fixed
port between 1 and 65535, a network mode (`local` by default, `private` or `public`)
and an API key created from administration. The token is used as the proxy
password; the username is empty, `default`, or optional routing parameters such as
`countries=BE,FR`. The old `default:local` access is removed.

The equivalent options are `--proxy-enabled true`, `--proxy-server-port 18080`
and `--proxy-network local`, or the corresponding keys in `data/config.json`.
CLI-pinned fields cannot be edited in administration. While disabled, even an
explicit CLI port is ignored in favor of an automatic internal port. Port/network
changes apply live, with transport reconstruction and failure rollback; source
reloads retain the active listener. Existing user tunnels drain for at most 30
seconds after revocation or access restriction.

Internal and user keys contain 64 random bytes (86 Base64url characters). The
internal key is never saved or displayed; user keys are displayed once and only
their cryptographic verifiers are persisted. HTTP proxy authentication does not
provide encryption: secure remote access separately, and publish container ports
explicitly. See the Scrapyfy, Stream and proxy crate READMEs for details.


## Public application accounts

The Stream application now requires a public account for catalogue and media access. Open the independent `admin/` UI (also linked from the login screen), choose Users and create an account with a temporary password. The user must replace it on first sign-in. Administrator and provider identities remain separate; reset revokes public sessions and account deletion coordinates both profile stores. Browser sessions use HttpOnly cookies and expire server-side after 30 days of inactivity. Desktop sessions use the OS credential vault, with a visible memory-only fallback when unavailable. Profiles and preferences now have authenticated REST/Tauri APIs, with embedded avatar images and a live **Maximum profiles per account** setting in Admin Settings (default 3, persisted in `data/config.json`). Homes/sections/bookmarks now have authenticated APIs and profile-context frontend adapters with revision checks and coalesced progress writes. Public profile selection/onboarding is delivered in step 6: the public app restores the last profile per account/server, finishes pending guides, initializes streaming on first service use and exposes the profile switcher/onboarding. See the [Stream operational notes](crates/arachnea-stream/README.md).
