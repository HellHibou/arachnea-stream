# Arachnea Release Builder

Local, zero-dependency Node tooling that builds the Arachnea Tauri application for every platform the current host can produce, without relying on CI. It drives the Tauri CLI (`cargo tauri build`) for installers, assembles versioned output folders under `releases/`, and provisions the native toolchain required for cross-compilation. When the host cannot natively bundle a Linux or macOS target (e.g. building on Windows or macOS), it can additionally build through a small Docker image (`docker.mjs`): a portable archive for every Docker-capable target, plus the Linux `.deb`/`.rpm`/`.AppImage` installers produced inside the container (one pass per bundle type; the `.AppImage` needs FUSE for linuxdeploy, unavailable under Docker Desktop). macOS targets additionally get a separate `-app.tar.gz` archive embedding a launchable `.app` bundle.

## Files

| File | Role |
|---|---|
| `release-config.json` | Release configuration: project paths (including `frontendProject`), platform ids, Rust target triples, requested bundles, and portable archive config (`.zip` for Windows, `.tar.gz` for Linux/macOS). Single source of truth for what gets built. |
| `build-config.json` | Build tool versions: minimum rustc (`minRustcVersion`), cross image tag (`crossImage`), in-image Tauri CLI (`tauriCliVersion`), and the Windows NASM ZIP version/checksums (`windowsNasm`). Single source of truth for the rustc guard, Docker image build and custom NASM archive installation. |
| `capabilities.mjs` | Cross-compilation capability matrix per host (which bundles each OS can actually produce), family/output-folder naming, selector aliases, host OS+CPU to platform id mapping (`hostPlatformSelector`), architecture short names. |
| `lib.mjs` | Shared helpers: config loading, workspace version parsing, platform resolution, artifact discovery, checksums, zip/tar.gz creation. |
| `install-tools.mjs` | Installs everything required to build on this host (see below). |
| `release.mjs` | The builder CLI: builds platforms, assembles `releases/release-<VERSION>/`, writes checksums. |
| `docker.mjs` | Docker cross-build orchestration: locates/builds the Arachnea cross image and produces the `docker run` commands that compile raw Linux/macOS release binaries — and bundle the Linux installers through the in-image Tauri CLI — when the host cannot do it natively. |
| `docker/Dockerfile` | The cross image (derived from `joseluisq/rust-linux-darwin-builder:1.89.0`, Debian 12 Bookworm): adds the WebKitGTK 4.1 stack required to compile the Tauri app for `*-unknown-linux-gnu` targets, plus the Tauri CLI for in-image installer bundling (prebuilt binary on amd64, compiled from crates.io on arm64). The 1.x base keeps the bundled crypto stack (libgcrypt/libgpg-error) compatible with older distros such as Linux Mint; the 2.x line (Debian 13 Trixie) produces AppImages failing with `undefined symbol: gpgrt_add_post_log_func`. |
| `package.json` | npm script aliases for the commands above. |

## Version source

The release version is read once from the `[workspace.package]` section of `server/Cargo.toml`. Keep it in sync with `tauri.conf.json`; every installer name and the output folder derive from it.

## Usage

On Windows, run `build.cmd [TARGET...] [OPTIONS]` from the repository root.
It checks that both Node.js and npm can run, refreshing the persisted PATH
before treating them as missing. If either is unavailable, it offers to install
Node.js LTS with npm through WinGet after explicit confirmation, selecting the
Windows OS architecture (including ARM64). It then reloads PATH and checks both
commands before starting the release builder. Refusal, missing WinGet or an
installation failure stops the build with an explanatory error. An existing
working Node.js/npm installation is reused without a version upgrade.
The legacy `build-release/build-release.cmd` delegates to this same wrapper.
Direct `node ...` commands require Node.js to be installed beforehand.

Use the optional Windows `--tools-dir <path>` argument to choose where missing
build applications are installed, with one subdirectory per application:

```bat
build.cmd --tools-dir "D:\ArachneaTools" windows-arm64
node build-release/release.mjs --tools-dir "D:\ArachneaTools" windows-arm64
node build-release/install-tools.mjs --tools-dir "D:\ArachneaTools" windows-arm64
```

| Application | Directory below the selected root |
|---|---|
| Node.js and npm | `nodejs/` |
| Rust and Cargo | `rust/` (`cargo/` and `rustup/` inside it) |
| Tauri CLI | `tauri-cli/` |
| Visual Studio Build Tools | `visual-studio/install/`, with sibling `visual-studio/cache/` and `visual-studio/shared/` directories |
| CMake, Ninja, NASM, Go, Strawberry Perl | `cmake/`, `ninja/`, `nasm/`, `go/`, `perl/` respectively |
| Git for Windows | `git/` (`cmd/git.exe` is added to the build PATH) |
| LLVM for bindgen, when needed | `llvm/` (`bin/libclang.dll`) |

The batch wrapper reads this option before checking Node.js. Relative paths
are resolved from the directory where the command was invoked; quote paths
containing spaces. Quotes, wildcards and semicolons are not allowed inside the
path. Installers retain their own path restrictions. The option is Windows-only;
macOS/Linux system package locations remain managed by Homebrew/apt.

Without the option, installation locations are unchanged. Existing tools are
reused wherever they are found, and existing Visual Studio installations are
modified in place. The option does not move installed applications. New
installations still require confirmation, display their destinations and are
checked for the expected executables at the requested locations. If an
installer ignores the requested location, provisioning stops with an error.
WinGet locations and MSI properties are supplied per application; this is not
a portable or isolated installation mode.

Native dependency provisioning launches WinGet in the build terminal's security
context, with visible output, and lets individual installers request elevation
when needed. Run the build from a normal terminal: WinGet can reject operations
on user-scoped packages when it runs as administrator (`0x8A15007D`). Failures
include the numeric/hexadecimal code and an explanatory hint for that case.

Git is checked before compiling Cargo tools or the application: `boring-sys2`
uses `git init` and `git apply` while preparing its bundled BoringSSL sources.
Missing Git is installed after confirmation through Homebrew, apt or WinGet
(`Git.Git` on Windows). Windows discovery checks the selected `git/cmd` directory
as well as Git's standard machine/user installation locations. Only Git's `cmd`
directory is added, preserving the MSVC compiler/linker tool selection. If Git
remains unavailable, provisioning stops with a specific error before compilation.

CMake detection accepts both the MSI layout (`cmake/bin/cmake.exe`) and WinGet's
ZIP layout (`cmake/cmake-<version>-windows-<architecture>/bin/cmake.exe`). The
same executable lookup is used for installation verification and the build
PATH, including on subsequent runs. Versioned ZIP directories are searched
only inside the selected CMake directory; the host architecture is preferred.

With `--tools-dir`, missing NASM is installed from its official ZIP into
`<root>/nasm`, with confirmation covering that installation method. NASM's
[NSIS initialization](https://github.com/netwide-assembler/nasm/blob/nasm-3.02/nsis/NASMMultiUser.nsh)
resets the installation directory, so its executable installer can ignore the
location passed by WinGet. The ZIP is downloaded from `www.nasm.us`, checked
against the pinned SHA-256 in `build-config.json`, extracted in a temporary
directory, then copied with its supporting files into the selected directory.
The build checks both `nasm.exe` and `ndisasm.exe` and runs `nasm -v` before
continuing. Temporary downloads are removed afterwards. The x64 archive is
used on x64/ARM64 Windows and the x86 archive on 32-bit Windows.
The pinned archive paths, directory layout and checksums match the
[Scoop NASM manifest](https://github.com/ScoopInstaller/Main/blob/master/bucket/nasm.json).
Without `--tools-dir`, the existing WinGet installation method is retained.

Pass the same option on later build runs to rediscover these applications.
The build exposes their executable directories through its own PATH. For a
Rust toolchain installed here, it also sets `CARGO_HOME=<root>\rust\cargo` and
`RUSTUP_HOME=<root>\rust\rustup` for the build process. Set those variables
yourself when using that Rust installation outside the build wrapper; the
wrapper does not persist them in the Windows environment.

Visual Studio's installer and some shared/system components still require
space on the system drive. Existing shared-component locations cannot always
be changed: see Microsoft's [installation-location restrictions](https://learn.microsoft.com/en-us/visualstudio/install/change-installation-locations).
The installation, package cache and shared-component directories are siblings:
the package cache must not overlap the installation directory.
Downloads, general caches, frontend `node_modules`, project build outputs and
Docker images are not relocated by this option. `--no-install` retains its
existing behavior; `--tools-dir` does not force installation or relocation.

Windows Rust and build-tool installation confirmations use the native
`choice.exe` prompt: press Y or N without Enter. A leftover Enter from a
previous bootstrap prompt does not reject the next installation. Redirected,
non-interactive input still cannot authorize installation.

```bash
node build-release/install-tools.mjs                # provision tools for every platform this host can build
node build-release/install-tools.mjs "windows-*"    # provision tools for matching platforms only

node build-release/release.mjs                      # build this host OS + CPU platform only
node build-release/release.mjs windows              # one family
node build-release/release.mjs "darwin-*"           # wildcard pattern
node build-release/release.mjs darwin-arm64         # exact platform id
node build-release/release.mjs osx linux-x86_64     # several targets (space- or comma-separated)
node build-release/release.mjs "*"                  # every configured platform

node build-release/release.mjs --list               # show platforms + what this host can produce
node build-release/release.mjs --version            # print the project version
node build-release/release.mjs --skip-build         # assemble only, reusing existing target/ artifacts
node build-release/release.mjs --no-frontend-build  # reuse the configured frontend dist/ instead of building it
node build-release/release.mjs --continue-on-error   # continue after a platform build failure
node build-release/release.mjs --no-install         # skip tool provisioning/verification
node build-release/release.mjs --dry-run            # print the planned production (incl. Docker cross builds) and exit
node build-release/release.mjs windows-* --package portable # produce only these packages for a family
node build-release/release.mjs --package "deb,portable"     # --package: repeatable and/or comma-separated
```

Quote wildcard selectors (`"darwin-*"`, `"*"`): unquoted `*` is expanded by the shell.
The repository-root `./build.sh` wrapper also recognizes the complete filename
list produced by an unquoted `*`, so both `./build.sh *` and `./build.sh "*"`
select every configured platform.

When a required tool or Rust target is missing, `install-tools` asks for confirmation before installing it. This also applies when `release.mjs` invokes tool provisioning automatically; in a non-interactive terminal, the release stops rather than installing software without confirmation.

Both entry points check Cargo before provisioning the other tools. If Cargo is
missing from PATH, they first look in `CARGO_HOME/bin` (or `~/.cargo/bin`). If Rust
is missing, they offer to run the official rustup installer: a native MSVC
installer for Windows ARM64/x64/x86, or the shell installer on macOS/Linux.
Windows installation does not require WinGet. The Cargo directory is added to
the current process PATH so the build can continue without reopening the
terminal; Windows installer downloads are removed afterwards. The existing
rustc minimum-version check and native build-tool provisioning then continue.

On Windows ARM64, MSVC ARM64 tools (including `link.exe`) and clang-cl are
checked and provisioned before compiling host Cargo tools such as `tauri-cli`.
This also applies when an ARM64 host builds a Windows x64 target. Detection
accepts both `Hostarm64` and `Hostx64` tool directories; missing Visual Studio
components are installed after confirmation, including the recommended C++
workload components when installing Build Tools.

The ARM64 prerequisite check requires both `clang.exe` and `clang-cl.exe`.
The Windows `cargo install` for Tauri CLI receives the same Visual Studio LLVM
and MSVC executable paths as the application build, including LLVM's native
ARM64, x64 and unqualified `bin` locations. This lets dependencies such as
`ring` invoke `clang` even when the terminal was opened before Visual Studio
was installed. These paths are added only to the child process environment.

Windows bindgen also needs a loadable `libclang.dll` or `clang.dll`; the compiler
executables alone are insufficient. Before compiling, provisioning searches the
selected LLVM directory, Visual Studio, standard LLVM installations and PATH.
It checks the DLL's PE machine type against `rustc -vV`'s host architecture.
If no matching DLL is present, it offers to install `LLVM.LLVM` for that
architecture through WinGet, using `<tools-dir>/llvm` when configured. The
discovered DLL directory is passed as `LIBCLANG_PATH` to both Tauri CLI
installation and application builds, without changing the persisted environment.
An explicit `LIBCLANG_PATH` is honored; if it contains no compatible DLL,
provisioning stops with instructions to correct it rather than replacing it.

Native Windows ARM64 CMake dependencies default to Ninja with clang-cl for C,
C++ and assembly. This
keeps BoringSSL's ARM64 assembly objects in the resulting libraries; the Visual
Studio generator can otherwise produce C/C++ libraries with unresolved AES,
GCM, SHA and elliptic-curve assembly symbols at final linking. The defaults use
target-specific `CMAKE_GENERATOR_aarch64_pc_windows_msvc`,
`CC_aarch64_pc_windows_msvc` and `CXX_aarch64_pc_windows_msvc` variables and do
not affect other targets or hosts. A target-specific `CMAKE_TOOLCHAIN_FILE`
selects `windows-arm64.cmake`, which declares Windows/ARM64 explicitly so an
emulated x64 CMake does not select NASM/x86 objects for an ARM64 library.
The toolchain also selects the C, C++ and assembly compilers from the target's
`CC`/`CXX` environment settings, since cmake-rs does not pass compiler paths
when a toolchain file is present.
Explicit generator/compiler/toolchain
settings are preserved. Direct Cargo builds outside the wrapper need equivalent
settings when building this native dependency configuration.

Before an application build first uses these CMake settings, the release
builder runs `cargo clean --package boring-sys2 --release --target
aarch64-pc-windows-msvc` to discard incompatible cached CMake projects and
libraries, then removes any remaining `boring-sys2` build directories in the
host and target release caches (both `crate-hash` and `crate/hash` layouts).
A marker under the Cargo intermediate directory records the selected
tools and toolchain contents, so subsequent runs retain the cache until those
settings change or the cache is cleared. Other packages are not cleaned by this
migration.

WinGet uses the `winget` source explicitly and passes `--wait` to the Visual
Studio bootstrapper so component detection runs after installation completes.
Visual Studio discovery requests UTF-8 output from `vswhere`. If WinGet returns
success but no Visual Studio instance is registered, provisioning stops before
attempting to modify components and points to Visual Studio Installer and the
`%TEMP%\dd_bootstrapper*` / `%TEMP%\dd_setup*` logs. Finish or repair the
installation there, restart Windows if requested, then rerun the build.

If the Visual Studio installation or component modification fails, provisioning
includes the paths and bounded error excerpts from up to four recent non-empty
`dd_bootstrapper`, `dd_client`, `dd_installer` or `dd_setup` logs updated during
that attempt. Empty logs are skipped, and English/French error lines are recognized.
Only the last 64 KiB of each log is read. The full logs remain in `%TEMP%` for
diagnosis; a generic installer exit code such as `1` does not identify a cause
by itself.

## Platform selectors

Platform selectors are plain positional arguments in both scripts (`-p` and
`--platform` were removed); several targets may be listed, space- or
comma-separated (`release.mjs "darwin-*" windows-x86_64`). Accepted forms:

- exact platform id from `release-config.json`: `darwin-arm64`, `windows-x86_64`, ...
- family name (part before the first dash): `darwin`, `windows`, `linux`
- alias: `osx` (= `darwin`)
- wildcard pattern: `darwin-*`, `windows-*`, ...
- `*`: every configured platform

The defaults differ on purpose:

- `release.mjs` with no target builds the platform matching the **host OS and
  CPU** only (`windows-x86_64` on a 64-bit Windows host, `darwin-arm64` on
  Apple Silicon, `linux-arm64` on 64-bit ARM Linux, ...). Pass `"*"` to build
  everything this host can produce, or list the other targets explicitly.
- `install-tools.mjs` with no target provisions every platform this host can
  build (its historical default), so `node build-release/install-tools.mjs`
  still builds the Docker cross image.

Unknown selectors abort the run with `No platform matches: ...`. `-p` and
`--platform` now fail with an explicit message pointing at the new syntax.

## Package selection

By default, every package declared by each selected platform is produced
(installer bundles from `bundles`, plus the portable archive and, on macOS
targets, the `-app.tar.gz` archive). Pass `--package <name>` to narrow a run:

- repeatable and/or comma-separated: `release.mjs windows-* --package portable`,
  `release.mjs --package deb --package rpm`, `release.mjs --package "deb,portable"`;
- known names come from `release-config.json` (`dmg`, `nsis`, `msi`, `deb`,
  `rpm`, `appimage`) plus `portable` (portable archive) and `app` (macOS `.app`
  archive); `all` and `*` select every declared package (the default);
- an unknown name aborts with `Unknown package: ...` and the list of known
  names; a package no selected target can produce is reported as a warning;
- a platform left with nothing to produce is skipped without compiling;
- the production method stays based on the declared bundles: selecting
  `portable` alone does not turn a natively packaged platform into a Docker
  (or unbuildable) one;
- `--list` (`produces: ...`) and `--dry-run` (`packages=[...]`) reflect the
  selection.


## Output layout

Artifacts are grouped by family subfolder; each installer and every portable archive get companion `*.sha256` and `*.md5` files (`sha256sum`/`md5sum` format). `CHANGELOG.md` is copied at the release folder root only.

The shared command runner always disables Node's implicit shell and is used only
for direct executables. Explicit interpreters are invoked at their call sites with
literal executable names, keeping their command strings separate from the shared
runner's ordinary arguments in static security analysis. Windows npm
steps invoke `cmd.exe /d /s /c` with fixed `npm.cmd install` or `npm.cmd run build`
commands; project paths are passed separately through the working-directory option.

Explicit Docker `sh -c` commands quote each dynamic path, target and JSON config
as a POSIX shell argument, including embedded apostrophes. Windows elevation uses
fixed PowerShell source and passes the executable path and argument string through
child-process environment variables. `shell: false` alone does not protect source
passed explicitly to an interpreter.

The Windows PowerShell ZIP fallback passes archive paths through dedicated
child-process environment variables, keeping apostrophes and shell metacharacters
out of the PowerShell source. Source directory wildcard characters are escaped;
only its contents are archived. PowerShell archive errors fail the release command.

```
releases/release-0.1.0/
  CHANGELOG.md
  osx/        arachnea_0.1.0_universal.dmg (+ .sha256 / .md5)
              arachnea_0.1.0_x64-portable.tar.gz (+ .sha256 / .md5)   # via Docker cross-build
              arachnea_0.1.0_x64-app.tar.gz (+ .sha256 / .md5)        # Arachnéa.app bundle
              arachnea_0.1.0_arm64-portable.tar.gz (+ .sha256 / .md5) # via Docker cross-build
              arachnea_0.1.0_arm64-app.tar.gz (+ .sha256 / .md5)      # Arachnéa.app bundle
  windows/    arachnea_0.1.0_x64-setup.exe (+ .sha256 / .md5)
              arachnea_0.1.0_x64-portable.zip (+ .sha256 / .md5)   # arachnea.exe + services/
  linux/      arachnea_0.1.0_amd64-portable.tar.gz (+ .sha256 / .md5)   # via Docker cross-build
              arachnea_0.1.0_arm64-portable.tar.gz (+ .sha256 / .md5)   # via Docker cross-build
```

### Cleanup behavior

Only what a run rebuilds is removed beforehand:

- rebuilding a full family (`release.mjs osx`) clears that whole family folder;
- rebuilding a single platform (`release.mjs darwin-x86_64`) removes only that build's artifacts and checksums, leaving other platforms' files untouched.
- when `--package` narrows the run, a family folder is never cleared as a whole: only the selected packages' artifacts (and their checksums) are removed, so packages left out stay in place.

## Frontend builds

The frontend project path comes from `frontendProject` in `release-config.json`. It is compiled **once** per run and shared by every target: each `cargo tauri build` gets a `--config` override disabling `beforeBuildCommand` (which stays active for manual `cargo tauri build` runs outside this tooling). Before that shared build, `install-tools` ensures each workspace (`front/`, `front/public-app`, `front/admin-app`) has its `node_modules`: the app build scripts spawn their local `run-p` (from `npm-run-all2`), so a checkout without dependencies stops with `'run-p' is not recognized as an internal or external command`. Skipped with `--no-install`, `--skip-build` or `--no-frontend-build`. Bundle types are also passed through the same `--config` merge because the CLI restricts its `--bundles` flag to a host-dependent value list. Linux installer bundles (`*-unknown-linux-gnu` targets) additionally merge `productName` from `release-config.json` (`arachnea`) through the same `--config` override: the Tauri Debian bundler copies `productName` verbatim into the control `Package:` field, which rejects the accented `Arachnéa` from `tauri.conf.json` (`dpkg` only allows `[a-z0-9+.-]`) and stages resources under `/usr/lib/Arachnéa/`. macOS/Windows builds keep the `tauri.conf.json` display name untouched.

## Failure handling

The workspace Cargo configuration stores intermediate artifacts in `server/target/tmp` and sets `TMP` and `TEMP` to that directory for Cargo child processes on all hosts. Cargo creates its build directory automatically, including after `cargo clean`; direct `cargo build` and `cargo run` commands inherit these settings when launched from `server/` or its descendants. Final executable and bundle locations are unchanged. This works around observed Windows MSVC `D8050` failures with temporary directories outside the project; the underlying cause remains unconfirmed. User and system environment variables and `TMPDIR` are unchanged. The frontend Vite launcher separately uses `front/.tmp` on Windows.

Release builds also create `server/target/tmp` before invoking Cargo, including inside Docker. If `CARGO_TARGET_DIR` is set or selected by the local-filesystem fallback, the release tooling defaults `CARGO_BUILD_BUILD_DIR` to `<CARGO_TARGET_DIR>/tmp`, preserving an explicit `CARGO_BUILD_BUILD_DIR`. Docker cross builds set both directories inside their container-architecture-specific output tree, keeping intermediate artifacts isolated between architectures. The `TMP` and `TEMP` directory remains `server/target/tmp`.

By default, a platform build failure stops the release build. Pass `--continue-on-error` to continue with the remaining platforms instead. The final summary lists attempted targets with `✓` for success and `✗` for failure, and success lines append the packages that platform produced (`packages=[...]`, same names as `--dry-run`). Any failed target returns a non-zero process exit code, including when subsequent targets completed successfully.

## Cross-compilation matrix

Native installers per bundle type:

| Host \ Bundle | macOS `.dmg` | Windows NSIS | Windows MSI | Linux `.deb`/`.rpm`/`.AppImage` |
|---|---|---|---|---|
| macOS | native | via `cargo-xwin` | not possible (WiX) | via the Docker cross image |
| Windows | not possible | native | native | via the Docker cross image |
| Linux | not possible | via `cargo-xwin` | not possible (WiX) | native |

## Portable binaries and Linux installers via Docker

When a target cannot be produced natively on the current host, the builder
cross-compiles it inside the Arachnea Docker image (`docker.mjs` +
`docker/Dockerfile`, derived from `joseluisq/rust-linux-darwin-builder`):

- **Every Docker-capable target** keeps shipping a portable `.tar.gz` holding
  the raw executable (Windows portable `.zip` is host-only). macOS targets
  additionally get a separate `-app.tar.gz` archive embedding a
  `<productName>.app` bundle (see "Portable archives" below).
- **Linux targets additionally get their installers** (`.deb`, `.rpm`,
  `.AppImage`) bundled inside the container through the in-image Tauri CLI:
  one `cargo build --release --target <triple>` pass compiles the binary, then
  one `cargo tauri bundle --target <triple>` pass **per bundle type** creates
  each installer without recompiling (the Tauri bundler crashes when asked
  for several types in a single process). RPM packages use gzip level 1 instead
  of Tauri's default level 6 to reduce compression time, especially under CPU
  emulation, at the cost of potentially larger packages. The setting lives in
  `server/crates/arachnea-stream/tauri.conf.json` and also applies to native
  Linux bundling. The `.deb`/`.rpm` bundlers are pure
  Rust, and the AppImage one runs linuxdeploy with `--appimage-extract-and-run` +
  linuxdeploy downloads cached in `<workspace target>/.tauri-bundle-cache/<arch>/`.
  Each bundle is attempted independently: if one cannot be produced (e.g. the
  `.AppImage` under Docker Desktop, whose missing `/dev/fuse` breaks linuxdeploy
  internal sub-processes), the others and the portable archive are still shipped
  with a warning. AppImage builds work on a real Linux host or a Linux CI
  container.
- `darwin-x86_64` and `darwin-arm64`: compiled with osxcross. No installer can
  be produced from the container — the Tauri CLI ignores macOS bundle types on
  a Linux host (`Wrong package type app for platform Linux`), so the `.app` is
  assembled host-side by `release.mjs` into its own archive. Assembly prefers
  the executable produced by the container (`target/docker-build/<arch>/…`)
  so a stale host-built binary in the plain target dir cannot shadow it.

A platform is produced this way whenever `release-config.json` sets
`"build": "docker"` and declares a `portable` block and/or Linux bundles, and
the current host cannot natively produce them. With
`--force-use-docker-builder`, Docker-capable platforms go through the image
even when the host could build them natively. `--list` shows the chosen method
(`native`/`docker`), and `--dry-run` prints the exact `docker run` commands
without executing them. The workspace requires rustc >= 1.91.0 (locked
`foyer@0.22.4+` dependency); both entry points fail fast with an actionable
error when the toolchain is older — run `rustup update`, then rebuild. When
`cargo` is missing entirely, both entry points instead offer to install Rust
through the official rustup script (`curl ... https://sh.rustup.rs | sh -s --
-y`, `wget` fallback) after a `[y/N]` confirmation, then continue in the same
run (`~/.cargo/bin` is added to the process PATH); refusing, a non-interactive
terminal, or a Windows host keep the plain "install Rust first" error, Rust on
Windows being installed through `winget` as documented in `server/README.md`.

The Docker path only covers platforms that resolve to `method: docker`; a run
whose platforms all build natively (e.g. the default `linux-x86_64` build on a
Linux host) never needs Docker. When a cross build does require it and the
`docker` CLI is missing on Linux, the tooling offers to install Docker Engine
itself after a `[y/N]` confirmation (official `get.docker.com` script through
`sudo`), adds the user to the `docker` group and re-launches the run through
`sg docker` so the new membership applies without logging out; Windows/macOS
keep the explicit "install Docker" error (Docker Desktop). To build the cross
image, run `node build-release/install-tools.mjs` (asks for confirmation, as it
pulls the large Rust + osxcross base image). The image is
built **for both architecture ports** (`linux/amd64` and `linux/arm64`)
through `docker buildx build --platform linux/amd64,linux/arm64`, so any Linux
target can run right away. Keeping both variants under the single
`arachnea-cross-builder:<version>` tag requires the Docker **containerd image
store** (Docker Desktop: "Use containerd for pulling and storing images");
with the classic image store only one variant can exist per tag, and the
tooling falls back to building just the missing variant with an explicit
warning. The first build is slow: the arm64 half compiles its Tauri CLI under
QEMU emulation (30-60 min, cached afterwards). If a variant is still missing
at build time, `release.mjs` offers to build it on the spot. Note that
`.deb`/`.rpm`/`.AppImage` outputs link against the glibc/WebKitGTK versions of
the Debian base image, so they target distributions of same-or-newer vintage.

> **Portable caveats.** A Linux portable binary still links against
> `libwebkit2gtk-4.1`/GTK present on the machine that runs it — prefer the
> `.AppImage` (self-contained) when that matters. macOS portables are unsigned
> (an `aarch64-apple-darwin` binary must be ad-hoc signed before it will run,
> and downloaded files may trip Gatekeeper).

## What `install-tools` provisions

- The Rust toolchain itself when `cargo` is missing: offered with a `[y/N]`
  confirmation through the official rustup installer on Linux/macOS (same
  guard in `release.mjs`, before any build step).
- Docker Engine on Linux when — and only when — a selected platform is
  produced through the cross image (`method: docker`): installed with the
  standard `[y/N]` confirmation via the official `get.docker.com` script,
  including `docker` group membership. Runs whose platforms all resolve to the
  native method never touch Docker.
- rustup targets for every selected platform.
- The host Tauri CLI (`cargo tauri`) at the `tauriCliVersion` from
  `build-config.json` (same version as the cross image) whenever a selected
  platform builds natively: offered with the standard `[y/N]` confirmation via
  `cargo install --locked tauri-cli@<version>` when missing or outdated, since
  `cargo tauri build` fails with `error: no such command: 'tauri'` without the
  `cargo-tauri` binary (Docker-built platforms use the in-image CLI instead).
- `cargo-xwin` when a Windows target is built from a non-Windows host.
- LLVM tools (`clang`, `lld-link`, `llvm-rc`) through Homebrew on macOS or apt on Linux for cargo-xwin.
- macOS Windows x86_64 and ARM64 builds prepend the repository's `clang` and `clang-cl` wrappers to PATH. The `clang` driver translates cargo-xwin's `/imsvc` flags for ring. The `clang-cl` driver marks absolute Unix C/C++ source paths with `/Tc` or `/Tp`, preventing paths beginning with `/Users` from being parsed as MSVC options during QuickJS preprocessing and compilation. An explicit `clang-cl` entry keeps this handling ahead of LLVM's executable even when cargo-xwin appends its own symlink directory later in PATH.
- CMake, Ninja, NASM, Go, Perl, Git and a C++ compiler, required by BoringSSL-based dependencies. Git prepares and patches the bundled sources, CMake requires Perl and invokes Go to generate `err_data.c`, and NASM supplies x86 assembly on Windows. Missing tools are installed after confirmation through Homebrew, apt or WinGet (`Kitware.CMake`, `Ninja-build.Ninja`, `NASM.NASM`, `GoLang.Go`, `StrawberryPerl.StrawberryPerl`, `Git.Git`); custom NASM installations use the official ZIP as described above. WinGet keeps the terminal's security context, and installers request UAC elevation when needed. Existing Visual Studio C++/Ninja tools count as available. Standard and selected installation directories are exposed to this run before checking availability, without reopening the shell. Git contributes only its `cmd` directory, and Strawberry Perl's GCC-containing `c\bin` is excluded to preserve MSVC compiler/linker selection. A still-missing Git command stops provisioning before compilation; other missing tools are reported with installation hints.
- `makensis`, plus a `makensis.exe` shim in `~/.arachnea-cross-tools/bin/` wrapping the native compiler: the Tauri NSIS bundler looks for the Windows-style executable name even on non-Windows hosts. Spawned builds automatically prepend that directory to PATH.
- The frontend workspace dependencies (`npm install` in `front/`, `front/public-app` and `front/admin-app`) whenever the run builds the frontend: the app build scripts spawn the local `run-p` binary from their `npm-run-all2` dependency, so a checkout without `node_modules` failed with `'run-p' is not recognized as an internal or external command`. A single `[y/N]` confirmation covers all pending workspaces, and workspaces whose `node_modules` is already up to date (lockfile marker newer than `package.json`) are skipped. Skipped entirely with `--skip-build`/`--no-frontend-build`.
- Linux system packages (`libwebkit2gtk-4.1-dev`, `libssl-dev`, `git`, `clang`, ...) when running on Linux: `dpkg-query` is checked first, so a run where everything is already installed skips the `sudo`/`apt-get update` round-trip (password prompt) instead of reinstalling idempotently.
- cargo's target directory: when `server/target/` sits on an unreliable mount (VirtualBox `vboxsf`, VMware `vmhgfs`, NFS/CIFS/SSHFS, exFAT/vFAT/NTFS — detected with `stat -f -c %T`), the run offers to redirect to `~/.cache/arachnea-target` via `CARGO_TARGET_DIR` (standard `[y/N]` confirmation). Build-script outputs written into such mounts silently vanish (`serde_core` `OUT_DIR/private.rs` missing even after `cargo clean`), so building there can never succeed; an explicit `CARGO_TARGET_DIR` is always respected.
- The Arachnea Docker cross image (installs the WebKitGTK stack and the Tauri
  CLI on top of `joseluisq/rust-linux-darwin-builder`) whenever a Linux/macOS
  portable binary or a Linux installer bundle is selected on a host that cannot
  produce it natively. The image is built for both architecture ports
  (`linux/amd64` + `linux/arm64`) through buildx, which requires the Docker
  containerd image store to keep both variants under the tag.

## Portable archives

Two portable formats, each getting `.sha256`/`.md5` checksums:

- **Windows `.zip`**: the release `arachnea.exe` plus the runtime `services/`
  folder read by the app in release mode (the executable directory is the
  application root), excluding local-only state such as `credentials.json` and
  caches. The `data/` folder is created at first launch and is not shipped.
- **Linux `.tar.gz`**: the raw `arachnea` binary built through the Docker cross
  image, plus the runtime `services/` folder next to it (the executable
  directory is the application root).
- **macOS `.tar.gz`**: same layout as Linux — the raw `arachnea` binary plus
  `services/` next to it.
- **macOS `-app.tar.gz`**: a second archive holding only an `Arachnéa.app`
  bundle (name read from `tauri.conf.json`) staged host-side by `release.mjs`
  with the same layout as the tauri-bundler `app` bundle —
  `Contents/Info.plist` (identifier, version, icon), `PkgInfo`,
  `Contents/MacOS/arachnea`, `Contents/Resources/{icon.icns, services/}`.
  The `services/` runtime folder is staged in `Contents/Resources/`, the
  Tauri `bundle.resources` location, which the application resource root
  resolution probes (`arachnea-core::application`). Writable `data/` lands in
  the per-user standard directory on packaged installs (`~/Library/Application
  Support/hell-hibou.arachnea` on macOS). The `.app` is unsigned
  (ad-hoc signing is still required on Apple Silicon before it runs, and
  downloaded files may trip Gatekeeper); the `.dmg` produced on a real macOS
  host remains the fully bundled alternative. A `.app` is a directory, not an
  executable: launch it with `open 'Arachnéa.app'` (or double-click), or run
  the inner binary directly (`Arachnéa.app/Contents/MacOS/arachnea`).

The POSIX modes of every `.tar.gz` are normalized after archiving
(`normalizeTarGzModes` in `lib.mjs`). TAR paths are compared as NFC-normalized
UTF-8 so the accented macOS app bundle name is recognized whether the host
filesystem records it in composed or decomposed Unicode form. Windows has no
permission bits, so the `bsdtar` shipped with it records every entry as
`0666`/`0777` — which produced a
**non-executable** `arachnea` in archives built on Windows: `arachnea-docker`'s
`test -x` aborted the image build, and anyone extracting the archive on Linux
got a binary that refused to run. Windows' `bsdtar` also rejects `--mode`, so
the tooling rewrites the modes inside the archive itself: files to `0644`,
directories to `0755`, and the release executable (plus
`Arachnéa.app/Contents/MacOS/arachnea` for the macOS `-app.tar.gz`) to `0755` —
the values macOS and GNU tar record, so the archive no longer depends on the
host that produced it. The builder stops with an explicit error when the
expected executable has no matching entry in the archive.

## Installer resources

The installer bundles (NSIS `.exe`, `.msi`, `.deb`, `.rpm`, `.AppImage`, `.dmg`)
embed the `services/` runtime folder through the Tauri `bundle.resources`
setting in `server/crates/arachnea-stream/tauri.conf.json`
(`"../../../server/services": "services/"`). On Windows the resources are
installed next to the executable, which is the application root the app reads
in release mode. On Linux/macOS they land in the platform resource directory
(`/usr/lib/...`, `.app/Contents/Resources`, ...), which the exe-directory
application root does not read — the portable archives remain the way to get a
self-contained app on those platforms.
