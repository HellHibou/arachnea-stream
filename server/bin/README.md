# Runtime binaries

This directory holds optional runtime executables shipped with portable and
packaged builds. The release layout copies it to the resource root next to the
`services/` directory, so paths resolved with
`arachnea_core::application::get_application_resource_path` work in development,
portable archives, macOS bundles and Linux system packages.

## Chrome executables

`chaser-cf` can use a bundled Chrome when the application setting
`chrome-executable` (or the `--chrome-executable` command-line option) resolves
to an existing executable. The default pattern is:

```text
bin/chrome/{target}/{exe:chrome}
```

The supported `{target}` values and expected executable names are:

| Target            | Executable                  |
| ----------------- | --------------------------- |
| `windows-x86_64`  | `bin/chrome/windows-x86_64/chrome.exe`  |
| `windows-arm64`   | `bin/chrome/windows-arm64/chrome.exe`   |
| `linux-x86_64`    | `bin/chrome/linux-x86_64/chrome`        |
| `linux-arm64`     | `bin/chrome/linux-arm64/chrome`         |
| `darwin-x86_64`   | `bin/chrome/darwin-x86_64/chrome`       |
| `darwin-arm64`    | `bin/chrome/darwin-arm64/chrome`        |

`{exe:chrome}` expands to `chrome` or `chrome.exe` depending on the platform.
Absolute paths are used unchanged. Relative patterns are resolved against the
application resource root described above. Local Chrome builds placed in these
directories are ignored by Git; only the placeholder `.gitkeep` files are
tracked.

On macOS, the resolver also accepts an application bundle when the executable
path does not exist: `bin/chrome/darwin-arm64/chrome.app` (or
`bin/chrome/darwin-x86_64/chrome.app`) is searched for its binary under
`Contents/MacOS/`, which is what `chaser-cf` launches. A `.app` path configured
directly is handled the same way.

For packaged macOS builds, the `.app` candidate is also searched under the
application's `Contents/Resources/` directory before falling back to system Chrome.

When neither the resolved file nor a macOS bundle exists, the solver falls back
to the `CHROME_BIN` environment variable and then to system Chrome detection.
Cached HTTP transports refresh on their next use when the resolved path changes.
Existing browser processes keep their executable until a runtime reload or application restart.
