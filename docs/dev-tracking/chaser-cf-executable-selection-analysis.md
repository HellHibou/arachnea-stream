# chaser-cf executable selection analysis

## Current state

- `chaser-cf` is used through the `arachnea-http` browser-backed Cloudflare solver. The
  engine is built in `server/crates/arachnea-http/src/engine/mod.rs` and implemented in
  `server/crates/arachnea-http/src/engine/chaser_cf.rs`.
- The engine starts from `ChaserConfig::from_env()` and therefore currently relies on:
  - `CHROME_BIN` to override the Chrome binary path;
  - the system Chrome detection performed by `chaser-oxide` when no override is set.
- `arachnea-http` has no explicit browser executable field in `ArachneaHttpConfig`; the
  path is not part of the HTTP client configuration contract.
- `arachnea-scrapyfy` owns the scraper runtime options. Scraper-specific persisted
  overrides (`current-country`, cache sizing) are stored in the shared
  `data/config.json` through Core's generic `additional_options` map
  (`server/crates/arachnea-scrapyfy/src/scrapyfy/admin_settings.rs`).
- The administration API exposes those overrides in
  `server/crates/arachnea-scrapyfy/src/admin/ops/settings.rs` and
  `server/crates/arachnea-scrapyfy/src/admin/dto.rs`; the frontend settings form is
  `front/admin-app/src/views/SettingsView.vue` with API types in
  `front/admin-app/src/services/adminApi.ts`.
- There is currently no `bin/` tree in `server/`, and the release tooling only packages
  `services/` as runtime data (`server/crates/arachnea-stream/tauri.conf.json`,
  `build-release/release-config.json`).

## Problem to solve

The Chrome executable used by the `chaser-cf` engine must be selectable by
`arachnea-scrapyfy` instead of depending only on the process environment or the system
Chrome installation.

Required behavior:

1. `arachnea-core` must expose a method that detects the current OS and architecture
   (for example `windows-arm64`, `linux-x86_64`).
2. `arachnea-core` must expose a method that resolves an executable path from a pattern
   such as `bin/chrome/{target}/{exe:chrome}`:
   - `{target}` expands to the detected platform identifier;
   - `{exe:chrome}` expands to `chrome` or `chrome.exe` depending on the platform;
   - absolute paths such as `/bin/chrome` or `C:\Program Files\Chrome\chrome.exe` are
     accepted unchanged.
3. The pattern is an optional `arachnea-scrapyfy` option. When unset, the default pattern
   above is used. If the resolved file does not exist, the current system-Chrome
   mechanism remains the fallback.
4. The pattern is configurable through `data/config.json` and the administration UI.
5. The `bin/` directory structure must be created.

## Proposed design

### 1. Core platform and executable resolution

Add to `server/crates/arachnea-core/src/application.rs`:

- `PlatformTarget::detect()` / `detect_platform_target()` returning normalized OS and
  architecture components.
- A stable platform identifier derived from those components.
- `resolve_executable_pattern(pattern: &str) -> anyhow::Result<PathBuf>`.

Proposed normalized identifiers, aligned with `build-release/release-config.json`:

| OS      | Architecture | Target id       |
|---------|--------------|-----------------|
| Windows | x86_64       | `windows-x86_64` |
| Windows | aarch64      | `windows-arm64`  |
| Linux   | x86_64       | `linux-x86_64`   |
| Linux   | aarch64      | `linux-arm64`    |
| macOS   | x86_64       | `darwin-x86_64`  |
| macOS   | aarch64      | `darwin-arm64`   |

Placeholder rules:

- `{target}` is replaced with the identifier above.
- `{exe:<name>}` is replaced with `<name>` plus `.exe` on Windows, without extension on
  other platforms. `<name>` must be non-empty and must not contain path separators.
- Any other `{...}` placeholder is rejected with a contextual error so typos do not
  silently produce wrong paths.

Path rules:

- An absolute expanded path is returned unchanged.
- A relative expanded path is resolved through
  `get_application_resource_path`, which is the superseding helper for read-only
  resources and already handles the portable layout, macOS `Contents/Resources`, and
  Linux system resource directories.
- The resolver computes the path and, on macOS, falls back to a sibling `<path>.app`
  bundle and its `Contents/MacOS/` executable. The remaining existence checks and
  fallback decisions stay in `arachnea-scrapyfy`, where the runtime policy is owned.

### 2. HTTP engine configuration

Add an explicit optional browser executable field to `ArachneaHttpConfig`:

- Field: `browser_executable: Option<PathBuf>` (default `None`).
- Builder methods to set or clear it.
- `ChaserCfEngine::new_with_proxy_url` applies it through
  `ChaserConfig::with_chrome_path` after `ChaserConfig::from_env()`, so an explicit
  Scrapyfy value takes precedence over `CHROME_BIN`.
- When the field is `None`, behavior is unchanged (`CHROME_BIN` then system detection).

This keeps the engine contract explicit and avoids mutating process environment
variables.

### 3. Scrapyfy option, persistence and runtime policy

Add a Scrapyfy setting:

- Option: `--chrome-executable <pattern-or-absolute-path>`.
- Persisted key: `chrome-executable` in `data/config.json`.
- Default: `bin/chrome/{target}/{exe:chrome}`.

Resolution policy at runtime:

1. Use the effective value: command line, then persisted configuration, then default
   pattern.
2. Expand the pattern with `arachnea_core::application::resolve_executable_pattern`.
3. If the resulting file exists, pass it to `ArachneaHttpConfig::browser_executable`.
4. Otherwise log a warning and leave the browser executable unset so `chaser-cf` keeps
   its current `CHROME_BIN` / system-Chrome fallback.

Persistence and administration:

- Add `chrome_executable` to `ScraperAdminSettings`, with `from_configuration`,
  `merged_overriding`, `apply_to_configuration`, and validation.
- Parse and export `--chrome-executable` in `SrcapyfyApplicationOptions`.
- Add the effective value and its `SettingSource` to the admin `SettingsResponse`.
- Accept updates through `UpdateSettingsRequest`; an empty value clears the override.
- Define a startup default so the default pattern is used even when the option is absent.

Propagation to HTTP clients:

- The browser is already process-wide in `arachnea-http` (`GLOBAL_BROWSER`), so the
  executable selection is also process-wide.
- The lowest-risk propagation point is a process-wide Scrapyfy value read by
  `HttpClient` when it builds `ArachneaHttpConfig` in
  `server/crates/arachnea-scrapyfy/src/scrapyfy/http_client/transport.rs`.
- This avoids changing every `HttpClient` constructor and every query binding helper.

Hot-apply limitation:

- The `chaser-cf` browser manager is created lazily and shared until explicitly reset. A change made in
  the administration UI can be persisted immediately, but it only affects a browser
  that has not been initialized yet. If a browser was already started, a runtime reload
  or process restart is required.
- Rebuilding HTTP transports alone does not replace the process-wide browser.
  Successful Stream runtime rebuilds explicitly reset it before publishing the replacement.

### 4. `bin/` directory structure

Create:

```text
server/bin/
  README.md
  chrome/
    windows-x86_64/.gitkeep
    windows-arm64/.gitkeep
    linux-x86_64/.gitkeep
    linux-arm64/.gitkeep
    darwin-x86_64/.gitkeep
    darwin-arm64/.gitkeep
```

Reasoning:

- Debug builds resolve relative resources from the `server/` workspace root, so
  `server/bin/...` matches the default pattern.
- Packaged installs need the same tree next to the executable or in the bundle
  resources. The `README.md` should describe where operators must place the binary for
  portable and packaged layouts.

Packaging follow-up:

- Add `bin` to the portable runtime data in `build-release/release-config.json` and to
  the Tauri bundle resources in `server/crates/arachnea-stream/tauri.conf.json` so custom
  Chrome binaries can be shipped with the application.
- The directory can contain only `.gitkeep` files by default; shipping actual browsers
  is an operator/packaging decision.

### 5. Administration UI

Extend `front/admin-app/src/views/SettingsView.vue` and
`front/admin-app/src/services/adminApi.ts`:

- `SettingsResponse`: add `chrome_executable` and `chrome_executable_source`.
- `UpdateSettingsRequest`: add optional `chrome_executable`.
- Add a text field in the application settings card, with a hint showing the effective
  source and the default pattern.
- An empty submitted value clears the persisted override.
- Add English and French locale strings under the existing `settings` namespace.

The field can be updated in both the full settings page and the restricted desktop
popup, because it is an application setting rather than a server listener setting.

## Alternative approaches considered

### Inject `CHROME_BIN` from Scrapyfy

- Pros: no `arachnea-http` API change.
- Cons: mutates process-global environment state, races with other consumers, makes
  provenance and precedence unclear, and cannot cleanly express "use system Chrome
  fallback" once the variable was set. Rejected.

### Put the executable in `ScraperHttpConfig` / YAML

- Pros: per-scraper control.
- Cons: the requirement is an application-level option, not a scraper YAML field.
  Rejected.

### Thread a shared handle through every HTTP client constructor

- Pros: explicit lifecycle and test isolation.
- Cons: touches many constructors and binding helpers for a value that is already
  process-wide with the shared browser. A process-wide Scrapyfy setting is simpler and
  consistent with the existing shared cookie cache and browser manager.

## Expected impact

- New public Core helpers for platform detection and executable-pattern resolution.
- One new optional field on `ArachneaHttpConfig`; default behavior remains unchanged.
- New Scrapyfy CLI option and persisted key; new admin API fields; new frontend input.
- New `server/bin/` tree plus packaging configuration updates.
- Documentation updates in the relevant README/specification and `CHANGELOG.md`.
- No change to default scraping behavior when the pattern resolves to a missing file.

## Validation plan

- `cargo check` for `arachnea-core`, `arachnea-http`, `arachnea-scrapyfy`, and
  `arachnea-stream` with the relevant feature set.
- Frontend typecheck/build for `front/admin-app`.
- Existing tests for admin settings and application options, if present, must keep
  passing.
- Manual verification paths:
  - default pattern with no file falls back to system Chrome;
  - absolute existing path is selected;
  - pattern `{target}` and `{exe:chrome}` expand correctly on the current platform;
  - persisted `chrome-executable` appears in `config.json` and reloads on restart.

## Open decisions

1. **Default naming**: `chrome-executable` vs `browser-executable` for the option and
   persisted key. The proposed name is `chrome-executable` because `chaser-cf` launches
   Chrome specifically.
2. **Missing explicit path**: whether an explicit absolute path that does not exist
   should still fall back to system Chrome. The proposed policy falls back for every
   pattern, including explicit paths, to satisfy the requested fallback behavior.
3. **Packaging**: whether to add `bin/` to release archives now, or only create the
   development directory structure. The proposed analysis includes packaging updates so
   the default pattern is useful in release builds too.

## Implementation outcome

- The option and persisted key are `--chrome-executable` / `chrome-executable`.
- Relative patterns resolve through `get_application_resource_path`; absolute paths
  are used unchanged.
- On macOS, a missing expanded path is retried as `<path>.app`, and the executable
  under `Contents/MacOS/` is used so a bundled `chrome.app` works with the default
  pattern. This keeps the pattern identical across platforms while the resolver
  adapts the final path to the macOS bundle layout. The `.app` candidate is probed
  through resource resolution too, so packaged `Contents/Resources/` bundles are
  found even when the unsuffixed path does not exist.
- Missing files still fall back to `CHROME_BIN` and system Chrome detection, including
  explicit absolute paths.
- `server/bin` is included in portable archives and Tauri resources. Actual Chrome
  binaries are ignored by Git; only the placeholder `.gitkeep` files are tracked.
- The resolved path is propagated process-wide through Scrapyfy's HTTP client
  transport instead of changing every HTTP client constructor. The value is read
  when a transport is built and compared before cached transport reuse, so a
  changed path rebuilds transports on their next use. An already-started browser
  keeps its executable until a runtime reload or restart. Runtime reloads close
  active browser pages and release the manager for lazy reinitialization without
  undoing a terminal application shutdown request.
