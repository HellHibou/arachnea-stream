// Runs Vite through a small wrapper so the frontend build can work around a
// Windows-only esbuild issue.
//
// On Windows, antivirus software can hold a handle on the large transform
// files that esbuild writes to the OS temp directory. esbuild then fails to
// remove them with "Access is denied", which aborts the build. On Windows only,
// TMP/TEMP/TMPDIR are pointed at a project-local directory (usually trusted by
// the antivirus). Other platforms keep their default temp directory.
//
// Usage from an app directory: `node ../scripts/run-vite.mjs <vite args>`.
import { spawn } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'

const appDir = process.cwd()
const env = { ...process.env }

if (process.platform === 'win32') {
  const tempDir = path.resolve(appDir, '..', '.tmp')
  mkdirSync(tempDir, { recursive: true })
  env.TMP = tempDir
  env.TEMP = tempDir
  env.TMPDIR = tempDir
}

const require = createRequire(path.join(appDir, 'package.json'))
const viteBin = path.join(
  path.dirname(require.resolve('vite/package.json')),
  'bin',
  'vite.js',
)

const child = spawn(process.execPath, [viteBin, ...process.argv.slice(2)], {
  stdio: 'inherit',
  env,
})

child.on('exit', (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal)
  } else {
    process.exit(code ?? 1)
  }
})
