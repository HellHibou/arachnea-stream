// Toolchain installer for the Arachnea cross-platform release build.
//
// Ensures everything needed to build the requested platforms on the current
// host is available:
// - rustup targets (standard library for each target triple),
// - `cargo-xwin` (Windows MSVC linker/runner for non-Windows hosts),
// - host Tauri CLI (`cargo tauri`) for natively-built platforms,
// - frontend dependencies (`npm install` in `front/` workspaces, so `run-p`
//   and other local binaries exist before `release.mjs` runs `npm run build`),
// - Linux system packages required by Tauri/WebKitGTK bundles,
// - `zip` for the Windows portable archive.
//
// Usage:
//   node release/install-tools.mjs                 # all locally buildable platforms
//   node release/install-tools.mjs windows-*       # tools for matching platforms only
import { chmodSync, closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync, execFileSync } from 'node:child_process';
import { createInterface } from 'node:readline/promises';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { canRun, commandPath, run, loadConfig, loadBuildConfig, copyDir, resolvePlatforms, resolveFromRelease, hostLabel, CROSS_TOOLS_BIN_DIR, findVsInstallation, msvcToolsetDir, vsWhereExe, windowsNativeMsvcArm64State, isElevated, runElevatedSync, ensureRustcVersion, ensureRustToolchain, ensureTauriCli, ensureLocalTargetDir, confirmYesNo, configureToolInstallDir, toolInstallDir, prependSelectedToolDirs, selectedToolExecutable, findWindowsLibclang, windowsRustHostArch } from './lib.mjs';
import { assertDocker, crossImagePresent, ensureCrossImage } from './docker.mjs';

function parseArgs(argv) {
  const options = { targets: [] };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    // Removed flag: give the new syntax instead of a generic unknown-argument
    // error, so existing callers (scripts, CI) get an actionable message.
    if (arg === '--platform' || arg === '-p') {
      throw new Error(
        `The \`${arg}\` flag was removed: pass platform selectors as plain arguments, ` +
          'e.g. `node build-release/install-tools.mjs windows-*`.',
      );
    }
    if (arg === '--tools-dir') {
      const value = argv[++i];
      if (!value || value.startsWith('-')) throw new Error('Missing value for `--tools-dir`.');
      options.toolsDir = value;
    }
    else if (arg === '--help' || arg === '-h') options.help = true;
    else if (arg.startsWith('-') && arg !== '-') throw new Error(`Unknown argument: ${arg}`);
    else {
      // Positional platform selectors. Several may be given, and a single
      // argument may hold a comma-separated list (`darwin,windows`).
      for (const part of arg.split(',')) {
        const selector = part.trim();
        if (selector) options.targets.push(selector);
      }
    }
  }
  return options;
}

/** Prints the tool-install help text. */
function help() {
  console.log(`Usage: node build-release/install-tools.mjs [OPTIONS] [TARGET...]

Installs the tools required to build the Arachnea release bundles on the
current host (${hostLabel()}):

  TARGET...             Provision tools only for matching platforms. Selectors
                        are exact ids (darwin-arm64), family names (darwin,
                        windows, linux), the alias osx (= darwin), \`*\` for every
                        platform, or trailing-\`*\` patterns (darwin-*). Several
                        targets may be listed, space- or comma-separated; quote
                        \`*\` so the shell keeps it.
                        Default: every platform this host can build.
  --help, -h            Show this help.
  --tools-dir <path>    Windows: install missing tools under this directory,
                        with one subdirectory per application. Existing tools are reused.
`);
}

/**
 * Requests confirmation before changing the host toolchain.
 *
 * Windows uses the shared native Y/N prompt. Other hosts read through a
 * readline interface instead of a raw synchronous
 * stdin read: `readSync(0, ...)` fails with EAGAIN when stdin sits in
 * non-blocking mode (e.g. IDE terminals), while readline handles it correctly.
 * The prompt is written explicitly through plain stdout because readline
 * ignores its own prompt string when running without `terminal: true`, which
 * would otherwise leave a silent wait with no visible question.
 */
async function confirmInstallation(description) {
  if (!process.stdin.isTTY) {
    throw new Error(
      `Cannot install ${description} without confirmation in a non-interactive terminal. ` +
        'Run the command interactively.',
    );
  }

  if (process.platform === 'win32') {
    if (!await confirmYesNo(`[install-tools] Install ${description}?`)) {
      throw new Error(`Installation cancelled: ${description}.`);
    }
    return;
  }

  const rl = createInterface({ input: process.stdin, terminal: false });
  try {
    process.stdout.write(`\n[install-tools] Install ${description}? [y/N] `);
    const answer = (await rl.question('')).trim().toLowerCase();
    if (answer !== 'y' && answer !== 'yes') {
      throw new Error(`Installation cancelled: ${description}.`);
    }
  } catch (error) {
    if (error instanceof Error && error.message.startsWith('Installation cancelled')) throw error;
    // A closed stdin (EOF/Ctrl+D) or a stream failure counts as a refusal.
    throw new Error(`Installation cancelled: ${description}.`);
  } finally {
    rl.close();
  }
}

/**
 * Resolves the Rust toolchain context the build will actually use: the `rustc`
 * at the head of PATH, its sysroot, and — when that rustc belongs to a rustup
 * toolchain — the toolchain name. Detection is sysroot-based rather than
 * `rustup target list`-based because a host can have several independent Rust
 * installs on PATH: `rustup target add` only manages rustup's own toolchains,
 * while `cargo build` uses whatever `cargo`/`rustc` precedes on PATH. Returning
 * a `toolchain` of `null` means the active rustc is a standalone install that
 * rustup cannot provision targets for.
 *
 * @returns {{ rustc: string, sysroot: string, toolchain: string|null }}
 */
function resolveRustContext() {
  const rustc = commandPath('rustc');
  if (!rustc) throw new Error('`rustc` is not installed. Install Rust first: https://rustup.rs');
  const res = spawnSync(rustc, ['--print', 'sysroot'], { encoding: 'utf8' });
  if (res.status !== 0) throw new Error('Could not read the Rust toolchain sysroot.');
  const sysroot = res.stdout.trim();

  const list = spawnSync('rustup', ['toolchain', 'list', '-v'], { encoding: 'utf8' });
  let toolchain = null;
  if (list.status === 0 && list.stdout) {
    const normalize = (p) => p.replace(/[\\/]+$/g, '').toLowerCase().replace(/\//g, '\\');
    const wanted = normalize(sysroot);
    for (const line of list.stdout.trim().split(/\r?\n/)) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const tokens = trimmed.split(/\s+/);
      const name = tokens[0];
      const pathToken = tokens[tokens.length - 1];
      // Absolute path check (Windows drive or POSIX root): skip flag-only lines.
      if (!pathToken || !/^[A-Za-z]:[\\/]|^\//.test(pathToken)) continue;
      if (normalize(pathToken) === wanted) {
        toolchain = name;
        break;
      }
    }
  }
  return { rustc, sysroot, toolchain };
}

/**
 * `rustc` looks for the standard library of a target under
 * `<sysroot>/lib/rustlib/<target>/lib`; a missing directory is exactly what
 * produces "can't find crate for `core` / `std`". Checking it directly is the
 * source of truth, unlike `rustup target list` which reflects a different
 * (rustup-managed) install when several Rust toolchains coexist on PATH.
 *
 * @param {string} sysroot - The Rust toolchain sysroot to inspect.
 * @param {string} target - Rust target triple.
 * @returns {boolean} Whether the target's standard library is present.
 */
function targetStdInstalled(sysroot, target) {
  return existsSync(path.join(sysroot, 'lib', 'rustlib', target, 'lib'));
}

/**
 * Returns the subset of the given rustup targets whose standard library is not
 * present in the actual Rust toolchain that will perform the build.
 *
 * @param {string[]} targets - Rust target triples to check.
 * @returns {string[]} The targets missing from the toolchain in use.
 */
function missingRustTargets(targets) {
  const { sysroot } = resolveRustContext();
  return targets.filter((target) => !targetStdInstalled(sysroot, target));
}

/**
 * Installs the given missing Rust targets on the rustup toolchain that owns the
 * rustc in use, after explicit confirmation, then re-verifies them. Throws an
 * actionable error when the rustc in use is not managed by rustup, since such a
 * standalone toolchain cannot be provisioned by rustup.
 *
 * @param {string[]} missing - Rust target triples known to be missing.
 */
async function ensureTargetsInstalled(missing) {
  const context = resolveRustContext();
  if (!context.toolchain) {
    throw new Error(
      `The Rust toolchain that will build is not managed by rustup, so its missing ` +
        `target(s) (${missing.join(', ')}) cannot be installed automatically.\n` +
        `  rustc in use    : ${context.rustc}\n` +
        `  its sysroot     : ${context.sysroot}\n` +
        `This usually happens when a standalone Rust install (e.g. under "C:\\Program Files") ` +
        `precedes rustup's cargo on PATH. Either install the missing target(s) into that ` +
        `toolchain, or reorder PATH so rustup's bin directory comes first (rustup already ` +
        `installs targets there).`,
    );
  }
  await confirmInstallation(`Rust targets: ${missing.join(', ')}`);
  run('rustup', ['target', 'add', '--toolchain', context.toolchain, ...missing]);
  const stillMissing = missingRustTargets(missing);
  if (stillMissing.length > 0) {
    throw new Error(`rustup install reported success but these targets are still missing: ${stillMissing.join(', ')}`);
  }
}

/** Installs rust targets for the given platform entries. */
async function installRustTargets(platforms) {
  const targets = [...new Set(platforms.flatMap((p) => p.needsTargets))];
  if (targets.length === 0) return;
  const missing = missingRustTargets(targets);
  if (missing.length === 0) {
    console.log('\n[install-tools] Required Rust targets are already installed.');
    return;
  }
  await ensureTargetsInstalled(missing);
}

/**
 * Pre-flight guard run by `release.mjs` right before the native `cargo tauri
 * build` of one platform: detects whether its rustup target(s) are installed on
 * the actual Rust toolchain used by the build and, if not, installs them after
 * explicit confirmation so a missing target can never abort the build with a
 * `can't find crate for core/std` failure (e.g. `aarch64-pc-windows-msvc`). It
 * is a no-op when the targets are already present, so calling it for every
 * native build only costs a sysroot probe.
 *
 * @param {object} platform - Enriched platform entry whose native build is
 *   about to run (see `resolvePlatforms` for the `needsTargets` field).
 */
export async function ensurePlatformRustupTargets(platform) {
  const targets = [...new Set(platform.needsTargets ?? [])];
  if (targets.length === 0) return;
  const missing = missingRustTargets(targets);
  if (missing.length === 0) return;
  await ensureTargetsInstalled(missing);
}

/** Installs `cargo-xwin` when a Windows target is built from a non-Windows host. */
async function installCargoXwin(platforms) {
  const needsXwin =
    process.platform !== 'win32' && platforms.some((p) => p.target.includes('windows'));
  if (!needsXwin) return;
  if (!canRun('cargo')) throw new Error('`cargo` is not installed. Install Rust first: https://rustup.rs');
  if (canRun('cargo-xwin')) {
    console.log('\n[install-tools] cargo-xwin is already installed.');
    return;
  }
  console.log('\n[install-tools] Installing cargo-xwin (Windows MSVC cross-linker)...');
  await confirmInstallation('cargo-xwin');
  run('cargo', ['install', 'cargo-xwin', '--locked']);
}

/**
 * Ensures the host Tauri CLI (`cargo tauri`) when at least one buildable
 * platform uses the native method (host-side `cargo tauri build` needs the
 * `cargo-tauri` binary; Docker-built platforms use the in-image CLI instead).
 *
 * Must run after Rust and native build-tool provisioning:
 * the version probe shells out to `cargo`, and installing `tauri-cli` pins the
 * `tauriCliVersion` from `build-config.json` (same version as the cross image).
 */
async function ensureHostTauriCli(buildable) {
  if (!buildable.some((p) => p.method === 'native')) return;
  await ensureTauriCli();
}

/**
 * Returns `true` when the given Debian package is installed (`dpkg-query`
 * reports `install ok installed`). Returns `false` when `dpkg-query` itself
 * is unavailable, so callers fall back to the previous install flow.
 *
 * @param {string} pkg - Debian package name.
 * @returns {boolean} Whether the package is installed.
 */
function isDebPackageInstalled(pkg) {
  if (!canRun('dpkg-query')) return false;
  const result = spawnSync('dpkg-query', ['-W', '-f=${Status}', pkg], {
    encoding: 'utf8',
    windowsHide: true,
  });
  if (result.error || result.status !== 0) return false;
  return String(result.stdout ?? '').includes('install ok installed');
}

/** Installs Linux system packages required by Tauri bundles. */
async function installLinuxSystemDeps() {
  if (process.platform !== 'linux') return;
  const packages = [
    'libwebkit2gtk-4.1-dev',
    // Ayatana fork (Tauri's documented prerequisite): the legacy
    // `libappindicator3-dev` depends on `libappindicator3-1`, which apt reports
    // as conflicting with the `libayatana-appindicator3-1` shipped by Linux
    // Mint/Ubuntu, aborting the whole install.
    'libayatana-appindicator3-dev',
    'librsvg2-dev',
    'patchelf',
    'xdg-utils',
    'zip',
    // OpenSSL dev files (`openssl.pc` + headers): `openssl-sys` locates OpenSSL
    // through pkg-config, so a runtime-only `libssl3` install is not enough.
    'libssl-dev',
    'pkg-config',
    // `boring-sys2`'s build script applies BoringSSL patches through `git`
    // (`ensure_patches_applied`, first step of `build/main.rs`): without it the
    // script panics with `Os { code: 2, kind: NotFound }` at `main.rs:662`.
    'git',
    // `boring-sys2` generates its bindings through `bindgen`, which needs
    // `libclang` (bindgen requirements: `libclang-dev` on Debian; the `clang`
    // package as well to dump preprocessed inputs).
    'clang',
    'libclang-dev',
  ];
  console.log('\n[install-tools] Installing Linux system packages...');
  // Skip the sudo/apt round-trip (password prompt + `apt-get update`) when
  // every package is already present: `apt-get install -y` is idempotent, but
  // asking for it on each run is pure friction.
  const missing = packages.filter((pkg) => !isDebPackageInstalled(pkg));
  if (missing.length === 0) {
    console.log('[install-tools] Linux system packages already installed.');
    return;
  }
  await confirmInstallation(`Linux system packages: ${missing.join(', ')}`);
  run('sudo', ['apt-get', 'update']);
  run('sudo', ['apt-get', 'install', '-y', ...missing]);
}

/**
 * Workspace roots holding a `package.json` that must be installed before the
 * frontend build: the root `front/` project plus each app workspace (`front/`
 * has no npm workspaces field, so every directory installs its own deps).
 */
const FRONTEND_WORKSPACES = ['.', 'public-app', 'admin-app'];

/**
 * Returns `true` when a frontend workspace looks installed (its
 * `node_modules/.package-lock.json` exists and is newer than its
 * `package.json`), so repeat runs skip the `npm install` round-trip instead of
 * reinstalling idempotently.
 *
 * @param {string} dir - Absolute path of the workspace directory.
 * @returns {boolean} Whether dependencies look up to date.
 */
function frontendWorkspaceInstalled(dir) {
  try {
    const marker = path.join(dir, 'node_modules', '.package-lock.json');
    if (!existsSync(marker)) return false;
    const markerTime = statSync(marker).mtimeMs;
    for (const file of ['package.json', 'package-lock.json']) {
      const manifest = path.join(dir, file);
      if (existsSync(manifest) && statSync(manifest).mtimeMs > markerTime) return false;
    }
    return true;
  } catch {
    return false;
  }
}

/**
 * Ensures the frontend workspaces have their dependencies installed before
 * `release.mjs` runs `npm run build`: the app build scripts spawn `run-p` from
 * the local `npm-run-all2` dependency, so a checkout without `node_modules`
 * fails with `'run-p' is not recognized as an internal or external command`.
 * Each workspace installs after a single confirmation, and already-installed
 * ones are skipped (see `frontendWorkspaceInstalled`).
 */
async function ensureFrontendDeps() {
  const { frontendProject } = loadConfig();
  const root = resolveFromRelease(frontendProject);
  const pending = FRONTEND_WORKSPACES.map((workspace) => ({
    workspace,
    dir: path.join(root, workspace),
  })).filter(
    ({ dir }) => existsSync(path.join(dir, 'package.json')) && !frontendWorkspaceInstalled(dir),
  );
  if (pending.length === 0) return;
  if (!canRun('npm')) {
    throw new Error(
      '`npm` is not installed: install Node.js (with npm) before building the frontend ' +
        `(missing dependencies in: ${pending.map(({ workspace }) => workspace).join(', ')}).`,
    );
  }
  await confirmInstallation(
    `frontend dependencies via \`npm install\` in: ${pending.map(({ workspace }) => workspace).join(', ')}`,
  );
  const isWindows = process.platform === 'win32';
  for (const { workspace, dir } of pending) {
    console.log(`\n[install-tools] Installing frontend dependencies in ${workspace}...`);
    // Windows requires cmd.exe for the npm.cmd shim; keep its command fixed.
    if (isWindows) {
      console.log('\n$ cmd.exe /d /s /c npm.cmd install');
      execFileSync('cmd.exe', ['/d', '/s', '/c', 'npm.cmd install'], {
        stdio: 'inherit',
        shell: false,
        cwd: dir,
      });
    } else {
      run('npm', ['install'], { cwd: dir });
    }
  }
}

const LLVM_BIN_DIRS = [
  '/opt/homebrew/opt/llvm/bin',
  '/usr/local/opt/llvm/bin',
  '/opt/homebrew/opt/lld/bin',
  '/usr/local/opt/lld/bin',
];
const REQUIRED_LLVM_TOOLS = ['clang', 'lld-link', 'llvm-rc'];

function hasRequiredLlvmTools() {
  return REQUIRED_LLVM_TOOLS.every((tool) =>
    canRun(tool) || LLVM_BIN_DIRS.some((directory) => existsSync(path.join(directory, tool))),
  );
}

/**
 * Ensures the LLVM tools required by `cargo-xwin` are available when a Windows
 * target is built from a non-Windows host, installing them when missing.
 *
 * @param {object[]} platforms - Resolved platform entries.
 */
async function ensureWindowsCrossLlvmTools(platforms) {
  if (process.platform === 'win32') return;
  if (!platforms.some((p) => p.target.includes('windows'))) return;

  if (hasRequiredLlvmTools()) {
    console.log(`\n[install-tools] LLVM tools (${REQUIRED_LLVM_TOOLS.join(', ')}) found.`);
    return;
  }

  if (process.platform === 'darwin' && canRun('brew')) {
    console.log('\n[install-tools] Installing LLVM and LLD through Homebrew for cargo-xwin...');
    await confirmInstallation('Homebrew packages: llvm, lld');
    run('brew', ['install', 'llvm', 'lld']);
    return;
  }

  if (process.platform === 'linux') {
    console.log('\n[install-tools] Installing LLVM tools for cargo-xwin...');
    await confirmInstallation('Linux packages: clang, lld, llvm');
    run('sudo', ['apt-get', 'update']);
    run('sudo', ['apt-get', 'install', '-y', 'clang', 'lld', 'llvm']);
    return;
  }

  console.warn(
    `[install-tools] Missing LLVM tools: ${REQUIRED_LLVM_TOOLS.join(', ')}. ` +
      'Install LLVM before building Windows targets.',
  );
}

/** Native build tools required by crates with C/C++ build scripts (e.g. BoringSSL). */
const NATIVE_BUILD_TOOLS = ['cmake', 'ninja', 'nasm', 'go', 'perl', 'git', 'c++'];

/**
 * winget ids of the Windows native build tools this tooling can install, keyed
 * by `NATIVE_BUILD_TOOLS` command name. `c++` has no entry: Windows' C++
 * compiler is MSVC `cl.exe`, which comes with the Visual Studio C++ workload
 * (see `windowsNativeMsvcArm64State`) rather than from a standalone package.
 */
const WINDOWS_WINGET_IDS = {
  cmake: 'Kitware.CMake',
  ninja: 'Ninja-build.Ninja',
  nasm: 'NASM.NASM',
  go: 'GoLang.Go',
  perl: 'StrawberryPerl.StrawberryPerl',
  git: 'Git.Git',
};

/**
 * Directories where the Windows native build tools are installed: the
 * `WINDOWS_WINGET_IDS` packages plus the winget "Links" shim directory used by
 * portable packages. Strawberry Perl's `c\bin` (a GCC toolchain) is deliberately
 * left out: having it on PATH makes CMake and the BoringSSL build misdetect the
 * compiler, and only `perl\bin` is needed for the `perl` command.
 *
 * @returns {string[]} Existing candidate directories.
 */
function windowsNativeToolDirs() {
  const programFiles = process.env.ProgramFiles || 'C:\\Program Files';
  const programFilesX86 = process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)';
  const localAppData = process.env.LOCALAPPDATA || '';
  return [
    path.join(programFiles, 'Go', 'bin'),
    path.join(programFiles, 'Git', 'cmd'),
    path.join(programFilesX86, 'Git', 'cmd'),
    localAppData ? path.join(localAppData, 'Programs', 'Git', 'cmd') : '',
    'C:\\Strawberry\\perl\\bin',
    path.join(programFiles, 'NASM'),
    path.join(programFilesX86, 'NASM'),
    path.join(programFiles, 'CMake', 'bin'),
    path.join(programFilesX86, 'CMake', 'bin'),
    path.join(programFiles, 'ninja-build'),
    path.join(programFilesX86, 'ninja-build'),
    localAppData ? path.join(localAppData, 'Microsoft', 'WinGet', 'Links') : '',
  ].filter((dir) => dir && existsSync(dir));
}

/**
 * Prepends `windowsNativeToolDirs()` to the current `PATH` and returns the
 * directories that were added.
 *
 * The Go and Perl installers (and `winget` in general) update the *machine*
 * PATH, which only reaches shells started afterwards. A terminal opened before
 * the install therefore keeps probing the old PATH: the availability check sees
 * tools that are already installed as missing and offers to install them again
 * on every run. Augmenting PATH here keeps both that check and the build itself
 * accurate in such a shell (CMake runs `find_package(Perl REQUIRED)` and
 * BoringSSL spawns `go run`), without requiring a restart.
 *
 * @returns {string[]} Directories that were prepended.
 */
function prependWindowsNativeToolDirs() {
  if (process.platform !== 'win32') return [];
  prependSelectedToolDirs();
  const normalize = (dir) => dir.replace(/[\\/]+$/, '').toLowerCase();
  const current = (process.env.PATH || '').split(path.delimiter).map(normalize);
  const added = windowsNativeToolDirs().filter((dir) => !current.includes(normalize(dir)));
  if (added.length > 0) process.env.PATH = [...added, process.env.PATH].join(path.delimiter);
  return added;
}

/**
 * Returns `true` when a C++ compiler is available on Windows. There is no
 * `c++` command there: BoringSSL is compiled by MSVC `cl.exe`, which CMake and
 * rustc locate through the Visual Studio installation rather than PATH, so the
 * toolset location of the detected Visual Studio is checked before giving up.
 *
 * @returns {boolean} Whether an MSVC/clang-cl C++ compiler was found.
 */
function windowsCxxCompilerAvailable() {
  if (canRun('cl') || canRun('clang++')) return true;
  const vs = findVsInstallation();
  const toolset = vs?.installationPath ? msvcToolsetDir(vs.installationPath) : null;
  const target = process.arch === 'arm64' ? 'arm64' : 'x64';
  return Boolean(toolset && ['Hostarm64', 'Hostx64'].some((host) =>
    existsSync(path.join(toolset, 'bin', host, target, 'cl.exe')),
  ));
}

/**
 * Returns `true` when a native build tool is available on this host.
 *
 * @param {string} tool - Command name from `NATIVE_BUILD_TOOLS`.
 * @returns {boolean} Whether the tool can be used for a build.
 */
function nativeBuildToolAvailable(tool) {
  // Windows has no `c++` command (see `windowsCxxCompilerAvailable`); `ninja`
  // and `go`/`perl` keep the plain command probe on every platform.
  if (tool === 'c++' && process.platform === 'win32') return windowsCxxCompilerAvailable();
  return canRun(tool);
}

/**
 * Returns the VS-provided Ninja directory when `ninja.exe` exists inside the
 * Visual Studio CMake tooling (`Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja`).
 * The build environment augments PATH with this directory automatically.
 *
 * @returns {string|null} Directory containing `ninja.exe`, or `null`.
 */
function windowsVsNinjaDir() {
  if (process.platform !== 'win32') return null;
  const vs = findVsInstallation();
  if (!vs || !vs.installationPath) return null;
  const dir = path.join(vs.installationPath, 'Common7', 'IDE', 'CommonExtensions', 'Microsoft', 'CMake', 'Ninja');
  return existsSync(path.join(dir, 'ninja.exe')) ? dir : null;
}

/** Installs the official NASM ZIP after the caller's Windows tools confirmation. */
async function installWindowsNasmArchive(installDir) {
  const config = loadBuildConfig().windowsNasm;
  const architecture = process.arch === 'ia32' ? 'win32' : 'win64';
  if (!config?.version || !/^[a-f0-9]{64}$/i.test(config.sha256?.[architecture] || '')) {
    throw new Error('Missing NASM ZIP version or SHA-256 in build-release/build-config.json.');
  }
  const archiveName = `nasm-${config.version}-${architecture}.zip`;
  const url = `https://www.nasm.us/pub/nasm/releasebuilds/${config.version}/${architecture}/${archiveName}`;
  const temporary = mkdtempSync(path.join(os.tmpdir(), 'arachnea-nasm-'));
  try {
    console.log(`[install-tools] Downloading official NASM archive: ${url}`);
    const response = await globalThis.fetch(url);
    if (!response.ok) throw new Error(`Download failed: HTTP ${response.status}`);
    const archive = Buffer.from(await response.arrayBuffer());
    const digest = createHash('sha256').update(archive).digest('hex');
    if (digest !== config.sha256[architecture].toLowerCase()) {
      throw new Error(`SHA-256 mismatch for ${url}: expected ${config.sha256[architecture]}, received ${digest}`);
    }
    const archivePath = path.join(temporary, archiveName);
    const extracted = path.join(temporary, 'extracted');
    writeFileSync(archivePath, archive);
    execFileSync('powershell.exe', [
      '-NoProfile', '-NonInteractive', '-Command',
      'Expand-Archive -LiteralPath $env:ARACHNEA_NASM_ZIP -DestinationPath $env:ARACHNEA_NASM_EXTRACT',
    ], {
      stdio: 'inherit', shell: false,
      env: { ...process.env, ARACHNEA_NASM_ZIP: archivePath, ARACHNEA_NASM_EXTRACT: extracted },
    });
    const source = path.join(extracted, `nasm-${config.version}`);
    for (const executable of ['nasm.exe', 'ndisasm.exe']) {
      if (!existsSync(path.join(source, executable))) throw new Error(`NASM archive is missing ${executable}.`);
    }
    copyDir(source, installDir);
    run(path.join(installDir, 'nasm.exe'), ['-v']);
  } catch (error) {
    throw new Error(`Failed to install NASM archive in ${installDir}: ${error.message}`, { cause: error });
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

/**
 * Installs the native build tools required by some crates' build scripts
 * (`cmake`, `ninja`, `nasm`, plus the BoringSSL build prerequisites `go`,
 * `perl`, `git` and a C++ compiler — boring-sys2 applies patches through Git,
 * and BoringSSL's CMake runs `find_package(Perl
 * REQUIRED)` and generates `err_data.c` with `go run`) when missing, through
 * Homebrew on macOS, apt on Linux, and winget on Windows. On Windows, the
 * VS-provided `ninja` and MSVC `cl.exe` count as present because CMake and
 * rustc locate them through the Visual Studio installation; Go and Perl have no
 * such fallback (their absence fails the BoringSSL configure step), so they are
 * installed through winget, and a tool winget cannot provide is reported.
 * With --tools-dir, NASM uses its official ZIP because its NSIS initialization
 * overrides the requested installation directory.
 */
async function ensureNativeBuildTools() {
  // A tool installed by an earlier run stays invisible in a shell started
  // before it (see `prependWindowsNativeToolDirs`): expose the known install
  // locations first, otherwise every run offers to reinstall what is already
  // there.
  const augmented = prependWindowsNativeToolDirs();
  if (augmented.length > 0) {
    console.log(`[install-tools] PATH augmented with installed tools: ${augmented.join(', ')}`);
  }
  let missing = NATIVE_BUILD_TOOLS.filter((tool) => !nativeBuildToolAvailable(tool));
  if (process.platform === 'win32' && missing.includes('ninja') && windowsVsNinjaDir()) {
    console.log('[install-tools] ninja: found inside Visual Studio Build Tools (added to the build PATH).');
    missing = missing.filter((tool) => tool !== 'ninja');
  }
  if (missing.length === 0) {
    console.log(`\n[install-tools] Native build tools (${NATIVE_BUILD_TOOLS.join(', ')}) found.`);
    return;
  }

  if (process.platform === 'darwin' && canRun('brew')) {
    console.log(`\n[install-tools] Installing native build tools through Homebrew: ${missing.join(', ')}...`);
    await confirmInstallation(`Homebrew packages: ${missing.join(', ')}`);
    run('brew', ['install', ...missing]);
    return;
  }
  if (process.platform === 'linux') {
    const packages = missing.map((tool) => {
      if (tool === 'ninja') return 'ninja-build';
      // `c++` is probed as a command but installed as the `g++` package.
      if (tool === 'c++') return 'g++';
      // The `go` and `perl` commands come from the `golang-go` and `perl`
      // packages (same names through Homebrew, hence no mapping needed there).
      if (tool === 'go') return 'golang-go';
      return tool;
    });
    console.log(`\n[install-tools] Installing native build tools: ${packages.join(', ')}...`);
    await confirmInstallation(`Linux packages: ${packages.join(', ')}`);
    run('sudo', ['apt-get', 'install', '-y', ...packages]);
    return;
  }
  if (process.platform === 'win32' && canRun('winget') && missing.some((tool) => WINDOWS_WINGET_IDS[tool])) {
    const installable = missing.filter((tool) => WINDOWS_WINGET_IDS[tool]);
    console.log(`\n[install-tools] Installing Windows native build tools: ${installable.join(', ')}...`);
    const destinations = installable.map((tool) =>
      `${tool}: ${toolInstallDir(tool) || 'installer default'} (${tool === 'nasm' && toolInstallDir(tool) ? 'official ZIP' : 'WinGet'})`,
    );
    await confirmInstallation(`Windows build tools:\n${destinations.join('\n')}`);
    const winget = commandPath('winget') || 'winget';
    console.log('[install-tools] Installers may request administrator rights through a UAC prompt.');
    for (const tool of installable) {
      const id = WINDOWS_WINGET_IDS[tool];
      const installDir = toolInstallDir(tool);
      if (installDir) console.log(`[install-tools] ${tool} installation directory: ${installDir}`);
      if (tool === 'nasm' && installDir) {
        await installWindowsNasmArchive(installDir);
        console.log(`[install-tools] nasm executable: ${selectedToolExecutable('nasm')}`);
        continue;
      }
      const args = [
        'install',
        '--id', id,
        '--exact',
        '--source', 'winget',
        '--accept-package-agreements',
        '--accept-source-agreements',
        // Tool consent was collected above; installer UAC prompts may still appear.
        '--disable-interactivity',
      ];
      if (installDir) {
        args.push('--location', installDir);
        // These MSI packages use properties not supplied by older WinGet manifests.
        if (tool === 'cmake') args.push('--custom', `INSTALL_ROOT="${installDir}"`);
        if (tool === 'perl') args.push('--custom', `INSTALLDIR="${installDir}"`);
      }
      // WinGet must retain the caller's context: elevating it prevents operations
      // on user-scoped packages. It handles installer elevation when required.
      console.log(`\n$ ${winget} ${args.join(' ')}`);
      const result = spawnSync(winget, args, { stdio: 'inherit', shell: false });
      if (result.error || result.status !== 0) {
        const code = result.status === null ? 'n/a' :
          `${result.status} / 0x${(result.status >>> 0).toString(16).toUpperCase()}`;
        const hint = (result.status >>> 0) === 0x8A15007D
          ? ' WinGet prohibits this operation from an administrator context for a user-scoped package. Run the build from a normal, non-elevated terminal.'
          : '';
        if (installDir) {
          throw new Error(`Failed to install ${tool} in ${installDir} (exit ${code}).${result.error ? ` ${result.error.message}` : ''}${hint}`);
        }
        console.warn(
          `[install-tools] \`winget install ${id}\` failed (exit ${code}).${hint} Install it manually before building.`,
        );
      }
      if (installDir) {
        const executable = selectedToolExecutable(tool);
        if (!executable) {
          throw new Error(`The installer did not place ${tool} in the requested directory ${installDir}. Check its installation settings before retrying.`);
        }
        console.log(`[install-tools] ${tool} executable: ${executable}`);
      }
    }
    // winget refreshed the machine PATH: expose the new directories to this run
    // too, then re-check instead of assuming the install succeeded.
    prependWindowsNativeToolDirs();
    missing = missing.filter((tool) => !nativeBuildToolAvailable(tool));
    if (missing.length === 0) {
      console.log(`\n[install-tools] Native build tools (${NATIVE_BUILD_TOOLS.join(', ')}) found.`);
      return;
    }
  }
  const windowsHint =
    process.platform === 'win32'
      ? ' Go: `winget install GoLang.Go`. Perl: `winget install StrawberryPerl.StrawberryPerl`.' +
        ' The C++ compiler comes with the Visual Studio "Desktop development with C++" workload.'
      : '';
  if (missing.includes('git')) {
    throw new Error(
      'Git is required by boring-sys2 to prepare and apply BoringSSL patches, but `git` is still unavailable. ' +
        (process.platform === 'win32' ? 'Install it with `winget install --id Git.Git --exact --source winget`, then retry.' :
          'Install Git through your system package manager, then retry.'),
    );
  }
  console.warn(
    `[install-tools] Missing native build tools: ${missing.join(', ')}. Install them before building.${windowsHint}`,
  );
}
/** Ensures bindgen can load a libclang DLL matching the Rust host architecture. */
async function ensureWindowsLibclang(platforms) {
  if (process.platform !== 'win32' || !platforms.some((platform) => platform.method === 'native')) return;
  const installed = findWindowsLibclang();
  if (installed) {
    console.log(`[install-tools] libclang found: ${installed}`);
    return;
  }
  const architecture = windowsRustHostArch();
  if (process.env.LIBCLANG_PATH) {
    throw new Error(`LIBCLANG_PATH=${process.env.LIBCLANG_PATH} contains no libclang DLL compatible with the Rust ${architecture} host. Correct or unset it before rebuilding.`);
  }
  if (!canRun('winget')) throw new Error('bindgen requires a native libclang DLL. Install LLVM for the Rust host architecture or provide LIBCLANG_PATH; automatic installation requires WinGet.');
  const installDir = toolInstallDir('llvm');
  await confirmInstallation(`LLVM (${architecture}) with libclang through WinGet${installDir ? ` in ${installDir}` : ''}`);
  run('winget', [
    'install', '--id', 'LLVM.LLVM', '--exact', '--source', 'winget',
    '--architecture', architecture === 'ia32' ? 'x86' : architecture,
    ...(installDir ? ['--location', installDir] : []),
    '--accept-source-agreements', '--accept-package-agreements', '--disable-interactivity',
  ]);
  const library = findWindowsLibclang();
  if (!library) throw new Error(`LLVM installation completed but no libclang DLL compatible with the Rust ${architecture} host was found. Set LIBCLANG_PATH to its bin directory and retry.`);
  console.log(`[install-tools] libclang found: ${library}`);
}

/** Includes bounded excerpts from this installation attempt's Visual Studio logs. */
function visualStudioInstallError(message, startedAt, cause) {
  const details = [message];
  try {
    const logs = readdirSync(os.tmpdir())
      .filter((name) => /^dd_(bootstrapper|client|installer|setup).*\.log$/i.test(name))
      .flatMap((name) => {
        const file = path.join(os.tmpdir(), name);
        try {
          const stat = statSync(file);
          return stat.isFile() && stat.size > 0 && stat.mtimeMs >= startedAt - 2000 ? [{ file, stat }] : [];
        } catch { return []; }
      })
      .sort((a, b) => b.stat.mtimeMs - a.stat.mtimeMs)
      .slice(0, 4);
    for (const { file, stat } of logs) {
      details.push(`Visual Studio log: ${file}`);
      let fd;
      try {
        fd = openSync(file, 'r');
        const header = Buffer.alloc(2);
        readSync(fd, header, 0, header.length, 0);
        const offset = Math.max(0, stat.size - 65536);
        const buffer = Buffer.alloc(stat.size - offset);
        const length = readSync(fd, buffer, 0, buffer.length, offset);
        const encoding = header[0] === 0xff && header[1] === 0xfe ? 'utf16le' : 'utf8';
        const lines = buffer.subarray(0, length).toString(encoding).split(/\r?\n/).filter((line) => line.trim());
        const errors = lines.filter((line) => /error|fail|exception|erreur|échec|overlap|chevauch|exit code [1-9]|HRESULT|0x8[0-9a-f]{7}/i.test(line));
        details.push(...(errors.length ? errors.slice(-12) : lines.slice(-6)).map((line) => line.slice(0, 1000)));
      } catch (error) {
        details.push(`Could not read log: ${error.message}`);
      } finally {
        if (fd !== undefined) closeSync(fd);
      }
    }
  } catch (error) {
    details.push(`Could not locate Visual Studio logs: ${error.message}`);
  }
  details.push('Inspect the latest %TEMP%\\dd_bootstrapper*, %TEMP%\\dd_client*, %TEMP%\\dd_installer* and %TEMP%\\dd_setup* logs for the installer failure reason.');
  return new Error(details.join('\n'), { cause });
}

/**
 * Adds the missing Visual Studio components (MSVC ARM64 build tools and the
 * C++ Clang Compiler for Windows) to the current VS installation through
 * `vs_installer.exe`, then re-verifies the ARM64 toolchain state.
 *
 * @param {object} state - Output of `windowsNativeMsvcArm64State()`.
 */
async function addVsComponents(state) {
  if (!state.vs?.installationPath) {
    throw new Error(
      'Cannot modify Visual Studio components: no Visual Studio installation was detected. ' +
        'Open Visual Studio Installer and finish or repair the Build Tools installation, then retry. ' +
        'If a restart is requested, restart Windows first. Check %TEMP%\\dd_bootstrapper* and ' +
        '%TEMP%\\dd_setup* for installation errors.',
    );
  }
  const components = [];
  if (!state.msvcArm64ClPath) {
    components.push('Microsoft.VisualStudio.Component.VC.Tools.ARM64');
  }
  if (!state.toolset) components.push('Microsoft.VisualStudio.Workload.VCTools');
  if (!state.clangClPath || !state.clangPath) components.push('Microsoft.VisualStudio.Component.VC.Llvm.Clang');
  if (components.length === 0) return;

  const vsWhere = vsWhereExe();
  const installer = vsWhere ? path.join(path.dirname(vsWhere), 'vs_installer.exe') : '';
  if (!installer || !existsSync(installer)) {
    throw new Error(
      'The Visual Studio installer (`vs_installer.exe`) was not found. Run the Visual Studio ' +
        `Installer manually to add the missing components: ${components.join(', ')}`,
    );
  }

  console.log(`\n[install-tools] Adding Visual Studio Build Tools components: ${components.join(', ')}...`);
  await confirmInstallation(`Visual Studio Build Tools components: ${components.join(', ')}`);
  const installerArgs = [
    'modify',
    '--installPath',
    state.vs.installationPath,
    ...components.flatMap((component) => ['--add', component]),
    '--includeRecommended',
    '--quiet',
    '--norestart',
    // Skip the installer self-update / channel feed checks: those extra network
    // round-trips can be cancelled in constrained (elevated-from-unelevated)
    // contexts and are not needed to add components.
    '--noUpdateInstaller',
  ];
  // `setup.exe` with `--quiet`/`--passive` must run elevated (UAC); an
  // unelevated run exits 5007. When the current process is not elevated, re-run
  // the command through `Start-Process -Verb RunAs`. The installer is
  // synchronous here and returns 3010 when a reboot is required but the
  // operation itself succeeded; `--wait` is not a valid `modify` option on this
  // installer version.
  const startedAt = Date.now();
  let status;
  if (isElevated()) {
    status = spawnSync(installer, installerArgs, { stdio: 'inherit' }).status;
  } else {
    const message = `\n[install-tools] Visual Studio needs administrator rights to modify components. ` +
      'A UAC prompt will appear — please accept it.';
    console.log(message);
    status = runElevatedSync(installer, installerArgs);
  }
  if (status !== 0 && status !== 3010) {
    throw visualStudioInstallError(`Visual Studio component installation failed (exit ${status}).`, startedAt);
  }
  console.log('[install-tools] Visual Studio component installation finished.');

  const after = windowsNativeMsvcArm64State();
  if (!after.ok) {
    throw new Error(
      `Visual Studio reported a finished component installation but the following parts are ` +
        `still missing: ${after.missing.join(', ')}.\n` +
        'The Visual Studio installer can silently cancel a quiet modify when it is launched ' +
        'from an unelevated context. Open a terminal AS ADMINISTRATOR (right-click the terminal, ' +
        '"Run as administrator") and re-run this command, or finish the installation manually in ' +
        'the Visual Studio Installer UI (Modify > Individual components > check "MSVC v143 - VS 2022 ' +
        'C++ ARM64 build tools" and "C++ Clang Compiler for Windows", then Modify).',
    );
  }
  console.log('\n[install-tools] MSVC ARM64 toolchain, clang and clang-cl are now installed.');
}

/**
 * Ensures the native Windows MSVC ARM64 C/C++ toolchain when a Windows host
 * natively builds `aarch64-pc-windows-msvc` or compiles Cargo tools on an ARM64
 * host. Two Visual Studio Build Tools
 * components are required:
 * - the **MSVC ARM64 build tools** (compiler + CRT libraries, used by rustc
 *   to link Windows ARM64 executables);
 * - **clang** and **clang-cl** ("C++ Clang Compiler for Windows"), required
 *   to compile/assemble C for `aarch64-pc-windows-msvc`; `ring` invokes clang.
 *
 * Missing components are installed automatically after explicit confirmation;
 * when no Visual Studio installation exists at all, `winget` installs the
 * Build Tools (C++ workload) first.
 *
 * @param {object[]} platforms - Resolved platform entries.
 */
async function ensureWindowsArm64MsvcToolchain(platforms) {
  if (process.platform !== 'win32') return;
  const needsArm64 = platforms.some(
    (p) => p.buildable && p.method === 'native' &&
      (process.arch === 'arm64' || p.target === 'aarch64-pc-windows-msvc'),
  );
  if (!needsArm64) return;

  const state = windowsNativeMsvcArm64State();
  if (state.ok) {
    console.log('\n[install-tools] MSVC ARM64 toolchain, clang and clang-cl found (Windows ARM64 C/C++ build OK).');
    return;
  }
  console.log(`\n[install-tools] Missing Windows ARM64 C/C++ toolchain parts: ${state.missing.join(', ')}.`);

  if (state.vs && state.vs.installationPath) {
    await addVsComponents(state);
    return;
  }

  if (canRun('winget')) {
    const installDir = toolInstallDir('visual-studio', 'install');
    await confirmInstallation('Visual Studio Build Tools 2022 (C++ workload) through winget' +
      (installDir ? ` in ${installDir}` : ''));
    const override = [
      '--wait',
      '--quiet',
      '--norestart',
      '--includeRecommended',
      '--add', 'Microsoft.VisualStudio.Workload.VCTools',
      '--add', 'Microsoft.VisualStudio.Component.VC.Tools.ARM64',
      '--add', 'Microsoft.VisualStudio.Component.VC.Llvm.Clang',
      ...(installDir ? [
        '--installPath', `"${installDir}"`,
        '--path', `cache="${toolInstallDir('visual-studio', 'cache')}"`,
        '--path', `shared="${toolInstallDir('visual-studio', 'shared')}"`,
      ] : []),
    ].join(' ');
    const startedAt = Date.now();
    try {
      run('winget', [
        'install', '--id', 'Microsoft.VisualStudio.2022.BuildTools', '--exact', '--source', 'winget',
        '--override', override,
        '--accept-source-agreements', '--accept-package-agreements',
        '--disable-interactivity', '--silent',
      ]);
    } catch (error) {
      throw visualStudioInstallError(`Visual Studio Build Tools installation failed: ${error.message}`, startedAt, error);
    }
  } else {
    throw new Error(
      'No Visual Studio Build Tools installation found and `winget` is not available. ' +
        'Install Visual Studio Build Tools 2022 with the "Desktop development with C++" workload ' +
        '(including the MSVC ARM64 build tools and the C++ Clang Compiler for Windows) before ' +
        'building aarch64-pc-windows-msvc.',
    );
  }

  // Verify that the requested ARM64 components were actually installed.
  const after = windowsNativeMsvcArm64State();
  if (!after.vs?.installationPath) {
    const vsWhere = vsWhereExe();
    throw new Error(
      'WinGet completed, but no Visual Studio Build Tools installation was detected. ' +
        'The bootstrapper may have failed or Windows may need a restart. ' +
        'Open Visual Studio Installer and finish or repair Build Tools before retrying. ' +
        'Check %TEMP%\\dd_bootstrapper* and %TEMP%\\dd_setup* for installation errors. ' +
        (vsWhere
          ? `Inspect registered installations with: "${vsWhere}" -all -products * -format json -utf8`
          : 'The Visual Studio Installer vswhere.exe utility is also missing.'),
    );
  }
  const requestedDir = toolInstallDir('visual-studio', 'install');
  if (requestedDir && path.resolve(after.vs.installationPath).toLowerCase() !== path.resolve(requestedDir).toLowerCase()) {
    throw new Error(`Visual Studio was not installed in the requested directory ${requestedDir}; detected ${after.vs.installationPath}.`);
  }
  if (!after.ok) await addVsComponents(after);
}

/**
 * Ensures the NSIS compiler is available for cross builds: installs the native
 * `makensis` (Homebrew on macOS) and creates a `makensis.exe` shim in the
 * cross-tools directory, since the Tauri NSIS bundler looks for the
 * Windows-style executable name even on non-Windows hosts.
 *
 * @param {object[]} platforms - Resolved platform entries.
 */
async function ensureMakensis(platforms) {
  if (process.platform === 'win32') return;
  if (!platforms.some((p) => p.target.includes('windows'))) return;

  if (!canRun('makensis')) {
    if (process.platform === 'darwin' && canRun('brew')) {
      console.log('\n[install-tools] Installing makensis through Homebrew (NSIS compiler)...');
      await confirmInstallation('Homebrew package: makensis');
      run('brew', ['install', 'makensis']);
    } else {
      console.warn('[install-tools] `makensis` not found. Install NSIS before building Windows targets.');
      return;
    }
  }

  const native = commandPath('makensis');
  if (!native) {
    console.warn('[install-tools] Could not resolve the native `makensis` path; skipping shim creation.');
    return;
  }

  mkdirSync(CROSS_TOOLS_BIN_DIR, { recursive: true });
  const shimPath = path.join(CROSS_TOOLS_BIN_DIR, 'makensis.exe');
  writeFileSync(shimPath, `#!/bin/sh\nexec "${native}" "$@"\n`);
  chmodSync(shimPath, 0o755);
  console.log(`[install-tools] Created makensis.exe shim at ${shimPath} (-> ${native}).`);
}

/**
 * Ensures the Docker cross image is built when some selected platforms produce
 * anything through Docker (portable Linux/macOS binaries and/or the Linux
 * installers bundled inside the image). Because the first build pulls the
 * large base image (Rust + osxcross + Apple SDK), it requires confirmation
 * like every other host change.
 *
 * Platforms are filtered on their *resolved* `method`, not the static
 * `needsDockerBuild` eligibility: a `build: docker` platform the host builds
 * natively (e.g. `linux-x86_64` on a Linux host, method `native`) must not
 * pull Docker into the run.
 *
 * @param {object[]} platforms - Resolved platform entries.
 */
async function ensureDockerCrossBuild(platforms) {
  const buildPlatforms = platforms.filter((p) => p.method === 'docker');
  if (buildPlatforms.length === 0) return;
  // Fail fast when Docker is missing or not running (on Linux a missing CLI
  // first offers the automatic Docker Engine install), instead of prompting
  // for an image build that cannot start.
  await assertDocker();
  if (crossImagePresent()) {
    console.log(`\n[install-tools] Docker cross image already built for: ${buildPlatforms.map((p) => p.id).join(', ')}.`);
    return;
  }
  console.log(`\n[install-tools] Building the Docker cross image for: ${buildPlatforms.map((p) => p.id).join(', ')}.`);
  await confirmInstallation(
    'the Arachnea cross-build Docker image (first run pulls the base rust + osxcross image and builds both amd64 and arm64 ports — the arm64 half compiles its Tauri CLI under QEMU emulation)',
  );
  await ensureCrossImage();
}

/** Installs every tool required to build the given platforms on this host.
 *
 * @param {object[]} platforms - Resolved platform entries (see `lib.mjs`).
 * @param {{frontendDeps?: boolean}} [options] - Set `frontendDeps: false` when
 *   the caller will not run the frontend build (`--skip-build`,
 *   `--no-frontend-build`), so the workspaces are left untouched.
 */
export async function installTools(platforms, options = {}) {
  const buildable = platforms.filter((p) => p.buildable);
  const skipped = platforms.filter((p) => !p.buildable);
  for (const platform of skipped) {
    console.warn(
      `[install-tools] Skipping \`${platform.id}\`: none of [${platform.bundles.join(', ')}] ` +
        `can be built on host ${hostLabel()} (bundles with installer types cannot be cross-produced).`,
    );
  }
  if (buildable.length === 0) {
    console.warn('[install-tools] No platform is buildable on this host.');
    return;
  }
  const targets = [...new Set(buildable.flatMap((p) => p.needsTargets))];
  console.log(`[install-tools] Host: ${hostLabel()}`);
  // Redirect cargo's target directory off VirtualBox shared folders / network
  // mounts first: every `cargo` below (rustup probes, installs, builds)
  // inherits `process.env`, so this must run before anything shells out to
  // cargo. Offers `~/.cache/arachnea-target` with confirmation.
  await ensureLocalTargetDir();
  // Offer to install Rust itself first: the rustc floor check below and every
  // `cargo`/`rustup` step need a toolchain on the PATH. On refusal (or in a
  // non-interactive terminal) this throws the usual "install Rust first" error.
  await ensureRustToolchain();
  // Fail fast before provisioning anything: an outdated rustc would reject the
  // locked dependency graph (e.g. foyer@0.22.4+ requires rustc >= 1.91.0).
  // Offers `rustup update` with confirmation when interactive.
  await ensureRustcVersion();
  console.log(`[install-tools] Toolchain targets to ensure: ${targets.join(', ') || '(none)'}`);
  // Docker-built targets compile inside the container via osxcross/its own
  // toolchains, so only install host rustup targets for natively-built ones.
  await installRustTargets(buildable.filter((p) => p.method !== 'docker'));
  // Cargo installs compile host binaries too, so provision MSVC and native
  // dependencies before installing tauri-cli or cargo-xwin.
  await ensureWindowsArm64MsvcToolchain(buildable);
  await ensureNativeBuildTools();
  await ensureWindowsLibclang(buildable);
  // Host `cargo tauri build` needs the `cargo-tauri` binary; `install-tools`
  // never installed it (the CLI version was only forwarded to the Docker
  // image), so native Linux runs failed with `no such command: 'tauri'`.
  await ensureHostTauriCli(buildable);
  // Frontend workspaces: the app build scripts spawn the local `run-p`, so a
  // checkout without `node_modules` fails the shared frontend build below.
  // Skipped only when this run never builds the frontend.
  if (options.frontendDeps !== false) await ensureFrontendDeps();
  await installCargoXwin(buildable);
  await ensureWindowsCrossLlvmTools(buildable);
  await ensureMakensis(buildable);
  await installLinuxSystemDeps();
  await ensureDockerCrossBuild(buildable);
  if (!canRun('zip')) {
    console.warn('[install-tools] `zip` not found. The Windows portable archive will use an alternative tool.');
  }
  console.log('[install-tools] Done.');
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    help();
    return;
  }
  configureToolInstallDir(options.toolsDir);
  const config = loadConfig();
  const platforms = resolvePlatforms(config, options.targets);
  await installTools(platforms);
}

// Only run the CLI when this file is the entry point, so that importing
// `installTools` from `release.mjs` does not trigger the installer.
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
