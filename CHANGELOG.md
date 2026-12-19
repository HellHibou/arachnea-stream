# Changelog

## v0.1.2

### <u>build-release</u>

#### Added

- Optional Windows `--tools-dir <path>` for build wrappers and release/tool-provisioning commands, selecting one installation subdirectory per application, including Node.js bootstrap, Rust, Tauri CLI, Visual Studio Build Tools and native dependencies. Existing installations are reused, and requested installation locations are verified.
- Package selection through repeatable or comma-separated `--package` arguments, including portable archives and macOS application archives. Listing, dry runs, summaries and cleanup respect the selected packages.
- Optional installation of missing Rust and native Tauri tooling, frontend dependencies and Linux Docker Engine, with confirmation and contextual errors for unsupported or non-interactive installation.
- Detection of unreliable build mounts, with an optional local Cargo target directory and support for an explicit `CARGO_TARGET_DIR`.
- Bundled `server/bin` resources in portable archives and Tauri packages, with documented Chrome layouts for all six release targets.

#### Changed

- Platform selection uses positional target IDs, families and wildcard patterns instead of `-p` / `--platform`. Releases default to the host OS and CPU; building every target requires `release.mjs "*"`.
- Toolchain and cross-image versions are centralized in `build-release/build-config.json`, with a Rust version check and an optional update before building.
- Dependency provisioning installs only missing system packages and recognizes installed Windows tools without requiring a new shell. Docker is required only for targets actually built through Docker.
- Linux cross builds use the Debian Bookworm-based `arachnea-cross-builder:1.0.2` image and the required tray, systemd, OpenSSL and BoringSSL dependencies. RPM packages use gzip level 1.
- Workspace Cargo commands store intermediate artifacts in `server/target/tmp` and pass that directory as `TMP` and `TEMP`, including for direct `cargo run` calls. Final output paths are preserved; release builds keep redirected and Docker intermediate artifacts isolated.

#### Fixed

- The Windows ARM64 CMake toolchain selects C/C++ and assembly compilers explicitly when cmake-rs delegates compiler selection to it. Configuration migration removes residual boring-sys2 build directories across Cargo cache layouts before reconfiguration.
- Windows ARM64 CMake builds explicitly declare the target architecture in a toolchain file, avoiding x86 NASM objects in ARM64 BoringSSL libraries when CMake runs through emulation. The targeted cache migration also tracks toolchain contents.
- Native Windows ARM64 CMake dependencies default to Ninja/clang-cl so BoringSSL's ARM64 assembly routines are linked. The release builder invalidates only boring-sys2's cached release artifacts once when adopting the new tools; explicit toolchain settings and other targets are preserved.
- Windows builds discover a libclang DLL matching the Rust host architecture, provision missing LLVM after confirmation and pass `LIBCLANG_PATH` to Cargo child processes, including with `--tools-dir`.
- Native build provisioning checks and installs Git before compilation, including `Git.Git` on Windows and the `git/cmd` layout under `--tools-dir`. Standard Git installation directories are discovered, and a missing Git command fails early instead of panicking during boring-sys2's BoringSSL patch preparation.
- Windows Tauri CLI installation receives Visual Studio LLVM/MSVC paths before compiling dependencies such as `ring`. LLVM discovery recognizes ARM64, x64 and unqualified layouts, and the ARM64 prerequisite check requires both `clang.exe` and `clang-cl.exe`.
- Custom Windows NASM installations use the official ZIP with a pinned version and SHA-256 verification, avoiding the NSIS installer's reset of the requested directory. Installation preserves supporting files, verifies both executables and checks `nasm -v` after confirmation.
- Custom CMake installations recognize WinGet ZIP archives with versioned architecture directories as well as MSI layouts, using the same executable lookup for post-installation verification and PATH discovery on later builds.
- Windows native dependency provisioning retains the caller's WinGet context instead of forcing administrator elevation, avoiding `0x8A15007D` for user-scoped packages. Installer output remains visible and failures include hexadecimal codes and a hint for administrator-context restrictions.
- Custom Visual Studio installation paths use sibling `install`, `cache` and `shared` directories under `visual-studio`, avoiding the installer's overlapping installation/cache path error. Discovery and post-installation verification use the `install` subdirectory.
- Visual Studio failure diagnostics also collect `dd_installer` client logs, skip empty log files and recognize French error messages.
- Visual Studio provisioning failures include recent installer-log paths and bounded diagnostic excerpts for both initial installation and component modification, preserving the original failure when logs are unavailable.
- Windows Rust and build-tool installation prompts use native Y/N input so a leftover Enter after Node.js installation does not immediately cancel the next confirmation; non-interactive installation still requires an interactive run.
- Windows build wrappers check Node.js and npm before starting the release builder, offer Node.js LTS installation through WinGet after confirmation with the native OS architecture, and refresh PATH for the current run. The legacy Windows wrapper delegates to the root build script.
- Windows Build Tools provisioning waits for the Visual Studio bootstrapper, uses the explicit WinGet source and UTF-8 instance discovery, and reports installation diagnostics when no instance is registered instead of attempting to modify a null installation.
- Windows ARM64 builds provision MSVC and native dependencies before compiling Cargo tools such as `tauri-cli`, check for the ARM64 linker, and recognize native ARM64 Visual Studio tool directories. Visual Studio provisioning uses stable ARM64 component IDs and a separate `--add` argument per component.
- Windows release builds offer to install missing Rust through the official host-specific rustup installer after confirmation, and discover Cargo in its installation directory without requiring a new terminal (including custom `CARGO_HOME`).
- Native release builds on Windows use the project-local `server/target/tmp` directory for `TMP` and `TEMP`, working around observed MSVC `D8050` failures without changing the user or system environment.
- Windows cross-compilation from macOS handles absolute Unix source paths correctly for both x86_64 and ARM64 QuickJS builds.
- Release commands escape dynamic shell arguments, disable implicit shells and pass Windows paths through working directories or environment data, including ZIP fallback and elevation commands.
- The root `build.sh` accepts quoted and unquoted all-platform wildcards.
- Portable TAR archives preserve executable permissions when built on Windows; macOS application archives correctly handle the accented `Arachnéa.app` name.
- Linux installer metadata uses the ASCII package name `arachnea`, avoiding invalid Debian package names.

### <u>arachnea-docker</u>

#### Added

- Multi-architecture runtime images for `linux/amd64` and `linux/arm64`, built from portable release archives with architecture validation. Images run as a non-root user, persist state in `/app/data`, and include Chromium, Xvfb, `tini` and a health check.
- Compose configuration for release-tree location, server port, network mode and URL root. The entrypoint applies persisted server settings, manages the virtual display across restarts and forwards additional Chromium arguments. Compose enables `seccomp=unconfined` for Chromium's user-namespace sandbox.
- Shell and Windows build wrappers select an explicit version or the highest `release-*` directory, validate both archives and publish local versioned and `latest` tags through the active Docker context. `docker compose up -d` uses the local `latest` image with pulling disabled.
- Cross-platform image builds tolerate Windows line endings and avoid executing foreign-architecture Chromium during dependency installation.

### <u>arachnea-core</u>

#### Added

- Platform detection and executable patterns with `{target}` and `{exe:name}` placeholders, Windows executable extensions, application-resource paths and macOS `.app` executable resolution.
- Conditional ETag validation for native JSON commands through the reserved `arachneaEtag` field and conditional reply metadata.
- Trusted native webview identity, mount-scoped HTTP path metadata, peer addresses and payload-free native response events. Administrator IPC is restricted to the native administration window.
- Shared physical SQLite databases with independent typed table views, transactional multi-table operations, composite unique indexes and primary-key upserts. Managed schema metadata and index names are isolated per table.
- Atomic primary-key-scope replacement for SQLite, memory and file stores, plus ordered typed `get_many` reads with bounded SQLite batches and expiration checks.
- Shared country-code normalization and validation primitives, and a reusable local-interface subnet resolver.

#### Changed

- SQLite files use flat `<data-root>/<STORENAME>.sqlite3*` paths. Legacy directory-based data is neither imported nor automatically deleted.
- Application resource lookup checks the requested file or directory in portable, macOS, AppImage and Linux system layouts. The cached `get_application_resource_root` API is removed.
- Native state-change events exclude the issuing webview; binary routes resolve the longest registered command on a segment boundary.
- Controller, native runtime and persistence internals are split by responsibility, with existing public reexports retained. Existing tests mirror source paths, constants are centralized and Rustdoc contracts are updated.

#### Fixed

- Windows console attachment preserves inherited redirected standard handles.
- The workspace constrains Tauri macros to 2.6.3 through arachnea-core, preventing fresh dependency resolution from pairing Tauri 2.11 with macros that emit the unavailable `UnexpectedMenuKind` error variant.
- Desktop and tray event loops return to the executable on normal exit so application cleanup runs. Tray creation and WebView initialization failures provide contextual diagnostics.
- Exported controller macros resolve `ApplicationMode` through their defining crate.
- Balanced REST route registration reduces nested polling-stack pressure while preserving route priority and client access checks.

### <u>arachnea-dns</u>

#### Changed

- Harmonized internal module naming, centralized operational defaults and moved existing tests to source-mirrored paths without changing resolver policies or public imports.
- Updated Rustdoc and README contracts, including declared but unenforced options, DNSSEC and ODoH limitations, stale-cache behavior and access controls.

### <u>arachnea-proxy</u>

#### Added

- Explicit upstream HTTP/3 through the locally consumed `Arachnea-Proxy-Http-Version` header and `http_version` context parameter. The native QUIC adapter preserves routing, trusted pinned IPs, TLS verification and shared response processing; unsupported non-direct UDP routes fail without bypass or transport downgrade.

- A shared application proxy runtime with configurable port/network policy, routing leases and authenticated HTTP access. Internal clients use ephemeral process tokens; optional user access uses revocable keys stored as hashes. Keys contain 64 random bytes encoded as Base64url; unauthenticated routing headers and hardcoded local credentials are rejected.
- Authenticated internal SOCKS5 CONNECT on the shared listener for native macOS WebViews, with bounded connection lifetimes and listener drainage during policy changes.
- In-process route decoding and resolved-IP HTTP execution that retain the logical hostname for routing, Host headers and TLS, with explicit redirect checks for pinned destinations.
- Default-enabled destination TLS prevalidation through the complete selected route, with global and request-local `prevalidate_destination_tls` controls, certificate-based candidate suspension, bounded validation caching and policy-isolated transport reuse.
- Durable histories of up to three accepted endpoints per exact destination, lazy restoration, serialized persistence and observable commit failures. Destination-specific exclusions remain separate from endpoint health and capability evidence.
- Shared response classification with conservative acceptance, configurable status/content rejection policies and bounded non-destructive body inspection. Response-specific inspection requirements and explicit redirect-retention permission support custom callbacks.
- Supervised post-acceptance preparation of up to two fallback endpoints, controlled by `reserve_size` and `reserve_timeout`. Preparation retains engaged work, imports persisted candidates when needed and does not delay the accepted response or download provider lists.
- Structured routing, CONNECT, TLS, provider and search diagnostics. Optional `performance-diagnostics`, disabled by default, adds bounded ranking snapshots, phase timings and body lifecycle observations without logging payloads or credentials.

#### Changed

- Country routing accepts only ordered JSON `countries` and `Arachnea-Proxy-Countries`; singular country parameters and headers are unsupported. Selection ranks eligible candidates across the allowed country set before provider discovery.
- Localized searches share a 120-second target with 15-second engaged-origin grace across discovery, redirects and safe retries. Work continues until the deadline or candidate exhaustion instead of fixed TCP, validation or business-attempt counts; concurrency remains bounded, with three capability validations per search within a shared limit of four.
- Cache exploration overlaps progressive provider discovery. Country refreshes and persistent imports share cancellable work, reuse current inventory evidence and recheck queued candidates before network operations. Provider-refresh progress survives selections within the same logical search.
- Proxy health, TCP reachability, HTTP forwarding, HTTPS tunnelling, destination TLS and proxy-certificate capabilities are tracked independently. Strict and relaxed probe policies use runtime evidence, preserve provider declarations and apply separate configurable phase timeouts.
- Accepted exact-origin preferences take priority over broader defaults. Optional `proxy_domain_group` defaults and nearest hostname-hierarchy matches reuse eligible accepted endpoints while preserving countries, capabilities, exclusions and scheme/port isolation.
- Inventory, failure and accepted-preference tables share `proxy-inventory.sqlite3`. Country reads batch durable eviction lookups and avoid duplicate concurrent imports without caching completed reads across calls.
- Explicit `fallback_direct` configuration defaults to false and supports request overrides. Permitted direct fallback removes remote proxy hops and respects privacy restrictions.
- Destination exclusions distinguish origin rejection, proven tunnel timeout and ambiguous failure. Newer same-origin acceptance clears older eligible timeout/ambiguous exclusions without erasing unrelated evidence.
- Core routing, inventory, probing, HTTP service and diagnostic internals are split into private modules with compatible public imports, source-mirrored tests and centralized constants.
- Renamed the Rust constructor `ReplaceAll::new` to `ReplaceAll::config`.

#### Fixed

- HTTP/3 responses retain their request sender until body consumption completes, preventing premature `H3_NO_ERROR` connection closure and HTTP 502 on larger subtitle files.
- Request-owned child tasks isolate media, probe and provider-refresh polling stacks, addressing macOS debug stack overflows while preserving cancellation ownership.
- Localized selection no longer stalls when a suspended TCP precheck holds the persistence commit lock; candidate stages remain polled under their separate concurrency limits.
- Auxiliary current-country detection no longer accepts or closes the pending business search.
- SOCKS username parsing preserves commas within JSON arrays and quoted strings.
- Buffered chunked responses finish at the final chunk and trailers instead of waiting for TLS shutdown.
- Direct fallback preserves rejected origin response bodies and their framing.
- CONNECT establishment respects its two-minute budget and client disconnects; localized endpoint TCP setup and proxy handshakes retain shorter phase limits.

### <u>arachnea-translation</u>

#### Added

- A generic translation crate with validated language pairs, text and URL capabilities, source detection, provider selection, size-aware batching and normalized failures. Execution supports bounded retries, shared account budgets/concurrency and non-sensitive metrics.
- A retryable lazy provider catalog backed by the `arachnea-translation` Scrapyfy group. Azure Translator and LibreTranslate are disabled by default; LibreTranslate language pairs come from its configured `/languages` endpoint. Provider outages do not block application startup.
- Reusable runtime and REST/Tauri registration with injected application configuration. Public `translation/get_services` exposes usable capabilities; `translation/translate_url` returns complete WebVTT or a conditional `304`.
- Optional WebVTT document processing that preserves cue structure, markup and metadata, segments text for provider limits and rejects incomplete or inconsistent reconstruction.
- Bounded direct/proxy source retrieval with DNS pinning, per-hop destination checks and finite HLS WebVTT playlist assembly. HTTP retrieval, proxy retrieval and WebVTT support have separate feature gates.
- Browser-owned translated files with source/YAML ETag revalidation and no server-side translated-file or token-descriptor persistence. Validators use the shared `SOURCE=E:...` / `SOURCE=C:...` format; URL parameters scope language and selection options. Configuration/pipeline changes that leave the URL and YAML unchanged do not invalidate cached files.
- Offline provider-body measurement, sanitized failure diagnostics and configurable attempt timeouts. `preserves_request_order` lets providers declare ordered multi-text results.

#### Changed

- Translation catalog metadata reuses the aggregator’s registered inventory generation, preserving the legacy manifest fallback and attributed configuration diagnostics.

### <u>arachnea-stream</u>

#### Added

- Optional YouTube replay heatmaps extracted alongside the storyboard from one anonymous watch-page request, with content identity checks, generic second-based intervals and independent fallback for missing or malformed metadata. Both native resolver paths return the curve; frontend rendering remains pending.

- Provider-independent optional `timeline_heatmap` metadata in typed player streams and YAML resolver conversion. Validation filters invalid intervals, sorts and deduplicates segments, and omits unsupported, empty or overlapping curves without rejecting playable video sources. YouTube production and frontend rendering remain pending.

- YouTube subtitle translation choices from the player's per-video language list, exposed as proxied WebVTT tracks while retaining existing captions and signed source parameters. Translated downloads remain subject to YouTube access restrictions.

- YouTube translated subtitle URLs select native HTTP/3 on the application proxy; original caption URLs retain their default transport.

- YouTube hoster resolution through the existing YAML, with static video URL recognition sharing native extraction validation, including nocookie embeds. Both roles default to enabled; saved activation choices remain independent and unchanged. Catalogue players retain `scraper-query`.

- YouTube channel Home/Videos/Playlists navigation, channel banner/logo, featured banner video and editorial shelves. Playlist cards open as one-season entries with ordered playable episodes.

- YouTube video details link to an internal channel Videos page and deferred provider recommendations, with channel/recommendation pagination and current video lockup cards.

- YouTube native resolution exposes available caption tracks as proxied WebVTT and signed multi-page sprite storyboards with provider timing and grid geometry.

- Disabled experimental YouTube YAML source with anonymous video search, context-bound continuations, validated video URLs, details and deferred VISIONOS visitor bootstrap/HLS resolution. Catalogue, resolution and sample media resources are verified; browser/Tauri playback qualification remains required before activation.
- Administered public accounts with Argon2id passwords, temporary-password replacement, revocable sessions and native credential storage. Passwords accept 4–128 Unicode scalar values; sessions expire after 30 idle days with throttled renewal writes.
- Account-owned profiles and profile-local homes, sections, bookmarks and preferences in one `profiles.sqlite3` database, with strict validation, revision checks, atomic reorders, quotas and cascading deletion. Category references support title overrides and category-owned banners/sections.
- Embedded profile avatars covering seven theme colors, people, streaming objects and animals, with editable SVG sources and 512 × 512 PNG exports.
- Windowed `list_lives` responses with nested program metadata and integer Unix-second intervals. Omitted windows default to the current UTC day; playable channels remain available when guide data is absent.
- Twitch as a social streaming source, with homepage/directory navigation, channel/game tabs, live streams, recordings, clips and search. Native HLS playback includes recording chapters, timeline sprites, language metadata and playback-time ad playlist handling.
- BitChute as a social streaming source, with public home sections and topic navigation, paged search and channel listings, playable channel banners, and MP4/HLS playback.
- Kick as an enabled social streaming source, with deferred featured banners, home sections, live-stream/category/clip navigation, source-owned pagination and HLS playback for live streams and clips.
- Bouké, Canal Zoom, Télé MB and Télésambre as Belgian local-channel sources, with editorial/locality navigation, replay episodes, live playback, channel logos and available current/upcoming programs.
- Odysee search, independent Related and More from the channel recommendation subsections and channel pages with pinned videos, artwork and Home/Content/Shorts/Playlists tabs. Playback offers HLS before MP4 and description-derived chapters.
- mewatch header/category navigation, deferred banners, subcategories and trailers, with normalized languages, title-derived geographic constraints and player-level intro/outro markers.
- Source-filtered `load_home` and `search` commands. Explicit empty home selections make no provider calls; invalid selections report contextual errors while retaining valid partial results.
- Generic immediate/deferred recommendation rails through `get_recommendations`, with mappings for ARTE, Anime-Sama, Bouké, Canal Zoom, Coflix, France TV, LN24, M6+, Odysee, PapaDuStream, RTBF Auvio, RTL Play, Rumble, Télé MB, TF1+ and TV5MONDE+.
- Optional channel identity and links on entry/category responses, channel-aware banner logos and stable provider-owned rail identities.
- Source metadata for languages, availability countries and content types, plus editable dark-stream base URLs and TF1 territory selection.
- Fawesome storyboard previews, intro/outro markers and external WebVTT tracks; France TV playback markers expose previously, coming-next, intro and outro chapters.
- Schema-v1 source-check contracts and a runner covering 14 operations, strict inputs, useful-data assertions, capability discovery and isolated per-step caches. Live checks are ignored by ordinary Cargo runs and produce structured per-source/operation summaries while continuing across recoverable failures.
- BitChute entry chapters derived from timestamped description lines, with ends taken from the next chapter or the media duration.

#### Changed

- Anime-Sama supplies a stable embeddable trailer target so the generic frontend fallback needs no provider-specific URL conversion.

- Anime-Sama emits a generic trailer resolver with a canonical YouTube target only for valid video IDs; native trailer URLs from other providers retain their existing contract.

- YouTube HLS proxy rewriting now uses the existing YAML `resolve_url` action and its proxy options, preserving the target Referer and available country hints without a duplicate proxy prefix. Removed the newly introduced result-level `proxy > rewrite_manifest_urls` interpretation; existing caller rewrite options remain supported.

- Catalogue and hoster YAML resolvers share selected-source execution, URL aliases, terminal business errors, structured stream validation and proxying. Result-level `proxy > rewrite_manifest_urls` enables inherited HLS rewriting while retaining existing application-proxy URLs and group-specific options.

- Runtime construction now uses the root service inventory for catalogue, hosters, optional translation and proxy/IP-country providers. Valid groups synchronize activation defaults independently; custom root settings and the legacy catalogue branch override are retained for administration and rebuilds.

- Player payloads expose `streams[]` with shared storyboard, chapter and subtitle metadata; variants use `quality`. Legacy `stream.sources` payloads and variant `label` aliases are unsupported. Deploy the backend and public frontend together.
- Catalog navigation uses `media-type` for collections, live content and entries. Repeated category descriptors from the same source execute independently, preserving all selected contributions.
- Players use shared language catalog codes or `original`, ordered `proxy_countries`, and resolved subtitle lists. Storyboards also support preview-video URLs with optional dimensions.
- Translation orchestration and API ownership reside in `arachnea-translation`; Stream registers the service group and imports the owning APIs directly. Former Stream translation compatibility modules, preparation commands and tokenized download routes are removed.
- Application proxy configuration and user keys are persisted in `config.json`, with CLI precedence, one-time key creation and coordinated transport reconstruction. Scraper/resolver and web-proxy requests explicitly permit direct fallback when geographic proxies are unavailable.
- Chrome executable patterns resolve at startup and administration updates, with `CHROME_BIN`/system fallback diagnostics. Runtime reload and shutdown close the application-owned browser and release its manager.
- Generic administration, encrypted source credentials, source-state helpers, HTML fallback retrieval and IP-country collection are delegated to Scrapyfy. IP-country collection preserves full-file replacement semantics, including empty and partial results.
- Proxy, Cloudflare-session and service persistence use flat shared/independent database files as appropriate; old directory-based data is ignored.
- ETag-bearing content uses `Cache-Control: private, no-cache` with session isolation; unvalidated responses and authentication failures remain `no-store`.
- France TV requests share eligible proxy defaults across `ftven.fr` and disable destination TLS prevalidation where configured, retaining final-client certificate verification. M6 resolver clients use configured related-domain groups.
- Provider internals, playback/facade responsibilities and existing tests are reorganized into focused modules with centralized defaults and updated Rustdoc. Optional performance diagnostics are forwarded to the underlying crates.
- Ghostwire is no longer compiled or initialized by Stream.

#### Fixed

- Anime-Sama's default base URL now points to `anime-sama.tv`, replacing the transfer page on `.to`; existing parameter overrides remain authoritative.
- Wiflix player resolution follows Flemmix's updated per-page key encoding and request signature, restoring embed URLs for episode and film players.

- Public service capabilities expose only Stream operations, preserving catalogue identity independently of hoster activation. Hoster reloads now rebuild the shared Stream runtime; catalogue, hosters, providers and translation publish together once per reload, retaining the previous generation on any validation or enabled-query conversion failure. Namespaced activation, parameter and credential keys remain independent.

- YouTube entry publication dates use the normalized date format, detail artwork selects the largest advertised thumbnail, and playback prefers higher-resolution watch-page storyboards with native player metadata as a fallback.
- YouTube entry details expose the video publication date and description-derived chapters, with chapter ends taken from the next timestamp or the video duration.
- YouTube native stream resolution also extracts description-derived chapters from the player metadata, preserving chaptering for playlist episodes without an extra request.
- YouTube entry channel links use the canonical channel URL without a trailing tab suffix.
- YouTube video details include the channel logo from the watch page.
- YouTube video details accept additional watch-page script formats and bound the optional channel logo extraction.
- YouTube playlist episode requests for page 2 can recover the continuation from the canonical playlist URL.
- YouTube video details expose audio and subtitle languages from track metadata already present on the watch page.
- Activated YouTube sources advertise a static home with deferred Music, Science, Gaming and Documentaries rails. YAML-owned `next_url` continuations reuse the existing frontend pagination path.

- YouTube original subtitle tracks, including automatic transcriptions, now expose `auto_translate: false`; only automatically translated tracks expose `true`.

- YouTube subtitle proxy URLs carry a YAML-defined WebVTT replacement rule that removes `align:start position:0%` from cue timing lines.

- HLS manifest proxy rewriting also covers absolute `URI` attributes, keeping separate audio, subtitle, key and initialization resources on the inherited proxy path.

- RMC+ authentication uses the current Connect/Cognito and authenticated BFF flow. Catalogs restore home categories, editorial collections, public thematic URLs, banners, season/replay rails, series metadata and artwork; live listings use the guide EPG with channel programs.
- Kick category cards expose displayable artwork, entry channel attribution links to the channel's live catalogue, and banner/entry playback preserves absolute HLS URLs until resolver proxying, including child-manifest URL rewriting.
- Kick thematic categories include Livestreams and Clips tabs, with category-scoped clip listings and cursor pagination.
- Kick channel pages include playable banners, Home/Videos/Clips navigation, full upstream video lists, paginated clips and recently streamed categories. Recordings open their own detail/player, and offline banners can feature a recent public recording.
- Kick live-stream lists serialize correctly by selecting category extraction only for category arrays and requiring a category slug for collection routing fields, avoiding phantom cards and repeated scalar values in polymorphic API responses.
- Kick live and clip listings, including channel Popular clips, return YAML-built `next_url` continuation URLs with encoded cursors and preserved filters. Each load fetches the next upstream page directly.
- Kick search is implemented in YAML using its dedicated search API, returning channels, live streams and categories with collection routing and available artwork. The finite provider result window reports no further pages.
- Kick entry details expose the `18+` content advisory when the provider marks a clip, recording or live stream as mature.
- BitChute video cards and channel banners convert HTML descriptions to text through the shared scraper action.
- TF1+ resolves exact watch actions and collection rails, normalizes rental/season metadata and rotates proxies rejected inside mediainfo bodies. Content inspection is limited to mediainfo; remote territories guide negotiation while returned manifest proxy URLs omit geographic/rejection constraints.
- France TV preserves supplied country lists with an `FR` fallback, restores nested category navigation and mixed catalog rails, and collects available guide programs while discarding incomplete channel cards.
- M6 Play discovers navigation channels and real seasons, derives playback countries from media areas, corrects premium-access detection and outro intervals, and supports current recommendation block formats. Optional API-key discovery is bounded to 20 seconds before the bundled fallback.
- Rumble catalog extraction, filtered pagination, direct embed JSON retrieval, complete descriptions, channel artwork, language-labelled subtitles and recommendations work with the current site; the source remains disabled by default.
- Anime-Sama supports current cards, fresh deferred episode-player APIs and language-specific versioned episode scripts. Season/genre duplicates, hoster labels, duration parsing and French subtitle metadata are corrected.
- Wiflix restores search, category pagination, banners and decoded player links. Series use deferred per-episode players merged across languages, with normalized duration and language metadata.
- French Animes search uses the current domain and submits the site's POST form with its required headers, avoiding the legacy GET endpoint's 403 response while preserving search pagination.
- Coflix uses current HTML search/category endpoints with pagination and day/week/month popular rails.
- Anime Ultime restores XML-playlist episode discovery and home rails, encodes multiword search paths correctly and retains HD/SD playback alternatives.
- Fawesome attaches season metadata and players to individual episodes, retains direct non-DRM HLS playback and returns current public web links.
- Live guides restore logos and available schedules for ARTE, Antenne Réunion, France TV, LN24, M6 Play, RMC+, RTL Play, TF1+, TV5MONDE+ and local Belgian channels, with bounded provider pagination and window filtering where supported.
- RTL Play skips overlay artwork, handles multiple rating icons, normalizes durations and uses the updated client version. RTBF Auvio restores home categories, and LN24 restores current home/category grids.
- TV5MONDE+ defers carousel catalog retrieval, applies entitlement-derived playback countries and uses compatible recommendation-request headers. ARTE live resolution preserves runtime country templates.
- PapaDuStream poster/logo requests retain source headers. Proxy and IP-country providers retain independent query runtimes across configuration reloads.
- Executable option parsing accepts values for `--server-port`, `--network` and `--entrypoint-root`.

### <u>arachnea-stream-hoster</u>

#### Added

- YAML-only Byse resolution for `kaydendown.lol` and compatible mirrors.
- StreamHG resolution for branded JW Player embeds and the `hgcloud.to` router across rotating mirrors.

#### Fixed

- Vidzy supports current encrypted and plain HLS payloads, consistent compatible browser headers and gate-token acquisition. Master, rendition and segment routing preserves proxy options, including quoted playlist URIs; WebVTT tracks retain required headers. Missing gate tokens fail resolution.
- Uqload accepts `uqload.*` mirrors with two- or three-letter TLDs, extracts packed and plain player formats, and proxies returned manifest/storyboard URLs.
- VK resolves current `video_ext.php` embeds through anonymous-token `video.getEmbed` queries, restoring DASH, titles, images and timeline sprites while retaining legacy extraction.
- DoodStream returns final CDN media URLs instead of intermediate token requests. LuluStream recognizes JavaScript title markers, and SaveFiles surfaces expired/deleted-file responses as terminal errors.
- Uqload reports a terminal video-not-found error when a retired mirror redirects an embed URL to the home page, while preserving valid player extraction.

### <u>arachnea-scrapyfy</u>

#### Added

- Shared service discovery generations with one parse/hash per canonical YAML, ordered registrations by declared group, definition and compatible compiled-collection sharing, and path-attributed conflict diagnostics. Administration projects fresh shared inventories; provider snapshots retain separate runtime handles without rereading manifests.

- Root service inventory importing the five group manifests, with explicit `service_types` on all 53 bundled YAML definitions. Raw and runtime collections preserve optional group declarations and reject explicit empty lists, blank names and duplicates. Legacy definitions, per-group runtime loading, activation defaults and Stream manifest overrides remain compatible; shared discovery follows separately.

- YAML constants, validated editable parameters, cross-section dependency resolution and authenticated parameter read/save/reset operations. Overrides use one row per parameter with atomic scope replacement; incompatible historical schemas are rejected without automatic migration.
- Reusable application administration for shared configuration, encrypted credentials, proxy policy/key operations and serialized mutations, preserving command-line locks and concurrent settings changes.
- A configurable shared proxy listener through `--proxy-server-port`, with automatic-port support, application runtime injection and startup address reporting.
- Inherited response classifiers, ordered `proxy_countries`, optional `proxy_domain_group` and `proxy_prevalidate_destination_tls`, plus rejection-status and direct-fallback diagnostics.
- Optional bounded sub-queries that preserve primary data with contextual diagnostics, and `nullable: false` to retain empty arrays.
- Runtime/dynamic-variable expansion in JSON pointers, parent-derived sub-query proxy countries and templated HTML row selectors, including `{url_fragment}`.
- Generic `build_json`, `build_json_array`, `json_array_projection`, `project_json_relations`, `offset_items_field`, `zip_fields` and `merge_items_by_field` transformations. Regex extraction supports runtime placeholders and zero-based pivot indices; nested field lookups and per-request regex-fetch headers are configurable.
- Explicit `empty_on_statuses` and `error_on_statuses` policies for typed empty results and terminal HTTP errors.
- Proxy5 catalog loading, multi-protocol declarations and persisted source provenance for dynamic proxy providers.
- Reusable loaded-source query execution, raw YAML hashes, offline POST-body measurement, source-state table factories, node readers, explicit HTML retrieval, source-default synchronization and IP-country refresh orchestration.
- Provider-independent test-support helpers for strict contracts, public JSON paths, useful-data minima, type diagnostics and bounded input selection.

#### Changed

- `exec_js` uses pinned QuickJS JIT/runtime 0.14.2 instead of Boa, preserving the synchronous action API while adding bounded CPU workers, wall-clock deadlines, promise handling and resource limits. Native asynchronous stdlib crypto remains deferred.
- Repeated source descriptors execute independently with their own parameters, cache keys and ETag fragments, while preserving source attribution.
- Localized HTTP requests share search state and delegate retries to HTTP. Derived clients share bounded transport pools while retaining independent routing overrides and cookies; proxy providers publish progressive results.
- Proxy protocol preference is `SOCKS5`, `SOCKS4`, `HTTPS`, `SOCKS4A`, then `HTTP`. Only the plural country contract is supported, and Ghostwire is disabled by default.
- Rust execution APIs accept borrowed `ActionResponse` / `ScraperAggregationOptions`; query and collection constructors use `QueryEndpoint`, `JsonQueryConcurrency` and `CollectionMetadata`. In-process proxy configuration follows the boxed HTTP variant.
- HTTP transport, output and typed-rendering internals are split into focused modules, with source-mirrored tests, centralized defaults, updated Rustdoc and optional performance diagnostics.

#### Fixed

- Coordinated reloads validate a single cached discovery generation before invoking application hooks, batch groups sharing a runtime into one reconstruction, and serialize concurrent requests. Validated contexts carry the immutable inventory through construction, preventing mixed file generations and partial publication of a shared runtime.

- Cached transports refresh when the resolved Chrome executable changes; initialized browsers are reset through the application lifecycle.
- CLI-pinned server fields are ignored in administration writes while other settings remain saveable.
- Permanent administrator password changes explicitly reject a missing current password.
- Pre-response proxy transport failures rotate a dynamic proxy only under the supported retry rules; Proxifly country-file `404` responses yield empty lists.
- Legacy query checks reject wholly unusable extraction while accepting optional missing fields.
- Compact durations such as `1 h 05` parse correctly without unrelated numbers discarding valid duration evidence.
- Standalone proxy feature builds include the controller helpers required by media URL resolution.

### <u>arachnea-http</u>

#### Added

- Configurable browser executable paths, taking precedence over `CHROME_BIN`, with shared browser reset and bounded terminal shutdown.
- Shared loopback routing for built-in engines and pinned Rquest attempts. Tauri/Wry installs native proxy authentication before navigation; macOS 14+ uses authenticated SOCKS5 without direct failover, and unsupported combinations fail before navigation.
- Exact route/selection attribution and early response policies for Rquest, preserving bounded inspection prefixes and conservative delivery evidence.
- An exclusive idle pool retaining up to two compatible Rquest transports per route. Accepted responses and explicitly permitted, fully consumed followed redirects can return transports to the pool.

#### Changed

- Localized requests share search budgets across redirects and safe retries, publish acceptance before body collection and retain separate accepted-body timeouts. Connection setup is bounded to 15 seconds or a shorter configured timeout; reused send/header attempts honor the request timeout with a 60-second ceiling.
- Internal proxy authentication uses a routing-lease username and process-token password.
- `ArachneaHttpError::HttpStatus` includes `retry_after_seconds`; `HttpProxyConfig::Arachnea` owns a boxed core. The unused `ResolvedIframeCache` API is removed.
- Session-cache internals and existing tests use focused source-mirrored modules. Rustdoc documents engine limitations, redirect/retry rules, cookies and pool retention; optional performance diagnostics are disabled by default.

#### Fixed

- Chaser-CF waits for documents and click targets, verifies click success and retains pages during compatible Cloudflare clearance waits.
- Proxy credentials are percent-decoded before Chrome authentication, and additional Chromium arguments preserve the engine defaults.
- Proven pre-send connector failures remain eligible for safe rotation; ambiguous delivery is not automatically replayed.
- Rquest applies total request timeouts to loopback clients, including body collection.
- Debug logging omits raw request bodies and shared cookie-cache contents.

### <u>front-admin</u>

#### Added

- A default dashboard with service-group links/counts, configurable empty-group warnings and account/password setup warnings.
- Public-user management with account creation, temporary-password reset, mandatory-change controls, confirmed deletion and a separate profile-quota form. Password fields support the server's Unicode limits and contextual guidance.
- Arachnéa Proxy settings with effective state, CLI locks and named API-key creation, copy and revocation.
- Service text/metadata filters, localized tags, editable YAML-parameter dialogs and filtered bulk activation with required-credential confirmation.
- Translation service-group configuration and Chrome executable settings with resolved-path hints, restart guidance and command-line locking.

#### Changed

- Settings use responsive independently flowing columns, with a single column in desktop settings popups. Success/reload messages can be dismissed.
- Interface language selection and metadata language values use the shared language catalog and Windows-compatible flags.
- CLI-pinned server fields are hidden and omitted from writes. Account/quota state is refreshed after uncertain writes without operation IDs.

#### Fixed

- Updated Vite to 6.4.6 for development-server and editor-launch security fixes.
- Password strength indicators retain their strongest label at the maximum score.

### <u>front-public</u>

#### Added

- Filled timeline heatmap step graphs above the Video.js seek bar, with real-duration clipping, preserved gaps, responsive/fullscreen geometry, localized accessible labels and source/player cleanup. Decorative players and unavailable/infinite durations remain without a graph.

- Provider-independent `timelineHeatmap` metadata transport from backend normalization through direct/resolved players, trailers and banner sources to the Video.js renderer, with strict interval validation, shared variant metadata and stale-resolution protection. Visual rendering remains pending.

- Optional YAML-defined `next_url` pagination for section and subsection rails, with per-source continuation state, stable identities, retries and numeric-pagination fallback.
- Independently loaded, titled recommendation subsections on entry details, with per-section pagination and errors.

- Public login, mandatory password replacement and sign-out, plus account-scoped profile onboarding, selection, name/avatar editing and management. The toolbar profile menu includes Settings; direct routes wait for profile restoration, and profile changes reset personal runtime state and restore the selected default home.
- Server-backed personal homes, sections, bookmarks and preferences through REST/Tauri, with revision-checked Save/Cancel drafts, conflict handling and reconciliation after uncertain writes.
- Declarative custom homes combining selected-source banners, category shortcuts/content and sections, with inline renaming, ordered editing, optional title merging/interleaving, atomic quick-add and confirmed deletion. Homes use `/home/<title_slug>` routes while retaining UUIDs internally.
- A `/sources` overview, `/source/:sourceId` homes, capability-filtered navigation, metadata previews and a multi-source search combobox. Default-home selection supports the aggregate, a source or a custom home.
- A windowed live TV guide with local-day navigation, sticky channel/time axes, shared timeline scrolling, current-program highlighting and delayed channel/program previews. Selecting a channel or program opens that channel's current live stream.
- Expanded/Compact player layouts with a device-local default. Expanded layout places a scrollable season/episode column beside the player and restores bookmarked episodes before choosing a fallback; the layout toggle is hidden in fullscreen.
- A server picker shared by pre-playback and control-bar menus, with language/subtitle columns, remembered resolution results and bounded automatic fallback across native players and embeds.
- Responsive player controls with an overflow menu, playback speed, chapters, per-type chapter skipping, previous/next episode previews and audio/subtitle language indicators.
- Downloads for MP4 alternatives, subtitles, screenshots, chapter WebVTT and storyboard ZIPs preserving sprite geometry. Actions respect protected playback and share localized progress/error reporting.
- Ordered audio profiles, subtitle language priorities and audio-description preferences with drag/keyboard reordering. Manual choices take precedence until settings are changed; compatible choices survive automatic stream fallbacks.
- Automatic/manual subtitle translation from compatible tracks, including HLS renditions, with per-language authorization, cancellation, visible progress and bounded browser file/ETag caching. Equivalent source refreshes preserve pending generation; the client uses `translation/get_services` and `translation/translate_url` and rejects unsupported URL schemes.
- Shared subtitle appearance settings in Settings and the player, with color/effect previews, subtitle delay and a device-local browser-translation permission. Saved appearance is restored before source loading; cues stay hidden behind the large play overlay without losing track selection.
- Preview-video storyboards alongside image/VTT previews, preserving aspect ratio, decoded frames and position while seeks are pending.
- Banner playback controls with a persisted play/pause preference, keyboard-accessible volume, channel branding and independent player posters.

#### Changed

- Timeline heatmaps render a primary-colored vertical gradient area (35% to transparent) with a 1px themed upper contour, matching the reference curve graphic.

- Timeline heatmaps use bounded smooth curves and a 2px upper contour in the active theme's primary color, preserving the translucent surface and data gaps.

- Timeline heatmaps appear only on progress-control hover with a doubled maximum height of 72px. Available graphs move storyboard previews above the graph while preserving the original tooltip position when no graph is present.

- Zero-intensity heatmap samples retain a 5px gray filled base at any responsive SVG height, while full-intensity samples still reach the top and missing-data gaps stay empty.

- Timeline heatmap maximum height is reduced by 25% to 54px, retaining the 5px minimum fill and the existing vertical position.

- Heatmap profiles use cubic B-spline smoothing for more rounded transitions and continuous curvature, preserving gaps, the minimum filled base and themed upper contour.

- External Video.js subtitle tracks load on activation rather than all being preloaded, including tracks selected automatically through language preferences.

- Trailer, banner and animated-background playback no longer contain provider-specific URL handling. Page URLs use the generic backend resolver; trailer fallback consumes the returned embed link or original embeddable target with confirmation. The iframe allowlist now compares exact hosts, case-sensitive path prefixes and configured query restrictions without provider aliases.

- Legacy YouTube trailers and banner video URLs use native stream resolution. Entry trailers share lazy resolution with their background, ignore stale responses and renew failed or expired streams. YouTube embed fallback requires explicit source-bound confirmation on the main entry surface, even when allowlisted or in unsafe mode, and remains blocked in safe mode. Decorative playback failures retain paired artwork.

- Season episode pagination follows optional provider `next_url` continuations during manual loading, bookmark lookup and cross-season navigation.

- Players consume the structured `streams[]` / `quality` contract, shared metadata and resolved subtitle fallback across entries, episodes, live streams, trailers and banners. Compatible variant switches retain playback state.
- Episode autoplay, chapter autoskip, quality and Expanded/Compact defaults are stored on the current device; track choices and subtitle appearance remain profile-backed. Autoplay/skip changes persist immediately.
- Settings use a scrollable single-column layout with sticky navigation and responsive control rows. Audio and subtitle priorities use the shared language catalog.
- Browser catalog calls use private HTTP-cache revalidation; native calls reuse ETags and cached payloads through conditional IPC replies.
- Profile cache refreshes and custom-home reads share concurrent work, activation avoids duplicate bookmark/section loads, and hidden navigation avoids unnecessary home-list requests. Cross-tab focus/visibility synchronization remains available.
- Category strips use compact labels with optional icons and merge equivalent names across source descriptors. Catalogs preserve subsection boundaries, saved layouts and category/live navigation; single-row collections load more pages when needed.
- Entry episode cards select on click/keyboard activation, preserve playing/paused intent across episode changes and scroll only the selected row into view.
- Backgrounds prefer banner artwork/trailers, with section artwork as fallback. Media, personal-data and sidebar errors use the shared notification stack.
- Entry/player, Video.js/DASH, storage, API-client and styling internals are split into focused modules while retaining public entry points.

#### Fixed

- The player keeps the bottom-right server picker and cinema layout toggle visible when Video.js displays a playback error, including after playback has started.
- Restored audio/subtitle choices wait for initial HLS audio loading, allowing VHS to discover qualities before applying the preferred language. Multi-audio playback no longer needs a manual language switch to populate the quality menu.

- Bookmark restoration loads deferred players and later season pages, waits for in-flight pagination and restores the saved selection before fallback. Cross-season autoplay reuses pages already loaded by its playable-episode probe.
- Chapters declared on a resolver player are kept and installed when the resolved stream returns none, matching the existing storyboard and subtitle fallback.
- Deferred recommendation rails mount before visibility detection; pinned subsection rails retain their active content and navigation.
- Document Picture-in-Picture retains player icons/layout; fullscreen uses a black background. Quality switching avoids poster flashes and retains consistent controls.
- Language flags render correctly on Windows Chromium; media language facts, prices and episode separators use the intended metadata.
- YouTube URL normalization requires HTTP(S) and a valid YouTube domain.
- Updated Vite and affected frontend dependencies for reported security vulnerabilities.

### <u>Other</u>

#### Added

- A six-step implementation plan for the approved provider-independent `timeline_heatmap` contract, covering YouTube qualification, backend/frontend integration, player rendering and delivery checks. No runtime behavior changes.
- Phase-one YouTube heatmap qualification with 100 real segments, a sanitized data snapshot, pinned extractor references and a shared storyboard-request strategy. The final segment exceeds the advertised content duration by one second; visual comparison remains pending because browser probes stayed on advertisements.
- A shared frontend catalog of 183 ISO 639-1 languages, with native/English names, related codes, flags, writing direction and configurable defaults.
- A cross-platform Node.js SVG-to-PNG avatar exporter under `tools/makepng/`, preserving opaque 512 × 512 output and palettes of at most four colors.
- English/French specifications and YAML authoring guides for common scraping, streaming, hosters, proxies, IP-country sources, translation and source-check contracts.

#### Changed

- Documented coordinated delivery of the multitype service inventory, native trailer producers and generic frontend fallback. Local qualification now covers the real programme-entry/background components in Chrome, authenticated controller/proxy access, seeking, captions, storyboard and muted looping; native Tauri playback, physically audible output, signed-URL expiry and production routing remain explicit release qualification gates.

- Shared contributor instructions document resource ownership, responsibility-based module splitting, source-mirrored tests, centralized defaults and optional performance diagnostics.

#### Fixed

- Frontend Vite launchers use a repository-local temporary directory on Windows to avoid antivirus locks on esbuild transform files.
- The root Windows installer checks npm before updating frontend dependencies and offers to install Node.js LTS with npm through WinGet after explicit confirmation, reloading PATH for the current run.
- Shell scripts and Dockerfiles use LF line endings across platforms; Windows command scripts retain CRLF.
- The makepng lockfile matches patched `sharp` 0.35.5 and native image libraries.
