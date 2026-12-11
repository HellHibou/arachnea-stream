# Arachnea Core

`arachnea-core` contains shared backend primitives used by the Arachnea stream executable and scraper engine.

## Country-code primitives

`arachnea_core::country` provides country-hint normalization without routing or
scraper dependencies. `normalize_country_code` trims and uppercases without
validation; `is_country_code` checks exactly two ASCII letters, without an ISO
registry lookup. `normalize_country_codes` drops invalid hints and preserves
first-occurrence order. `canonical_country_codes` drops invalid hints, sorts and
deduplicates. `validate_country_codes` ignores empty hints but returns the first
invalid nonempty trimmed hint for caller-owned diagnostics, preserving order for
valid inputs. List operations normalize case before deduplication.

## Responsibilities

- Define controller abstractions and the REST/Tauri controller backends under `src/controler/`.
- Provide a main-thread dispatcher abstraction for native UI/event-loop work shared by controller backends.
- Define credentials persistence and runtime resource helpers under `src/persistence/`. `TypedEntityStore<E>` provides typed `get`/`get_many`/`put`/`put_all`/`replace_where`/`delete`/`find` operations over declared entity schemas. File stores persist snapshots through the configured codec.
- Provide small shared utilities that are useful across backend crates and do not belong to the scraper engine or stream service.

## Source organization and defaults

- `src/controler/mod.rs` is a facade of declarations and compatibility reexports. `contracts.rs` holds request/response types, `service.rs` the backend trait, and `registration.rs` typed callbacks, serialization and conditional validation. `application.rs` constructs the selected backend from application-owned context/assets; `macros.rs` preserves call-site Tauri context generation. `rest_settings.rs` resolves command-line/persisted/default precedence.
- `src/controler/rest/service.rs` retains REST route registration and lifecycle orchestration. Its private `service/snapshot.rs` module holds supervisor configuration snapshots; `service/responses.rs` adapts JSON, streamed responses, headers and peer addresses.
- `src/controler/tauri/mod.rs` reexports the backend's public configuration, service and embedded assets. Private `service.rs`, `dispatcher.rs`, `assets.rs` and `runtime.rs` own state/registration, main-thread dispatch, frontend mounts and native launch. `ipc.rs` routes invocations and administration windows; `protocol.rs` routes custom-scheme requests and selects frontend assets; `stream_response.rs` runs binary callbacks and buffers their responses off the UI thread. Existing `configuration.rs`, `tabs.rs` and `windows.rs` retain their roles; scheme/API normalization lives with configuration. Public imports through `controler::tauri` remain available.
- `src/lib.rs` centralizes constants and relevant defaults for controllers, logging, persistence and encoding. Public constants retain their historical module import paths through reexports. Runtime configuration overrides and all default values are preserved.
- Application-option defaults (`arachnea-core`, `api`) remain distinct from the Tauri controller fallbacks (`arachnea`, `/api/`). Likewise, different window roles and shutdown phases have independent constants even when their current numeric values match.
- Format versions, the Base62 alphabet, and AES-GCM nonce size are compatibility invariants, not ordinary tuning settings. SQLite constants remain gated by `sqlite-persistence`, and platform-specific constants retain their platform gates. Mutable counters and registries stay with their owners.
- `resources/log_window.html` contains the unchanged embedded log-window page, included by its crate-root constant at compile time.
- `tests/` mirrors exact source paths and filenames, including `tests/controler/rest_settings.rs`, `tests/crypt/mod.rs`, and `tests/persistence/typed_store/{memory,file}.rs`. Conditional module declarations load unit tests with private access; shared temporary-directory and entity helpers live in `tests/support/`. Existing test names and scenarios are preserved.

From the server workspace, run `cargo test -p arachnea-core --no-default-features`
for the memory/file backends and doctests, or
`cargo test -p arachnea-core --features sqlite-persistence` to include SQLite.
Application data path callers must first call
`application::configure_application_data_dir_name` with an application-owned
identifier; the resource path helpers do not require this data-directory setup.

## Notes

`src/persistence/typed_store.rs` retains the entity/key/query/store contracts and
reexports the existing public types. Its private `typed_store/schema.rs` module
owns field declarations and table configuration; `document.rs` owns value
encoding, validation, reading and expiration. `memory.rs` and `file.rs` implement
the existing storage backends. Public paths and persisted representations remain
unchanged.

`src/persistence/sqlite_store.rs` owns the public SQLite types and CRUD operations.
Its private `sqlite_store/schema.rs` module reconciles tables, columns and indexes;
`sqlite_store/conversion.rs` converts entity values and reads SQLite rows.
Public import paths and the `sqlite-persistence` feature gate remain unchanged.

SQLite persistence has two levels: `SqliteStoreConfig` identifies a physical
database opened by `SqliteDatabase::open(config, data_root)`, and
`PersistenceTableConfig` names an entity table with its schema. Use
`database.table::<E>(table_config)` to obtain typed views sharing one connection
and its mutex. Views keep the database alive after the original owner is dropped.
Column and index metadata are scoped to each table; opening one table cannot
remove another table's managed indexes. Schema reconciliation is transactional.
Managed index names include the table-name length to distinguish table/column
pairs containing underscores, and use the reserved `arachnea_idx_` prefix.
Previously generated managed names are replaced on table opening without
changing rows or external indexes.
The `arachnea_` and `sqlite_` table prefixes are reserved.

`get_many(keys)` preserves input order, duplicate keys and missing/expired
entries (`None`). The default implementation uses scalar reads. SQLite groups
up to 32 keys and 900 bound parameters per SELECT; single-key requests and
keys wider than that parameter budget use scalar reads. The connection lock is
released between groups, with an asynchronous yield. Reads are not an atomic
snapshot across groups and do not cache results between calls. Expired rows
are checked before entity decoding and purged using their physical primary key.
An error returns no partial vector, but earlier expiration purges may remain.
Dropping the future prevents further groups; an already started blocking group
can complete, including expiration cleanup.

Files use `<data-root>/<STORENAME>.sqlite3` with SQLite's adjacent `-wal`/`-shm`
files when present. Old `<STORENAME>/records.sqlite3*` databases are ignored;
there is no import, rename or automatic deletion. New-format data persists
normally across restarts. `SqliteEntityStore::new` remains a convenience for
a standalone store/table sharing a name, using the same flat file layout.
`PersistenceStoreConfig` is a compatibility alias for `PersistenceTableConfig`,
not a physical database configuration. Memory/file backends retain their
existing layout. Each CRUD call commits separately; sharing a physical database
does not provide a multi-table transaction through `TypedEntityStore`.

`TauriControlerService` is application-agnostic. Application crates must provide the generated `tauri::Context`, embedded frontend asset provider, custom URI scheme, and API prefix. Keep Tauri application config files, capabilities, icons, and build scripts out of this crate.

Desktop and server-tray Tauri event loops use `run_return`, allowing controller
launch to return after normal application exit so the owning executable can
clean up its runtime helpers. Core does not own application-specific cleanup.

Server tray diagnostics report the dedicated event-loop thread launch on
Windows/Linux and successful icon creation, with a warning if no icon is
available. Windows desktop startup reports the default WebView2 data directory;
explicit window configuration and WebView2 environment overrides may select a
different location. Desktop tab initialization errors include their cause chain.

By default, the first configured frontend window hosts independent child webviews using Tauri's `unstable` multiwebview API. Its first child renders a 44 logical-pixel tab strip: the application frontend must recognize the injected `window.__DESKTOP_TAB_SHELL__` flag and render that shell instead of its regular page. Native window titles remain application-configured; tab titles follow document titles and initially inherit the native title.

The shell invokes `desktop_tabs_snapshot`, `desktop_tabs_open`, `desktop_tabs_activate`, and `desktop_tabs_close` (the latter two take an `id`) and listens for `desktop-tabs-changed` snapshots containing `tabs: [{ id, title }]` and `active`. These commands are restricted to the shell webview. Managed page webviews additionally report document fullscreen through `desktop_tabs_set_fullscreen`. Opening activates the new tab; closing the last tab creates a fresh home tab. Hidden tabs retain state and may continue media playback until closed. Tabs are not persisted across application restarts. Application capabilities must cover the host window and its child webviews.

Internal native new-window requests become tabs; external HTTP(S), mail and telephone requests use the system handler. Administration remains a dedicated window. Frontend HTML uses an absolute mount base so deep routes can load directly. Native resize and scale-factor events update child bounds explicitly. Desktop validation must include platform-specific multiwebview layout and native context-menu behavior.

Select the presentation in source with `TauriControlerConfiguration::new(context).browsing_mode(TauriBrowsingMode::Windows)` or `TauriBrowsingMode::Tabs`. Both the enum and `DEFAULT_TAURI_BROWSING_MODE` are exported from `controler::tauri`; the default is `Tabs`. Window mode opens `frontend-*` native windows, inheriting the requesting window title, and requires matching application capabilities. It does not mount the tab shell.

In tab mode, the strip is hidden when there is only one tab or when the active page enters document fullscreen, and that page fills the content area. From two tabs onward outside fullscreen, 44 logical pixels are reserved at the top. All child bounds are reapplied before showing a page, after closing one, and when fullscreen changes, using physical coordinates derived from the current display scale to keep the strip and content aligned.

On macOS, tab layout reads AppKit `contentLayoutRect` on the main thread and converts it into the native parent view coordinates before placing child webviews. This accounts for native title bar and toolbar insets without a fixed decoration offset. Other desktop platforms continue to use the window inner size.

Binary routes on the desktop custom URI scheme execute in background async tasks and reply through Tauri’s asynchronous protocol responder. Response bodies remain fully buffered before delivery; network waits do not block the protocol callback. REST routes can deliver streaming bodies progressively. Registered REST routes are
combined in a balanced Warp filter tree, preserving registration priority and
per-route client ACL checks while keeping polling depth logarithmic. This avoids
linear routing stack growth underneath TLS and proxy work in debug builds.

## Atomic scope replacement

`TypedEntityStore::replace_where(query, entities)` replaces an entire primary-key scope
atomically, including removal of omitted/expired rows. Predicates must reference
primary-key columns; every replacement row must match them and keys must be unique.
An empty query replaces the whole table and an empty replacement removes its scope.
Validation/backend errors preserve the previous scope; cancelling an already-started
backend commit can leave its outcome indeterminate. Implementations must provide this
operation rather than falling back to sequential delete/insert calls.

SQLite uses one transaction; memory uses one write lock. File-backed mutations serialize
snapshot persistence under the store lock and publish the cached snapshot only after
successful persistence. The standard JSON codec atomically renames the file; custom
codecs must also guarantee atomic replacement to provide equivalent file-level guarantees.
Atomic replacement serializes operations on the same file-store instance; independently
opened file stores do not coordinate their cached snapshots. This remains a single-table
operation, not a multi-table transaction.

## Local typed SQLite transactions

With `sqlite-persistence`, `SqliteDatabase::transaction` runs a synchronous IMMEDIATE transaction across typed views of the same physical database. Its `SqliteTransaction` exposes `get`, `find`, primary-key-upsert `put`, `delete_where` and `ensure_unique`. Callback failure rolls back the whole local transaction; tables belonging to another database are rejected. `ensure_unique` creates/verifies caller-owned unique indexes over declared columns, preserved on schema reopening. Transactional `put` rejects secondary uniqueness collisions without replacing another identity.

Call these synchronous operations on a blocking thread. Do not nest transactions or call async table methods while the same database lock is held. Transactions never span physical databases. `SqliteDatabase::memory()` provides the same transaction/table API without files. These are generic primitives; application-specific coordination and recovery remain in the application crate.


## Native request identity

`RequestControlerContext` carries the transport-captured HTTP path and optional `NativeWebviewContext` (actual webview label/document URL). Binary `ControlerStreamInput` carries the same optional native identity; REST always leaves it absent. Tauri rejects IPC from external documents, requires the native administration window for `admin/*`, and captures the originating webview for custom-protocol resources. These facts do not authenticate a public account; application authorization remains separate. Header-aware native callbacks can return `CONTROLLER_NATIVE_EVENT_HEADER` to emit a named payload-free event to other webviews after a state change. Recipients subscribe with their webview as the event target. This metadata is produced by callbacks, never accepted from request payloads.
