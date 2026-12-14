// Shared helpers for the Arachnea release tooling.
import {
  readFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  copyFileSync,
  readdirSync,
  statSync,
  rmSync,
  writeFileSync,
  openSync,
  readSync,
  closeSync,
} from 'node:fs';
import { createHash } from 'node:crypto';
import { gunzipSync, gzipSync } from 'node:zlib';
import { spawnSync, execFileSync } from 'node:child_process';
import { createInterface } from 'node:readline/promises';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  APP_PACKAGE,
  PORTABLE_PACKAGE,
  dockerBundlesFor,
  hostId,
  hostPlatformSelector,
  isMacTarget,
  knownPackageNames,
  needsDockerBuild,
  normalizeSelector,
  productionMethod,
  usableBundlesFor,
} from './capabilities.mjs';

/**
 * Filesystem types known to lose cargo build-script outputs: `serde_core`'s
 * build script writes `private.rs` into its `OUT_DIR`, but on VirtualBox
 * shared folders (`vboxsf`) the freshly created `out/` directory stays empty,
 * so the later `include!(concat!(env!("OUT_DIR"), "/private.rs"))` fails with
 * `couldn't find file .../out/private.rs` even after `cargo clean`. Network
 * and non-POSIX mounts (NFS/CIFS/exFAT/…) show the same class of failures.
 */
const UNRELIABLE_TARGET_FSTYPES = new Set([
  'vboxsf',
  'vboxfs',
  'vmhgfs',
  'vmhgfs-fuse',
  'nfs',
  'nfs4',
  'cifs',
  'smbfs',
  'smb',
  'fuse.sshfs',
  'sshfs',
  'exfat',
  'vfat',
  'ntfs',
  'ntfs3',
  'fuseblk',
]);

/**
 * Returns the filesystem type backing `dir` on Linux (via `stat -f -c %T`),
 * or `null` when it cannot be determined (non-Linux hosts, missing `stat`).
 *
 * @param {string} dir - Directory whose mount should be inspected.
 * @returns {string|null} Filesystem type, e.g. `ext4`, `vboxsf`.
 */
export function targetFsType(dir) {
  if (process.platform !== 'linux') return null;
  const result = spawnSync('stat', ['-f', '-c', '%T', dir], { encoding: 'utf8', windowsHide: true });
  if (result.error || result.status !== 0) return null;
  const fstype = String(result.stdout ?? '').trim();
  return fstype || null;
}

/**
 * Returns `true` when cargo's target directory lives on a filesystem known to
 * lose build-script outputs (see `UNRELIABLE_TARGET_FSTYPES`). Such mounts
 * must be escaped through `CARGO_TARGET_DIR` (see `ensureLocalTargetDir`)
 * instead of building in the workspace `target/`.
 *
 * @param {string} [targetDir] - Target directory to inspect (default: the
 *   effective cargo target dir for the workspace).
 * @returns {boolean} Whether the target dir sits on an unreliable mount.
 */
export function isUnreliableTargetFs(targetDir = path.join(ROOT, 'server', 'target')) {
  const fstype = targetFsType(targetDir);
  return !!fstype && UNRELIABLE_TARGET_FSTYPES.has(fstype);
}

/**
 * Redirects cargo's target directory to a local filesystem when the workspace
 * `target/` sits on an unreliable mount (VirtualBox shared folder, network or
 * non-POSIX filesystem): build-script outputs written there (e.g.
 * `serde_core`'s `OUT_DIR/private.rs`) silently vanish, failing the build with
 * `couldn't find file .../out/private.rs` even after `cargo clean` — cleaning
 * cannot help since every rebuild recreates the same empty `out/` directory.
 * Sets `process.env.CARGO_TARGET_DIR` (inherited by every spawned `cargo`)
 * after the standard `[y/N]` confirmation; an explicit user-provided
 * `CARGO_TARGET_DIR` and non-interactive terminals keep the previous behavior
 * (an error explaining the redirect instead of building into the broken mount).
 */
export async function ensureLocalTargetDir() {
  if (process.env.CARGO_TARGET_DIR) return;
  const workspaceTarget = path.join(ROOT, 'server', 'target');
  const fstype = targetFsType(workspaceTarget);
  if (!fstype || !UNRELIABLE_TARGET_FSTYPES.has(fstype)) return;
  const local = path.join(os.homedir(), '.cache', 'arachnea-target');
  const reason =
    `the workspace target directory is on a \`${fstype}\` mount (${workspaceTarget}), ` +
    'where cargo build-script outputs silently vanish ' +
    "(`couldn't find file .../serde_core-*/out/private.rs` even after `cargo clean`)";
  if (!process.stdin.isTTY) {
    throw new Error(
      `${reason}. Set CARGO_TARGET_DIR to a local directory (e.g. \`export CARGO_TARGET_DIR=\"${local}\"\`) and retry.`,
    );
  }
  const ok = await confirmYesNo(
    `[release] ${reason}. Redirect this run to a local target directory (${local}) with CARGO_TARGET_DIR?`,
  );
  if (!ok) {
    throw new Error(
      `${reason}. Set CARGO_TARGET_DIR to a local directory (e.g. \`export CARGO_TARGET_DIR=\"${local}\"\`) and retry.`,
    );
  }
  mkdirSync(local, { recursive: true });
  process.env.CARGO_TARGET_DIR = local;
  console.log(`[release] Using local CARGO_TARGET_DIR=${local} (workspace target is on \`${fstype}\`).`);
}

const RELEASE_DIR = path.dirname(fileURLToPath(import.meta.url));

/**
 * Directory holding cross-compilation command shims (e.g. a `makensis.exe`
 * wrapper around the native `makensis`, required by the Tauri NSIS bundler).
 */
export const CROSS_TOOLS_BIN_DIR = path.join(os.homedir(), '.arachnea-cross-tools', 'bin');

/** Repository root (parent of `build-release/`). */
export const ROOT = path.resolve(RELEASE_DIR, '..');

/** Path of the release tooling directory. */
export const releaseDir = () => RELEASE_DIR;

/** Resolves a config-relative path against the release directory. */
export const resolveFromRelease = (p) => path.resolve(RELEASE_DIR, p);

/** Resolves a config-relative path against the repository root. */
export const resolveFromRoot = (p) => path.resolve(ROOT, p);

/** Loads `release-config.json`. */
export function loadConfig() {
  return JSON.parse(readFileSync(path.join(RELEASE_DIR, 'release-config.json'), 'utf8'));
}

/**
 * Reads the application version from the workspace `[workspace.package]`
 * section of `server/Cargo.toml` (single source of truth).
 *
 * @returns {string} The semantic version, e.g. `0.1.0`.
 */
export function parseWorkspaceVersion() {
  const config = loadConfig();
  const text = readFileSync(resolveFromRelease(config.versionSource), 'utf8');
  for (const section of text.split(/^\s*\[/m)) {
    if (section.startsWith('workspace.package]')) {
      const match = section.match(/^\s*version\s*=\s*"([^"]+)"/m);
      if (match) return match[1];
    }
  }
  throw new Error('Could not find `[workspace.package] version` in server/Cargo.toml');
}

/**
 * Tests a platform id against a selector. Accepted forms (after alias
 * normalization, e.g. `osx` -> `darwin`):
 * - a `*` wildcard pattern (`darwin-*`),
 * - an exact platform id (`darwin-arm64`),
 * - a bare family name matching every platform of that family
 *   (`darwin` matches `darwin-arm64`, `darwin-universal`, ...).
 *
 * @param {string} id - Platform identifier.
 * @param {string} selector - Exact id, family name, or wildcard pattern.
 * @returns {boolean} `true` when the id matches.
 */
function matchesSelector(id, selector) {
  if (selector.includes('*')) {
    const regex = new RegExp(
      `^${selector.split('*').map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('.*')}$`,
    );
    return regex.test(id);
  }
  return id === selector || id.startsWith(`${selector}-`);
}

/**
 * Merges common and platform-specific portable option lists, preserving order
 * and dropping duplicates (common values first, platform values after).
 *
 * @param {Array<string>} [common] - Common `portable` list from the config root.
 * @param {Array<string>} [local] - Platform-level `portable` list.
 * @returns {string[]} Merged, de-duplicated list.
 */
function mergePortableList(common = [], local = []) {
  return [...new Set([...common, ...local])];
}

/**
 * Enriches platform entries with the bundles usable on this host.
 *
 * @param {object} config - Loaded release configuration.
 * @param {string[]} [selectors] - When non-empty, keep only platforms whose id
 *   matches one of the selectors. Selectors are exact ids, bare family names
 *   (`darwin`, `windows`, `linux`, and aliases like `osx`), or `*` patterns
 *   like `darwin-*`. They may repeat or be comma-separated upstream.
 * @param {object} [options] - Resolution options.
 * @param {boolean} [options.forceUseDockerBuilder] - Route every Docker-capable
 *   platform through the cross-build image even when this host could produce
 *   it natively (targets not managed by the image stay native).
 * @param {Set<string>|null} [options.packages] - Package selection from
 *   `--package` (see `normalizePackages`); `null`/absent keeps every package
 *   declared by the platform.
 * @returns {object[]} Platform entries with `usable`, `runner`, `needsTargets`,
 *   `buildable` and `packages` (`{ portable, app }`) fields added, in
 *   configuration order. `bundles` and `usable` are narrowed to the package
 *   selection, while the production method stays based on the declared bundles.
 *   Portable platforms get their `portable.include`/`portable.exclude` merged
 *   with the common `config.portable.include`/`.exclude` lists (platform values
 *   appended).
 */
export function resolvePlatforms(config, selectors = [], options = {}) {
  const packages = options.packages ?? null;
  const wantsPackage = (name) => !packages || packages.has(name);
  const platforms = config.platforms.map((platform) => {
    // Host capability and production method stay derived from the *declared*
    // bundles: narrowing them to the `--package` selection must not turn a
    // natively packaged platform into a Docker (or unbuildable) one.
    const { usable, runner, needsTargets } = usableBundlesFor(platform, platform.bundles);
    const method = productionMethod(platform, usable, options.forceUseDockerBuilder === true);
    const declaredBundles = platform.bundles ?? [];
    const selectedBundles = packages
      ? declaredBundles.filter((bundle) => packages.has(bundle))
      : declaredBundles;
    let portable = platform.portable;
    if (portable) {
      const common = config.portable ?? {};
      portable = {
        ...portable,
        include: mergePortableList(common.include, portable.include),
        exclude: mergePortableList(common.exclude, portable.exclude),
      };
    }
    return {
      ...platform,
      bundles: selectedBundles,
      usable: usable.filter((bundle) => selectedBundles.includes(bundle)),
      runner,
      needsTargets,
      method,
      needsDockerBuild: needsDockerBuild(platform),
      buildable: method !== 'none',
      portable,
      packages: {
        portable: Boolean(portable) && wantsPackage(PORTABLE_PACKAGE),
        app: Boolean(portable) && isMacTarget(platform) && wantsPackage(APP_PACKAGE),
      },
    };
  });

  const normalized = (selectors ?? []).map((selector) => normalizeSelector(selector.trim()));
  if (normalized.length === 0) return platforms;

  const selected = new Set();
  const unmatched = [];
  for (const selector of normalized) {
    const matched = platforms.filter((platform) => matchesSelector(platform.id, selector));
    if (matched.length === 0) unmatched.push(selector);
    for (const platform of matched) selected.add(platform);
  }
  if (unmatched.length > 0) {
    const known = platforms.map((p) => p.id).join(', ');
    throw new Error(`No platform matches: ${unmatched.join(', ')}. Known platforms: ${known}`);
  }
  return platforms.filter((platform) => selected.has(platform));
}

/**
 * Normalizes the `--package` selection into the set of packages to produce.
 *
 * Accepted names are the installer bundle types declared in
 * `release-config.json` (`nsis`, `msi`, `dmg`, `deb`, `rpm`, `appimage`), plus
 * `portable` (portable archive) and `app` (macOS `.app` archive); `all` and `*`
 * select every declared package.
 *
 * @param {object} config - Release configuration.
 * @param {string[]} [selectors] - Raw `--package` values (comma-separated lists
 *   accepted).
 * @returns {Set<string>|null} Selected package names, or `null` for "all".
 * @throws {Error} When a name is not part of the configuration vocabulary.
 */
export function normalizePackages(config, selectors = []) {
  const known = knownPackageNames(config);
  const names = new Set();
  for (const selector of selectors) {
    for (const part of String(selector).split(',')) {
      const name = part.trim().toLowerCase();
      if (!name) continue;
      if (name === 'all' || name === '*') return null;
      if (!known.includes(name)) {
        throw new Error(`Unknown package: ${name}. Known packages: ${known.join(', ')} (or "all").`);
      }
      names.add(name);
    }
  }
  return names.size > 0 ? names : null;
}

/**
 * Package kinds a resolved platform will actually produce: the installer bundle
 * types usable on this host (native) or inside the cross image (Docker), plus
 * the portable archive and the macOS `.app` archive when they are selected.
 *
 * @param {object} platform - A platform entry returned by `resolvePlatforms`.
 * @returns {string[]} Produced package names (bundle types, `portable`, `app`).
 */
export function producedPackages(platform) {
  if (!platform.buildable) return [];
  const installers = platform.method === 'native' ? platform.usable : dockerBundlesFor(platform);
  const produced = [...installers];
  if (platform.packages?.portable) produced.push(PORTABLE_PACKAGE);
  if (platform.packages?.app) produced.push(APP_PACKAGE);
  return produced;
}

/** Current host label for logging. */
export function hostLabel() {
  return hostId() ?? process.platform;
}

/**
 * Selectors used when the command line carries none: the platform id matching
 * the host OS and CPU (see `hostPlatformSelector`). Returns an empty list —
 * which `resolvePlatforms` reads as "every platform" — when the host OS itself
 * is not part of the mapping.
 *
 * @returns {string[]} Default platform selectors.
 */
export function defaultSelectors() {
  const selector = hostPlatformSelector();
  return selector ? [selector] : [];
}

/** Runs an executable synchronously with separate arguments; invoke explicit interpreters at their call sites. */
export function run(cmd, args, opts = {}) {
  console.log(`\n$ ${cmd} ${args.join(' ')}`);
  const result = spawnSync(cmd, args, { stdio: 'inherit', ...opts, shell: false });
  if (result.error) throw new Error(`Failed to start ${cmd}: ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`Command failed (exit ${result.status}): ${cmd} ${args.join(' ')}`);
  }
  return result;
}

/** Returns `true` when the given command exists on the PATH. */
export function canRun(cmd) {
  const where = process.platform === 'win32' ? 'where' : 'which';
  return spawnSync(where, [cmd], { stdio: 'ignore' }).status === 0;
}

/**
 * Resolves the absolute path of a command available on the PATH.
 *
 * @param {string} cmd - Command name to resolve.
 * @returns {string|null} Absolute path, or `null` when not found.
 */
export function commandPath(cmd) {
  const where = process.platform === 'win32' ? 'where' : 'which';
  const result = spawnSync(where, [cmd], { encoding: 'utf8' });
  if (result.status !== 0 || !result.stdout) return null;
  const first = result.stdout.trim().split(/\r?\n/)[0];
  return first || null;
}

/** Returns the selected Windows application directory or one of its subdirectories. */
export function toolInstallDir(application, ...subdirectories) {
  return process.env.ARACHNEA_TOOLS_DIR ? path.join(process.env.ARACHNEA_TOOLS_DIR, application, ...subdirectories) : null;
}

/** Applies --tools-dir without creating directories or changing the persisted environment. */
export function configureToolInstallDir(directory) {
  if (directory === undefined) return;
  if (process.platform !== 'win32') {
    throw new Error('`--tools-dir` is supported only on Windows; Homebrew and apt manage their own installation locations.');
  }
  if (!directory.trim() || /["<>|?*;\x00-\x1f]/.test(directory)) {
    throw new Error('`--tools-dir` must be a non-empty Windows directory without quotes, wildcards or semicolons.');
  }
  const root = path.resolve(process.env.ARACHNEA_BUILD_CALL_DIR || process.cwd(), directory);
  if (existsSync(root) && !statSync(root).isDirectory()) {
    throw new Error(`The tools installation path is not a directory: ${root}`);
  }
  process.env.ARACHNEA_TOOLS_DIR = root;
  const cargoHome = path.join(root, 'rust', 'cargo');
  if (existsSync(path.join(cargoHome, 'bin', 'cargo.exe'))) {
    process.env.CARGO_HOME = cargoHome;
    process.env.RUSTUP_HOME = path.join(root, 'rust', 'rustup');
  }
  prependSelectedToolDirs();
  console.log(`[release] New tools will be installed under ${root} (one subdirectory per application).`);
}

/** Finds a native tool inside its selected directory, including CMake ZIP layouts. */
export function selectedToolExecutable(tool) {
  const root = toolInstallDir(tool);
  if (!root || !existsSync(root)) return null;
  const relative = {
    cmake: ['bin', 'cmake.exe'], go: ['bin', 'go.exe'],
    perl: ['perl', 'bin', 'perl.exe'], ninja: ['ninja.exe'], nasm: ['nasm.exe'],
    git: ['cmd', 'git.exe'],
  }[tool];
  if (!relative) return null;
  const candidates = [path.join(root, ...relative)];
  if (tool === 'cmake') {
    const nativeArch = { arm64: 'arm64', x64: 'x86_64', ia32: 'i386' }[process.arch];
    const archives = readdirSync(root, { withFileTypes: true })
      .filter((entry) => entry.isDirectory() && /^cmake-\d[\d.]*-windows-(arm64|x86_64|i386)$/.test(entry.name))
      .sort((a, b) => {
        const nativeFirst = Number(b.name.endsWith(`-${nativeArch}`)) - Number(a.name.endsWith(`-${nativeArch}`));
        return nativeFirst || b.name.localeCompare(a.name, 'en', { numeric: true });
      });
    for (const archive of archives) candidates.push(path.join(root, archive.name, 'bin', 'cmake.exe'));
  }
  return candidates.find((candidate) => existsSync(candidate) && statSync(candidate).isFile()) || null;
}

/** Exposes applications already installed under --tools-dir to this build. */
export function prependSelectedToolDirs() {
  if (!process.env.ARACHNEA_TOOLS_DIR) return;
  const candidates = [
    ['nodejs'], ['rust', 'cargo', 'bin'], ['tauri-cli', 'bin'],
  ].map(([application, ...parts]) => path.join(toolInstallDir(application), ...parts));
  for (const tool of ['cmake', 'ninja', 'nasm', 'go', 'perl', 'git']) {
    const executable = selectedToolExecutable(tool);
    if (executable) candidates.push(path.dirname(executable));
  }
  const current = (process.env.PATH || '').split(path.delimiter);
  const added = candidates.filter((dir) => existsSync(dir) && !current.includes(dir));
  if (added.length) process.env.PATH = [...added, ...current].join(path.delimiter);
}

/**
 * Loads `build-config.json` (single source of truth for toolchain floors and
 * build tool versions).
 */
export function loadBuildConfig() {
  return JSON.parse(readFileSync(path.join(RELEASE_DIR, 'build-config.json'), 'utf8'));
}

/**
 * Minimum rustc version required to compile the workspace dependency graph.
 * Bumped when a locked dependency raises its MSRV (e.g. `foyer@0.22.4+`
 * requires rustc 1.91.0 while earlier 0.22.x releases built with 1.85.0).
 *
 * @returns {string} Minimum `major.minor.patch` rustc version.
 */
export function minRustcVersion() {
  return loadBuildConfig().minRustcVersion;
}

/**
 * Compares two `major.minor.patch` version strings.
 *
 * @param {string} a - First version.
 * @param {string} b - Second version.
 * @returns {number} Negative when a < b, 0 when equal, positive when a > b.
 */
export function compareVersions(a, b) {
  const parts = (v) => v.split('.').map((n) => parseInt(n, 10) || 0);
  const [aParts, bParts] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(aParts.length, bParts.length); i += 1) {
    const diff = (aParts[i] ?? 0) - (bParts[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

/**
 * Reads the active rustc version (e.g. `rustc 1.90.0 (...)` -> `1.90.0`).
 *
 * @returns {string} The installed rustc version.
 */
export function rustcVersion() {
  if (!canRun('rustc')) {
    throw new Error('`rustc` is not installed. Install Rust first: https://rustup.rs');
  }
  const output = execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim();
  const match = output.match(/^rustc\s+(\d+\.\d+\.\d+)/);
  if (!match) throw new Error(`Could not parse rustc version from: ${output}`);
  return match[1];
}

/**
 * Asks a yes/no question on the terminal. Windows uses `choice.exe` so a
 * leftover Enter after a bootstrap installation cannot reject the next prompt.
 * Other hosts use readline, with an explicit prompt through stdout.
 *
 * @param {string} question - Question to display (without the `[y/N]` suffix).
 * @returns {Promise<boolean>} `true` for Y on Windows or `y`/`yes` elsewhere.
 */
export async function confirmYesNo(question) {
  if (!process.stdin.isTTY) return false;
  if (process.platform === 'win32') {
    process.stdout.write(`\n${question} [y/N] `);
    const choice = path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'choice.exe');
    const result = spawnSync(choice, ['/c', 'NY', '/n'], { stdio: 'inherit', shell: false });
    if (result.error || result.status === 255) {
      throw new Error(`Could not read installation confirmation through choice.exe: ${result.error?.message || 'exit 255'}`);
    }
    return result.status === 2;
  }
  const rl = createInterface({ input: process.stdin, terminal: false });
  try {
    process.stdout.write(`\n${question} [y/N] `);
    const answer = (await rl.question('')).trim().toLowerCase();
    return answer === 'y' || answer === 'yes';
  } finally {
    rl.close();
  }
}

/**
 * Ensures the active rustc meets the floor declared in `build-config.json`,
 * before any lengthy build step (frontend build, `cargo tauri build`) runs.
 * When the toolchain is outdated, prints the version error, then offers to
 * run `rustup update` (same confirmation pattern as `install-tools`): on
 * acceptance the update runs and the new version is re-checked; on refusal
 * (or in a non-interactive terminal) the original error is thrown unchanged.
 */
export async function ensureRustcVersion() {
  const { minRustcVersion: minimum } = loadBuildConfig();
  const outdated = () => compareVersions(rustcVersion(), minimum) < 0;
  if (!outdated()) return;
  const current = rustcVersion();
  if (await confirmYesNo(
    `[release] rustc ${current} is too old: this workspace requires rustc >= ${minimum}.\n` +
      'Run `rustup update` now to update the Rust toolchain?',
  )) {
    run('rustup', ['update']);
    if (!outdated()) return;
  }
  throw new Error(
    `rustc ${current} is too old: this workspace requires rustc >= ${minimum}. ` +
      `Update with \`rustup update\`, then rebuild.`,
  );
}

/**
 * Ensures `cargo` is available on the PATH, offering to install the Rust
 * toolchain when it is missing. The official rustup installer is run after
 * explicit confirmation, using the host-specific executable on Windows and
 * the shell installer elsewhere. Cargo's bin directory (`CARGO_HOME/bin` or
 * `~/.cargo/bin`) is checked before installation and exposed to the current
 * process afterwards, without restarting the shell. Refusal or a
 * non-interactive terminal leaves installation to the user.
 *
 * @returns {Promise<void>} Resolves when `cargo` can be run.
 */
export async function ensureRustToolchain() {
  const missingCargo = '`cargo` is not installed. Install Rust first: https://rustup.rs';
  if (canRun('cargo')) return;

  let cargoBin = path.resolve(process.env.CARGO_HOME || path.join(os.homedir(), '.cargo'), 'bin');
  const prependCargoBin = () => {
    const entries = (process.env.PATH ?? '').split(path.delimiter).filter(Boolean);
    if (!entries.includes(cargoBin)) {
      process.env.PATH = [cargoBin, ...entries].join(path.delimiter);
    }
  };
  if (existsSync(cargoBin)) {
    prependCargoBin();
    if (canRun('cargo')) return;
  }

  const rustDir = toolInstallDir('rust');
  if (rustDir) {
    process.env.CARGO_HOME = path.join(rustDir, 'cargo');
    process.env.RUSTUP_HOME = path.join(rustDir, 'rustup');
    cargoBin = path.join(process.env.CARGO_HOME, 'bin');
  }

  if (process.platform === 'win32') {
    const host = {
      arm64: 'aarch64-pc-windows-msvc',
      x64: 'x86_64-pc-windows-msvc',
      ia32: 'i686-pc-windows-msvc',
    }[process.arch];
    if (!host) throw new Error(`Automatic Rust installation is unsupported on Windows ${process.arch}. ${missingCargo}`);
    if (!await confirmYesNo(
      `\`cargo\` is not installed. Install the Rust toolchain through the official rustup installer (${host})${rustDir ? ` in ${rustDir}` : ''} now?`,
    )) throw new Error(missingCargo);

    const installerDir = mkdtempSync(path.join(os.tmpdir(), 'arachnea-rustup-'));
    try {
      const url = `https://static.rust-lang.org/rustup/dist/${host}/rustup-init.exe`;
      console.log(`[release] Downloading ${url}...`);
      const response = await globalThis.fetch(url);
      if (!response.ok) throw new Error(`Download failed: HTTP ${response.status} (${url})`);
      const installer = path.join(installerDir, 'rustup-init.exe');
      writeFileSync(installer, Buffer.from(await response.arrayBuffer()));
      run(installer, ['-y', '--default-host', host, '--default-toolchain', 'stable']);
    } catch (error) {
      throw new Error(`Rust installation failed: ${error.message}. Install Rust manually: https://rustup.rs`, { cause: error });
    } finally {
      rmSync(installerDir, { recursive: true, force: true });
    }
    prependCargoBin();
    if (rustDir && !existsSync(path.join(cargoBin, 'cargo.exe'))) {
      throw new Error(`The Rust installer did not place cargo.exe in the requested directory ${cargoBin}.`);
    }
    if (!canRun('cargo')) {
      throw new Error(`Rust installation completed but \`cargo\` is unavailable in ${cargoBin}. Open a new shell and retry.`);
    }
    return;
  }

  const hasCurl = canRun('curl');
  if (!hasCurl && !canRun('wget')) {
    throw new Error(
      '`cargo` is not installed, and neither `curl` nor `wget` is available to run the ' +
        'rustup installer. Install Rust first: https://rustup.rs',
    );
  }
  const accepted = await confirmYesNo(
    '`cargo` is not installed. Install the Rust toolchain through rustup (https://rustup.rs) now?',
  );
  if (!accepted) throw new Error(missingCargo);

  const fetch = hasCurl
    ? "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs"
    : 'wget -O - https://sh.rustup.rs';
  console.log(`\n$ sh -c ${fetch} | sh -s -- -y`);
  execFileSync('sh', ['-c', `${fetch} | sh -s -- -y`], { stdio: 'inherit', shell: false });

  prependCargoBin();
  if (!canRun('cargo')) {
    throw new Error(
      'Rust was installed but `cargo` is still not on PATH. Open a new shell and retry.',
    );
  }
}

/** Recursively copies a directory tree, skipping excluded top-level entries. */
export function copyDir(src, dst, excluded = []) {
  if (!existsSync(src)) throw new Error(`Source directory not found: ${src}`);
  mkdirSync(dst, { recursive: true });
  for (const entry of readdirSync(src)) {
    if (excluded.includes(entry)) continue;
    const from = path.join(src, entry);
    const to = path.join(dst, entry);
    if (statSync(from).isDirectory()) {
      copyDir(from, to, []);
    } else {
      mkdirSync(path.dirname(to), { recursive: true });
      copyFileSync(from, to);
    }
  }
}

/** Copies a single file or a `.app`-style directory tree. */
export function copyArtifact(from, to) {
  mkdirSync(path.dirname(to), { recursive: true });
  if (statSync(from).isDirectory()) {
    copyDir(from, to, []);
  } else {
    copyFileSync(from, to);
  }
}

/**
 * Creates a `.zip` archive from a source directory using the best tool
 * available on the host (`zip`, `ditto` on macOS, PowerShell on Windows).
 *
 * @param {string} srcDir - Directory whose content is archived.
 * @param {string} zipPath - Absolute destination archive path.
 */
export function createZip(srcDir, zipPath) {
  mkdirSync(path.dirname(zipPath), { recursive: true });
  if (canRun('zip')) {
    run('zip', ['-r', zipPath, '.'], { cwd: srcDir });
    return;
  }
  if (process.platform === 'darwin' && canRun('ditto')) {
    run('ditto', ['-c', '-k', srcDir, zipPath]);
    return;
  }
  if (process.platform === 'win32') {
    console.log('\n$ powershell Compress-Archive');
    execFileSync('powershell', [
      '-NoProfile',
      '-NonInteractive',
      '-Command',
      "$ErrorActionPreference = 'Stop'; Compress-Archive -Path ([System.Management.Automation.WildcardPattern]::Escape($env:ARACHNEA_ZIP_SOURCE) + '\\*') -DestinationPath $env:ARACHNEA_ZIP_DESTINATION -Force",
    ], {
      stdio: 'inherit',
      shell: false,
      env: {
        ...process.env,
        ARACHNEA_ZIP_SOURCE: srcDir,
        ARACHNEA_ZIP_DESTINATION: zipPath,
      },
    });
    return;
  }
  throw new Error('No zip tool available. Run `node release/install-tools.mjs` or install `zip`.');
}

/**
 * Reads a NUL-terminated (or space-padded) string field of a tar header.
 * Tar paths are UTF-8 in archives created by the supported host tools. NFC
 * normalization makes comparisons stable when macOS has decomposed a filename
 * on disk before `tar` records it.
 *
 * @param {Uint8Array} header - The 512-byte header block.
 * @param {number} offset - Field offset inside the block.
 * @param {number} length - Field length in bytes.
 * @returns {string} The decoded and NFC-normalized field, without its
 *   terminator.
 */
function tarField(header, offset, length) {
  const field = Buffer.from(header.subarray(offset, offset + length));
  const end = field.indexOf(0);
  return (end === -1 ? field : field.subarray(0, end)).toString('utf8').normalize('NFC');
}

/**
 * Normalizes the POSIX modes recorded in a `.tar.gz` built on a host whose
 * filesystem cannot express them.
 *
 * Windows has no POSIX permission bits, so the `bsdtar` shipped with it records
 * every entry as `0666` (files) or `0777` (directories) — including the release
 * executable, which then fails `test -x` in `arachnea-docker`'s build and is not
 * runnable for anyone extracting the archive on Linux. Windows' `bsdtar` also
 * rejects `--mode`, so the modes are rewritten in the archive itself. Files are
 * pinned to `0644` and directories to `0755` — the values macOS and GNU tar
 * record — so the produced archive no longer depends on the build host, and
 * every path listed in `executables` gets `0755`.
 *
 * Entries are rewritten in place; the trailing padding is left untouched.
 *
 * @param {string} tarPath - Absolute path of the `.tar.gz` to rewrite.
 * @param {string[]} executables - Archive-relative paths that must be
 *   executable (leading `./` is ignored).
 * @throws {Error} When one of `executables` is missing from the archive.
 */
export function normalizeTarGzModes(tarPath, executables = []) {
  const wanted = new Set(
    executables.map((entry) => entry.normalize('NFC').replace(/^\.\//, '').replace(/\/+$/, '')),
  );
  const found = new Set();
  const archive = gunzipSync(readFileSync(tarPath));

  for (let offset = 0; offset + 512 <= archive.length; ) {
    const header = archive.subarray(offset, offset + 512);
    // Two zeroed blocks mark the end of the entry list.
    if (header.every((byte) => byte === 0)) break;
    const name = tarField(header, 0, 100);
    const prefix = tarField(header, 345, 155);
    const entry = (prefix ? `${prefix}/${name}` : name).replace(/^\.\//, '').replace(/\/+$/, '');
    const type = String.fromCharCode(header[156] || 0x30);
    const size = parseInt(tarField(header, 124, 12).trim() || '0', 8);
    if (type === '0' || type === '5') {
      const executable = wanted.has(entry);
      if (executable) found.add(entry);
      const mode = type === '5' || executable ? 0o755 : 0o644;
      header.write(`${mode.toString(8).padStart(7, '0')}\0`, 100, 8, 'latin1');
      // The checksum field must be blanked before the sum is computed, then
      // written as the conventional `6 octal digits + NUL + space`.
      header.fill(0x20, 148, 156);
      let sum = 0;
      for (const byte of header) sum += byte;
      header.write(`${sum.toString(8).padStart(6, '0')}\0 `, 148, 8, 'latin1');
    }
    offset += 512 + Math.ceil(size / 512) * 512;
  }

  const missing = [...wanted].filter((entry) => !found.has(entry));
  if (missing.length > 0) {
    throw new Error(
      `Cannot mark ${missing.join(', ')} executable in ${tarPath}: no matching entry ` +
        'in the archive. The staged release tree does not match the expected layout.',
    );
  }
  writeFileSync(tarPath, gzipSync(archive));
}

/**
 * Creates a `.tar.gz` archive from a source directory using `tar` (bsdtar on
 * Windows/macOS, GNU tar elsewhere), which is available on every supported
 * host. Used for portable Linux/macOS builds produced through Docker.
 *
 * The modes are normalized afterwards (see `normalizeTarGzModes`), because
 * bsdtar under Windows stores none of them.
 *
 * @param {string} srcDir - Directory whose content is archived (relative paths).
 * @param {string} tarPath - Absolute destination `.tar.gz` archive path.
 * @param {string[]} [executables] - Archive-relative paths to mark executable.
 */
export function createTarGz(srcDir, tarPath, executables = []) {
  mkdirSync(path.dirname(tarPath), { recursive: true });
  if (!canRun('tar')) throw new Error('`tar` is required to create the portable archive.');
  run('tar', ['-czf', tarPath, '.'], { cwd: srcDir });
  normalizeTarGzModes(tarPath, executables);
}

/**
 * Creates a portable archive whose format depends on the file extension:
 * `.tar.gz` uses `createTarGz`, anything else uses `createZip`.
 *
 * @param {string} srcDir - Directory whose content is archived.
 * @param {string} archivePath - Absolute destination archive path.
 * @param {string[]} [executables] - Archive-relative paths to mark executable
 *   (`.tar.gz` only; a `.zip` stores the mode differently and is not normalized).
 */
export function createArchive(srcDir, archivePath, executables = []) {
  if (archivePath.endsWith('.tar.gz')) {
    createTarGz(srcDir, archivePath, executables);
    return;
  }
  createZip(srcDir, archivePath);
}

/**
 * Lists the cargo output directories to search for a Tauri project: its own
 * `target/` folder and, when built inside a workspace, the workspace root
 * `target/` folder (where cargo actually places cross-target builds).
 *
 * @param {string} tauriDir - Absolute path of the Tauri crate.
 * @returns {string[]} Candidate `target/` directories.
 */
export function targetBaseDirs(tauriDir) {
  const bases = new Set([path.join(tauriDir, 'target')]);
  let dir = path.dirname(tauriDir);
  while (true) {
    // First parent owning a Cargo.toml is the workspace root.
    if (existsSync(path.join(dir, 'Cargo.toml'))) {
      bases.add(path.join(dir, 'target'));
      break;
    }
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  // Docker cross builds write into `<workspace target>/docker-build/<arch>/`
  // (one sub-directory per container architecture, see docker.mjs); include
  // the ones that already exist so bundle/exe lookups find those artifacts.
  for (const base of [...bases]) {
    const splitRoot = path.join(base, 'docker-build');
    if (!existsSync(splitRoot)) continue;
    for (const entry of readdirSync(splitRoot)) {
      bases.add(path.join(splitRoot, entry));
    }
  }
  return [...bases];
}

/**
 * Lists the bundle directories searched for a given bundle type, for
 * diagnostics when no artifact is found.
 *
 * @param {string} tauriDir - Absolute path of the Tauri crate.
 * @param {string} target - Rust target triple.
 * @param {string} bundleType - Bundle type (`dmg`, `nsis`, `msi`, ...).
 * @returns {string[]} Existing-or-not directories that will be searched.
 */
export function bundleSearchDirs(tauriDir, target, bundleType) {
  const dirs = [];
  for (const base of targetBaseDirs(tauriDir)) {
    dirs.push(path.join(base, target, 'release', 'bundle', bundleType));
    dirs.push(path.join(base, 'release', 'bundle', bundleType));
  }
  return dirs;
}

/**
 * Finds build artifacts of a bundle type in the cargo/Tauri bundle outputs.
 *
 * @param {string} tauriDir - Absolute path of the Tauri crate.
 * @param {string} target - Rust target triple.
 * @param {string} bundleType - Bundle type (`dmg`, `nsis`, `msi`, ...).
 * @returns {string[]} Matching artifact paths, newest first.
 */
export function findArtifacts(tauriDir, target, bundleType) {
  const roots = bundleSearchDirs(tauriDir, target, bundleType);
  const extensions = {
    app: '.app',
    dmg: '.dmg',
    msi: '.msi',
    nsis: '.exe',
    deb: '.deb',
    rpm: '.rpm',
    appimage: '.AppImage',
  };
  const suffix = extensions[bundleType];
  const found = [];
  for (const root of roots) {
    if (!existsSync(root)) continue;
    for (const entry of readdirSync(root)) {
      const full = path.join(root, entry);
      if (bundleType === 'app' && statSync(full).isDirectory() && entry.endsWith('.app')) {
        found.push(full);
        continue;
      }
      if (statSync(full).isFile() && entry.endsWith(suffix)) found.push(full);
    }
  }
  found.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  return found;
}

/**
 * Finds the raw release binary of the application for a target.
 *
 * @param {string} tauriDir - Absolute path of the Tauri crate.
 * @param {string} target - Rust target triple.
 * @param {string} exeName - Expected executable file name.
 * @returns {string|null} Executable path or `null`.
 */
export function findExecutable(tauriDir, target, exeName) {
  for (const base of targetBaseDirs(tauriDir)) {
    const candidates = [path.join(base, target, 'release', exeName), path.join(base, 'release', exeName)];
    for (const full of candidates) {
      if (existsSync(full)) return full;
    }
  }
  return null;
}

/**
 * Computes the lowercase hexadecimal digest of a file with the given Node
 * algorithm (`sha256`, `md5`, ...), streaming it in chunks to keep memory use
 * bounded for large installer bundles.
 *
 * @param {string} filePath - Absolute path of the file to hash.
 * @param {string} algorithm - Node crypto digest algorithm.
 * @returns {string} Hex digest of the requested length.
 */
export function fileDigestHex(filePath, algorithm) {
  const fd = openSync(filePath, 'r');
  const hash = createHash(algorithm);
  const buffer = Buffer.alloc(1024 * 1024);
  try {
    let bytesRead;
    while ((bytesRead = readSync(fd, buffer, 0, buffer.length, null)) > 0) {
      hash.update(buffer.subarray(0, bytesRead));
    }
  } finally {
    closeSync(fd);
  }
  return hash.digest('hex');
}

/** SHA-256 hex digest of a file (see `fileDigestHex`). */
export function sha256Hex(filePath) {
  return fileDigestHex(filePath, 'sha256');
}

/** MD5 hex digest of a file (see `fileDigestHex`). */
export function md5Hex(filePath) {
  return fileDigestHex(filePath, 'md5');
}

/**
 * Writes a `sha256sum`- or `md5sum`-compatible checksum file next to the given
 * file (`<file>.sha256` or `<file>.md5`) containing `<hash>  <basename>\n`.
 *
 * @param {string} filePath - Absolute path of the artifact to checksum.
 * @param {string} [algorithm] - `sha256` (default) or `md5`.
 * @returns {string} The path of the generated checksum file.
 */
export function writeChecksum(filePath, algorithm = 'sha256') {
  const hash = fileDigestHex(filePath, algorithm);
  const extension = algorithm === 'md5' ? 'md5' : 'sha256';
  const checksumPath = `${filePath}.${extension}`;
  writeFileSync(checksumPath, `${hash}  ${path.basename(filePath)}\n`);
  return checksumPath;
}

/** Common Homebrew LLVM and LLD bin directories used by cargo-xwin. */
const LLVM_BIN_DIRS = [
  '/opt/homebrew/opt/llvm/bin',
  '/usr/local/opt/llvm/bin',
  '/opt/homebrew/opt/lld/bin',
  '/usr/local/opt/lld/bin',
];

/** Returns existing Visual Studio LLVM directories, preferring the host architecture. */
function windowsVsLlvmDirs(vsPath) {
  const architectures = process.arch === 'arm64' ? ['ARM64', 'x64', ''] : ['x64', 'ARM64', ''];
  return architectures.map((architecture) => path.join(vsPath, 'VC', 'Tools', 'Llvm', architecture, 'bin'))
    .filter((directory) => existsSync(directory));
}

/** Returns the architecture of Rust host tools, which load bindgen's DLL. */
export function windowsRustHostArch() {
  const result = spawnSync('rustc', ['-vV'], { encoding: 'utf8', windowsHide: true });
  const host = result.status === 0 ? result.stdout.match(/^host:\s*(\S+)/m)?.[1] : null;
  if (host?.startsWith('aarch64-')) return 'arm64';
  if (host?.startsWith('x86_64-')) return 'x64';
  if (host?.startsWith('i686-')) return 'ia32';
  return process.arch;
}

/** Rejects DLLs whose PE machine type cannot be loaded by Rust host tools. */
function windowsDllMatchesArch(file, architecture) {
  let fd;
  try {
    fd = openSync(file, 'r');
    const header = Buffer.alloc(64);
    if (readSync(fd, header, 0, header.length, 0) !== header.length || header.readUInt16LE(0) !== 0x5a4d) return false;
    const coff = Buffer.alloc(6);
    if (readSync(fd, coff, 0, coff.length, header.readUInt32LE(60)) !== coff.length) return false;
    return coff.readUInt32LE(0) === 0x4550 &&
      coff.readUInt16LE(4) === { arm64: 0xaa64, x64: 0x8664, ia32: 0x14c }[architecture];
  } catch {
    return false;
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

/** Finds a libclang DLL matching the Rust host, honoring an explicit LIBCLANG_PATH. */
export function findWindowsLibclang(vs = findVsInstallation()) {
  if (process.platform !== 'win32') return null;
  const architecture = windowsRustHostArch();
  const explicit = process.env.LIBCLANG_PATH;
  const programFiles = process.env.ProgramFiles || 'C:\\Program Files';
  const programFilesX86 = process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)';
  const directories = explicit ? [explicit] : [
    toolInstallDir('llvm', 'bin'),
    ...(vs?.installationPath ? windowsVsLlvmDirs(vs.installationPath) : []),
    path.join(programFiles, 'LLVM', 'bin'),
    path.join(programFilesX86, 'LLVM', 'bin'),
    ...(process.env.PATH || '').split(path.delimiter),
  ];
  for (const directory of directories.filter(Boolean)) {
    const candidates = /\.dll$/i.test(directory) ? [directory] :
      ['libclang.dll', 'clang.dll'].map((name) => path.join(directory, name));
    const found = candidates.find((candidate) => windowsDllMatchesArch(candidate, architecture));
    if (found) return found;
  }
  return null;
}

/**
 * Returns the process environment augmented with:
 * - the common Homebrew LLVM directories and the cross-tools shim directory on
 *   PATH (so `cargo-xwin` finds its LLVM tools and the NSIS bundler finds its
 *   `makensis.exe` shim without requiring a shell profile change);
 * - on Windows hosts with Visual Studio installed, the VS-provided LLVM bin
 *   (for `clang` and `clang-cl`, required by `ring`/`aws-lc-sys` when building
 *   `aarch64-pc-windows-msvc`), the VS CMake Ninja directory (`ninja.exe`) and
 *   the MSVC toolchain bin dirs. Everything is optional: only existing
 *   directories are prepended.
 *
 * @returns {object} Environment suitable for `spawnSync`.
 */
export function buildEnvWithLlvm() {
  const pathSeparator = process.platform === 'win32' ? ';' : ':';
  const extraDirs = [...LLVM_BIN_DIRS, CROSS_TOOLS_BIN_DIR];
  const env = { ...process.env };

  if (process.platform === 'win32') {
    const vs = findVsInstallation();
    if (vs && vs.installationPath) {
      const toolset = msvcToolsetDir(vs.installationPath);
      if (toolset) {
        for (const host of ['Hostx64', 'Hostarm64']) {
          extraDirs.push(path.join(toolset, 'bin', host, 'arm64'));
          extraDirs.push(path.join(toolset, 'bin', host, 'x64'));
        }
      }
      extraDirs.push(...windowsVsLlvmDirs(vs.installationPath));
      const arm64Target = 'aarch64-pc-windows-msvc';
      const arm64Suffix = arm64Target.replaceAll('-', '_');
      const hasOverride = (name) => [
        `${name}_${arm64Target}`, `${name}_${arm64Suffix}`, `HOST_${name}`, `TARGET_${name}`, name,
      ].some((key) => env[key] !== undefined);
      const clangCl = windowsVsLlvmDirs(vs.installationPath)
        .map((directory) => path.join(directory, 'clang-cl.exe'))
        .find((candidate) => existsSync(candidate));
      if (clangCl && !hasOverride('CMAKE_TOOLCHAIN_FILE')) {
        // Visual Studio generators omit BoringSSL's ARM64 .S objects.
        if (!hasOverride('CMAKE_GENERATOR')) env[`CMAKE_GENERATOR_${arm64Suffix}`] = 'Ninja';
        if (!hasOverride('CC')) env[`CC_${arm64Suffix}`] = clangCl;
        if (!hasOverride('CXX')) env[`CXX_${arm64Suffix}`] = clangCl;
        env[`CMAKE_TOOLCHAIN_FILE_${arm64Suffix}`] = path.join(ROOT, 'build-release', 'windows-arm64.cmake');
      }
      const ninjaDir = path.join(
        vs.installationPath,
        'Common7',
        'IDE',
        'CommonExtensions',
        'Microsoft',
        'CMake',
        'Ninja',
      );
      if (existsSync(ninjaDir)) extraDirs.push(ninjaDir);
    }
    const libclang = findWindowsLibclang(vs);
    if (libclang) {
      env.LIBCLANG_PATH ||= path.dirname(libclang);
      extraDirs.push(path.dirname(libclang));
    }
  }

  const present = extraDirs.filter((directory) => existsSync(directory));
  const currentEntries = (process.env.PATH || '').split(pathSeparator);
  const missing = present.filter((dir) => !currentEntries.includes(dir));
  if (missing.length === 0) return env;
  return { ...env, PATH: `${missing.join(pathSeparator)}${pathSeparator}${process.env.PATH}` };
}

/** Invalidates only BoringSSL artifacts once when switching native ARM64 CMake tools. */
export function prepareWindowsArm64CmakeBuild(tauriDir, target, env) {
  if (process.platform !== 'win32' || target !== 'aarch64-pc-windows-msvc') return;
  const suffix = target.replaceAll('-', '_');
  const generator = env[`CMAKE_GENERATOR_${suffix}`];
  const cc = env[`CC_${suffix}`];
  const cxx = env[`CXX_${suffix}`];
  if (generator !== 'Ninja' || !cc || !cxx) return;
  const intermediateDir = env.CARGO_BUILD_BUILD_DIR
    ? path.resolve(tauriDir, env.CARGO_BUILD_BUILD_DIR)
    : path.join(ROOT, 'server', 'target', 'tmp');
  const marker = path.join(intermediateDir, '.arachnea-arm64-boringssl-cmake.json');
  const toolchain = env[`CMAKE_TOOLCHAIN_FILE_${suffix}`];
  const toolchainPath = toolchain ? path.resolve(tauriDir, toolchain) : undefined;
  const toolchainContents = toolchainPath && existsSync(toolchainPath)
    ? readFileSync(toolchainPath, 'utf8') : undefined;
  const signature = JSON.stringify({ generator, cc, cxx, toolchain, toolchainContents });
  if (existsSync(marker) && readFileSync(marker, 'utf8') === signature) return;
  console.log('[release] Switching Windows ARM64 CMake dependencies to Ninja/clang-cl; rebuilding boring-sys2 artifacts.');
  run('cargo', ['clean', '--package', 'boring-sys2', '--release', '--target', target], { cwd: tauriDir, env });
  const targetDir = env.CARGO_TARGET_DIR
    ? path.resolve(tauriDir, env.CARGO_TARGET_DIR) : path.join(ROOT, 'server', 'target');
  for (const root of new Set([intermediateDir, targetDir])) {
    for (const profile of [path.join(root, 'release'), path.join(root, target, 'release')]) {
      const buildDir = path.join(profile, 'build');
      if (!existsSync(buildDir)) continue;
      for (const entry of readdirSync(buildDir, { withFileTypes: true })) {
        // Cargo versions use either crate/hash or crate-hash build directories.
        if (entry.isDirectory() && /^boring-sys2(?:-[0-9a-f]+)?$/.test(entry.name)) {
          rmSync(path.join(buildDir, entry.name), { recursive: true, force: true });
        }
      }
    }
  }
  mkdirSync(intermediateDir, { recursive: true });
  writeFileSync(marker, signature);
}

/** Removes a directory tree if it exists. */
export function removeDir(dir) {
  if (existsSync(dir)) rmSync(dir, { recursive: true, force: true });
}

/**
 * Resolves the Visual Studio Installer `vswhere.exe` on a Windows host.
 *
 * @returns {string|null} Absolute path of `vswhere.exe`, or `null` when the
 *   Visual Studio Installer is not present.
 */
export function vsWhereExe() {
  if (process.platform !== 'win32') return null;
  const base = process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)';
  const candidate = path.join(base, 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  return existsSync(candidate) ? candidate : null;
}

/**
 * Locates a Visual Studio installation through `vswhere`. Used to find the
 * MSVC toolset, LLVM/Clang and Ninja shipped inside Visual Studio so the
 * release builder can provision and use them.
 *
 * @returns {{ installationPath: string, installationVersion: string, instanceId: string }|null}
 *   The first VS instance found, or `null` when none is installed.
 */
export function findVsInstallation() {
  const vsWhere = vsWhereExe();
  if (!vsWhere) return null;
  const result = spawnSync(vsWhere, ['-all', '-products', '*', '-format', 'json', '-utf8'], { encoding: 'utf8' });
  if (result.status !== 0) return null;
  try {
    const list = JSON.parse(result.stdout.replace(/^\uFEFF/, ''));
    const instances = (list ?? []).filter((entry) => entry && entry.installationPath);
    const selected = toolInstallDir('visual-studio', 'install');
    const instance = instances.find((entry) => selected &&
      path.resolve(entry.installationPath).toLowerCase() === path.resolve(selected).toLowerCase()) || instances[0];
    if (!instance) return null;
    return {
      installationPath: instance.installationPath,
      installationVersion: instance.installationVersion || '',
      instanceId: instance.instanceId || '',
    };
  } catch {
    return null;
  }
}

/**
 * Returns the most recent MSVC toolset directory of a Visual Studio
 * installation (e.g. `...\VC\Tools\MSVC\14.44.35207`).
 *
 * @param {string} vsPath - Visual Studio installation path.
 * @returns {string|null} The toolset directory, or `null` when none exists.
 */
export function msvcToolsetDir(vsPath) {
  const root = path.join(vsPath, 'VC', 'Tools', 'MSVC');
  if (!existsSync(root)) return null;
  const versions = readdirSync(root)
    .filter((name) => /^\d+\.\d+/.test(name))
    .sort((a, b) => {
      const va = a.split('.').map(Number);
      const vb = b.split('.').map(Number);
      for (let i = 0; i < Math.max(va.length, vb.length); i += 1) {
        const d = (va[i] ?? 0) - (vb[i] ?? 0);
        if (d !== 0) return d;
      }
      return 0;
    })
    .reverse();
  return versions.length ? path.join(root, versions[0]) : null;
}

/**
 * Detects whether the Windows host can compile C/C++ for the
 * `aarch64-pc-windows-msvc` Rust target natively. Two pieces must exist:
 * - the **MSVC ARM64 build tools** (`cl.exe` and `link.exe` under
 *   `Hostarm64\arm64` or `Hostx64\arm64`, plus ARM64 MSVC libraries);
 * - **clang** and **clang-cl** (the "C++ Clang Compiler for Windows" component
 *   inside VS), used to assemble/compile C for Windows ARM64. In particular,
 *   `ring` invokes `clang` directly.
 *
 * @returns {{ ok: boolean, missing: string[], vs: (object|null), toolset: (string|null), clangPath: (string|null), clangClPath: (string|null), msvcArm64ClPath: (string|null) }}
 */
export function windowsNativeMsvcArm64State() {
  const missing = [];
  const vs = findVsInstallation();
  let toolset = null;
  let clangClPath = null;
  let clangPath = null;
  let msvcArm64ClPath = null;

  if (vs && vs.installationPath) {
    toolset = msvcToolsetDir(vs.installationPath);
    if (!toolset) {
      missing.push('MSVC build tools (x64/x86)');
    } else {
      const hosts = process.arch === 'arm64' ? ['Hostarm64', 'Hostx64'] : ['Hostx64', 'Hostarm64'];
      const arm64Bin = hosts.map((host) => path.join(toolset, 'bin', host, 'arm64'))
        .find((bin) => existsSync(path.join(bin, 'cl.exe')) && existsSync(path.join(bin, 'link.exe')));
      const libArm64 = path.join(toolset, 'lib', 'arm64');
      if (!arm64Bin || !existsSync(libArm64)) {
        missing.push('MSVC ARM64 build tools (compiler, linker and libraries)');
      } else {
        msvcArm64ClPath = path.join(arm64Bin, 'cl.exe');
      }
    }
    const llvmDirs = windowsVsLlvmDirs(vs.installationPath);
    clangClPath = llvmDirs.map((directory) => path.join(directory, 'clang-cl.exe'))
      .find((candidate) => existsSync(candidate)) || null;
    clangPath = llvmDirs.map((directory) => path.join(directory, 'clang.exe'))
      .find((candidate) => existsSync(candidate)) || null;
    if (!clangClPath || !clangPath) {
      missing.push('C++ Clang Compiler for Windows (clang and clang-cl)');
    }
  } else {
    missing.push('Visual Studio Build Tools');
  }

  return { ok: missing.length === 0, missing, vs, toolset, clangPath, clangClPath, msvcArm64ClPath };
}

/**
 * Runs `cargo tauri --version` and returns the parsed version, or `null` when
 * the Tauri CLI subcommand is missing or its version cannot be parsed (a
 * missing `cargo-tauri` binary makes cargo exit non-zero with
 * `error: no such command: 'tauri'`).
 *
 * @returns {string|null} Installed Tauri CLI version, e.g. `2.11.4`.
 */
export function tauriCliVersionInstalled() {
  const result = spawnSync('cargo', ['tauri', '--version'], { encoding: 'utf8', windowsHide: true });
  if (result.error || result.status !== 0) return null;
  const match = String(result.stdout ?? '').match(/(\d+\.\d+\.\d+)/);
  return match ? match[1] : null;
}

/**
 * Ensures the host Tauri CLI (`cargo tauri`) is installed at the version
 * declared in `build-config.json`, before any native `cargo tauri build` runs.
 * Native Linux builds need it on the host: the configured `tauriCliVersion`
 * was previously only forwarded to the Docker cross image, so a Linux host
 * without `cargo-tauri` failed late with `error: no such command: 'tauri'`.
 * When missing or outdated, offers `cargo install --locked tauri-cli@<version>`
 * with confirmation; a refusal or non-interactive terminal throws a
 * contextualized error instead of installing silently.
 */
export async function ensureTauriCli() {
  const { tauriCliVersion: expected } = loadBuildConfig();
  const installed = tauriCliVersionInstalled();
  if (installed && compareVersions(installed, expected) >= 0) {
    console.log(`\n[release] Tauri CLI ${installed} found.`);
    return;
  }
  const reason = installed
    ? `installed Tauri CLI ${installed} is older than the required ${expected}`
    : '`cargo-tauri` is not installed';
  const installDir = toolInstallDir('tauri-cli');
  if (!process.stdin.isTTY) {
    throw new Error(
      `${reason} (Tauri CLI ${expected} is required for native builds; run \`cargo install --locked --version ${expected} tauri-cli\`).`,
    );
  }
  const ok = await confirmYesNo(
    `\n[release] ${reason}. Install Tauri CLI ${expected}${installDir ? ` in ${installDir}` : ''} with \`cargo install --locked --version ${expected} tauri-cli\`?`,
  );
  if (!ok) {
    throw new Error(
      `${reason} (Tauri CLI ${expected} is required for native builds; run \`cargo install --locked --version ${expected} tauri-cli\`).`,
    );
  }
  console.log(`[release] Installing Tauri CLI ${expected}${installDir ? ` in ${installDir}` : ''}...`);
  run(
    'cargo',
    ['install', '--locked', '--version', expected, 'tauri-cli', ...(installDir ? ['--root', installDir] : [])],
    process.platform === 'win32' ? { env: buildEnvWithLlvm() } : {},
  );
  prependSelectedToolDirs();
  const after = tauriCliVersionInstalled();
  if (!after) {
    throw new Error('Tauri CLI installation finished but `cargo tauri --version` still fails.');
  }
  console.log(`[release] Tauri CLI ${after} installed.`);
}

/**
 * Detects whether the current Node process is running with Windows elevated
 * (Administrator) privileges.
 *
 * @returns {boolean} `true` when elevated on Windows.
 */
export function isElevated() {
  if (process.platform !== 'win32') return false;
  try {
    execFileSync('net', ['session'], { stdio: 'ignore', windowsHide: true });
    return true;
  } catch {
    return false;
  }
}

/**
 * Re-runs the given command with Windows elevation (UAC prompt) and waits for
 * the elevated process to finish, inheriting stdio. Used to launch the Visual
 * Studio installer, which requires elevation for `--quiet`/`--passive` (an
 * unelevated run fails with exit 5007 "should be run elevated from the
 * beginning").
 *
 * @param {string} exe - Absolute path of the executable to elevate.
 * @param {string[]} args - Command-line arguments.
 * @returns {number} Exit code of the elevated process.
 */
export function runElevatedSync(exe, args) {
  // `Start-Process -ArgumentList` with a PowerShell array joins the elements
  // without re-quoting, so paths containing spaces (e.g.
  // "C:\Program Files (x86)\...") would be split into separate arguments. The
  // reliable form is a single command-line string with Windows argument
  // quoting, including embedded quotes in MSI installation properties.
  // The whole argument string is
  // then passed through the environment so PowerShell never parses it as code.
  const quoteToken = (token) => {
    if (token && !/[\s"]/.test(token)) return token;
    const escaped = token.replace(/(\\*)"/g, (_, slashes) => `${slashes}${slashes}\\"`)
      .replace(/\\+$/, (slashes) => slashes + slashes);
    return `"${escaped}"`;
  };
  const argString = args.map(quoteToken).join(' ');
  // `Start-Process -Verb RunAs` triggers the UAC prompt. `-Wait` is unreliable
  // with `-Verb RunAs` (it can return before the elevated process exits), so
  // completion is polled with `HasExited` on the process handle returned by
  // `-PassThru` instead. `$ErrorActionPreference = 'Stop'` + a catch turns a
  // refused/cancelled elevation into a non-zero exit instead of `$p` staying
  // undefined.
  const script =
    `$ErrorActionPreference = 'Stop'; ` +
    `try { ` +
    `$p = Start-Process -FilePath $env:ARACHNEA_ELEVATE_EXE -ArgumentList $env:ARACHNEA_ELEVATE_ARGS ` +
    `-Verb RunAs -PassThru -ErrorAction Stop; ` +
    `while (-not $p.HasExited) { Start-Sleep -Milliseconds 500; $p.Refresh() } ` +
    `exit $p.ExitCode ` +
    `} catch { Write-Error $_.Exception.Message; exit 1 }`;
  const result = spawnSync(
    'powershell',
    ['-NoProfile', '-NonInteractive', '-WindowStyle', 'Hidden', '-Command', script],
    {
      stdio: 'inherit',
      windowsHide: true,
      env: {
        ...process.env,
        ARACHNEA_ELEVATE_EXE: exe,
        ARACHNEA_ELEVATE_ARGS: argString,
      },
    },
  );
  if (result.error) throw new Error(`Failed to elevate ${exe}: ${result.error.message}`);
  return result.status ?? 0;
}
