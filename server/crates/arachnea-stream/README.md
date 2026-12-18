# Arachnea Stream

## Source table assembly and resolver conversion

Stream opens its application databases and delegates the `SourceServiceRecord`
table to Scrapyfy's `memory_source_store` / `sqlite_source_store` factories.
The SQLite source table still shares the services database connection with the
parameter table; database/table names, schemas and encryption keys are unchanged.
Proxy and Cloudflare table assembly remains in Stream.

Video players and `get_stream` use `streams[]`: each source contains
`url`, a canonical `type` (`hls`, `dash`, `mp4`, `webm`, `ogg`), optional
`quality` (SD, HD, 1080p) and `lang`, and its own DRM context. Sources have no IDs. Storyboard,
chapters and subtitles are siblings of `streams` on the player or resolution
response. All checked-in YAML and Rust producers use this contract; old
direct-link/URL-array payloads and the former `stream` wrapper are unsupported.
The optional `storyboard_video` object carries a seekable preview URL and optional
frame dimensions. YAML conversion validates it and proxies the video with the
first variant's headers and routing; clients infer omitted dimensions from the
file and contain its frames without changing their aspect ratio.
The optional `timeline_heatmap` object carries a provider-independent `metric`
(`replay`, `engagement` or `highlight`) and nonempty `segments` with numeric
`start`/`end` in seconds and `value` in `[0, 1]`. Typed stream deserialization and
YAML resolver conversion discard invalid segments, sort and deduplicate them,
and omit empty, unsupported or overlapping curves without rejecting playable
streams. Scores, gaps and source bounds are preserved. Direct catalogue players
remain scraper results: their producers must emit this same valid contract;
they do not pass through `PlayerStream` validation. YouTube produces this metadata;
the public player displays valid curves above the seek bar for controlled videos
with finite media duration.
Deploy the public frontend and server together. YAML changes already invalidate
affected server response caches through their YAML hash.

Scraper shaping stays in YAML and generic post-processors. `zip_fields` converts
aligned fields into explicit source objects, including nested episode/player
containers. Static queries declare the array value directly. Resolver conversion
validates sources, filters invalid auxiliary tracks and inserts Referer only
when the individual source has not declared one. Proxy rewriting preserves each
source's transport headers and routing context without exposing those headers.

## Experimental YouTube source

The experimental YouTube YAML source defaults to enabled for both catalogue and
hoster resolution through one `service_types` declaration. It provides public topic rails, video
search and details, and deferred recommendations from YouTube's `next` endpoint.
Channel links open Home by default. Channel pages accept canonical IDs or public
handles, expose the provider's Home/Videos/Playlists tabs, channel logo, largest
banner image and featured video through the existing banner player resolver.
Home shelves preserve provider order; shelves with browse/playlist destinations
load through `get_section`, while shelves without a destination keep their inline
video previews. Anonymous HTML requests send the `SOCS=CAI` cookie to avoid the
European consent-page redirect; no signed-in YouTube session is used.

Playlist cards open `get_entry` as `video/show/serie`, with one season per
playlist. `get_season` returns ordered video episodes with native player
resolvers, images, durations and provider episode indices. Private/deleted or
otherwise unavailable videos can be omitted by YouTube; advertised playlist
counts can exceed the accessible episode count, and a final continuation can be
empty. The frontend follows optional `next_url` values for both manual loading
and cross-season episode navigation, retaining page-number fallback for sources
that do not expose continuation URLs.

Channel, shelf, playlist and recommendation pages use `browse`/`next` with
context-bound cursors scoped to the destination, browse parameters, page, WEB
client version and locale. Current lockup cards and legacy video/playlist
renderers map to existing public cards. Recommendations load on demand and do
not trigger another request in `get_entry`.

Video details retain normalized publication dates, largest advertised thumbnails
and description-derived chapters. They expose language labels from explicit
audio and caption tracks and the channel avatar from the same watch-page
response when available.
YouTube playlist episodes and catalogue cards can provide relative publication
ages, which cannot be mapped to an exact publication date. Audio language is
typically absent from those responses. Native playback uses VISIONOS HLS, WebVTT
captions and the largest available watch-page/native storyboard candidate.
Native resolution also extracts optional `timeline_heatmap` replay scores from
`ytInitialData` in the same anonymous watch-page request used for the storyboard,
without an additional request. The page's content ID must match the target and
exactly one `MARKER_TYPE_HEATMAP` list must be present. The YAML converts integer
millisecond numbers/strings to seconds, discards malformed markers and exposes
normalized numeric scores through the generic contract. Missing/malformed heatmap
data and optional watch-request failures leave native playback available. Watch
storyboard parsing is independent and the native storyboard remains a fallback.
No page scripts are executed. The public frontend displays the curve for native
videos with controls once finite media duration is available; decorative backgrounds
and iframe players do not display it.
Native resolution also exposes YouTube's per-video `translationLanguages` as
additional proxied WebVTT tracks, labeled `YouTube auto-translation`. Existing
caption languages are retained instead of adding translated duplicates. Only
translated tracks have `auto_translate: true`; original captions, including ASR
transcriptions, have `auto_translate: false`. The
source favors captions matching the original audio track when identified,
otherwise default-audio caption order, with a manual track preferred over ASR
for the selected language. Without a usable translatable source or target list,
only the existing captions are returned. Signed parameters and caption variants
are preserved when setting `fmt=vtt` and `tlang`. The public player downloads
external tracks only when activated, including activation by language profiles.
Translated tracks explicitly select the proxy's native HTTP/3 transport through
`Arachnea-Proxy-Http-Version: "3"`; original captions retain the default transport.
This avoids the HTTP/1.1 rejection reproduced for translated timed-text URLs.
HTTP/3 currently requires a direct UDP-capable route and validates the server
certificate. Unsupported remote proxy chains fail rather than being bypassed.
Advertised translations are not download-validated during resolution: YouTube
can reject them with HTTP 429 or return an empty response. Translated playback
still requires deployment qualification; no browser proof token is generated by
the YAML.
Live/restricted videos remain unsupported. Both `get_stream` paths share the native
pipeline, with `url` and `query_url` carrying the original target independently of the
query's API request URL. Catalogue players keep `scraper-query`; third-party video
targets use the hoster role through `stream-resolver`. Its static `can_resolve_url`
recognizes watch, youtu.be, shorts, embed, live URL forms and nocookie embeds without
network requests. It rejects channel/playlist-only URLs, spoofed hosts and invalid IDs.
The native player still refuses content marked live.

Anime-Sama supplies a validated stable YouTube trailer target using
`trailer: {resolver: stream-resolver, target: "https://www.youtube.com/embed/<video-id>"}`.
The public frontend adapts legacy trailer and banner page URLs to the generic
resolver without provider-specific conversion. Entry and background surfaces share
native resolution; the main entry surface can offer the generic embedded player
after explicit confirmation, using an `embed-link` response or the original target. Safe mode blocks that
fallback, and decorative surfaces retain native playback or artwork. Fawesome and
TF1 direct preview videos keep their native paths.

The HLS extraction uses `resolve_url` with `proxy: true`, `proxy_headers` and
`proxy_replace_all`, so child manifests, media and quoted URI attributes inherit
the application proxy options in both roles. The YAML preserves the target Referer
and available proxy-country hints; already proxied URLs keep a single proxy prefix.
Existing subtitle, storyboard and chapter extraction is reused. The backend transfer
check passes for both resolver paths. On 2026-12-18,
the Anime-Sama Frieren trailer (`-kxk0UXV3RQ`) supplied two HLS manifests and
201,912 media bytes per resolver through the proxy handler. A separate temporary
application instance verified HTTP 401 without a session and HTTP 200 for
content, native resolution and the HLS proxy with a temporary authenticated account.

Chrome qualification of the real `ProgramEntryDetails` and background components
verified advancing decoded video/audio counters, seeking to 25 seconds, five quality
levels, storyboard readiness, 67 WebVTT cues and subtitle activation. The main player
was unmuted; the background stayed muted and looped at the end. A generic local
embed fixture verified no iframe before confirmation, safe-mode blocking and reset
on target changes. This does not establish acoustically audible output, native Tauri
playback, natural signed-URL expiry or production reverse-proxy behavior. See the
[delivery qualification](../../../docs/dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026)
for the exact scope and remaining deployment checks.

Deploy the backend, complete `services/` tree and rebuilt public frontend together.
The producer catalogue source must also be enabled; Anime-Sama remains disabled by
default independently of the YouTube hoster role. Its `base_url` default is now
`https://anime-sama.tv`; a persisted override still wins and may need resetting.

Saved activation choices remain independent by group and take precedence over the new
default. Existing installations may retain the former catalogue `false`; reset that
YouTube role to its manifest default in administration when enabling it is desired.
The schema cannot distinguish a synchronized old default from an intentional disable.
The new hoster role starts enabled when its own group has no saved state.

The existing resolver URL-validation scenario also supports explicit live qualification:

```sh
ARACHNEA_TEST_YOUTUBE_LIVE_URL='https://www.youtube.com/watch?v=aqz-KE-bpKQ' \
  cargo test -p arachnea-stream --lib stream_resolver::tests::get_stream_rejects_non_http_url -- --exact --nocapture
```

Without that variable the scenario checks recognition locally. The live branch calls
both Stream facade resolver paths, follows inherited HLS URLs through the actual proxy handler,
and checks TS/MP4 media bytes. It does not create an account or modify application service
activation records; its runtime stores are in memory. The reported `JDG` search timeout
remains to be reproduced in the application session.
Reload the source and rebuild/reload the public frontend to apply playlist season
pagination support.

## Resolver HTML fallback

Stream delegates fallback document retrieval to Scrapyfy's
`fetch_html_document`, explicitly enabling literal JavaScript redirects. It
retains its existing 1 MiB accepted body size and separate HTTP and JavaScript
budgets of `DEFAULT_MAX_REDIRECTS` (currently 16 each). The HTTP budget resets on
each JavaScript hop, and the size check occurs after the body is materialized.
Resolver recognition, hoster errors, stream conversion and final iframe fallback
remain in Stream. Literal redirect recognition is not enabled for other queries.

LuluStream mirrors, including `lplaygo.com`, are recognized from the LuluStream
marker in either `<title>` or a literal `document.title` assignment. Expired or
deleted file pages are recognized by their error text and return the terminal
message `File is no longer available as it expired or has been deleted.`.

SaveFiles extracts the same terminal error message from its `POST /dl` player
response for expired or deleted files, including responses with HTTP status 200.

## Shared source defaults and IP-country CLI

Stream discovers `services/services.json` once per construction and delegates missing
source-state registration for valid groups to Scrapyfy's synchronous adapter. Catalogue,
hosters, proxy/IP-country providers and optional translation project the same immutable
inventory. A broken optional branch remains attributed to its group; required catalogue
or hoster errors prevent construction. Initial catalogue/default synchronization remains
strict about missing catalogue YAML; ordinary manifest runtime loading still skips missing
files with diagnostics, and explicit direct-file loads remain strict. Provider snapshots
retain their own system-proxy handles without rereading YAML.

Inventory construction lives in `src/stream_scraper/inventory.rs`, keeping its factory
methods on the existing `StreamScraper` API and the facade below the source size limit.

Reload validation and construction use the same immutable discovery snapshot. Catalogue,
hosters (including `arachnea-stream-hoster`), proxies, IP-country and translation publish
one replacement together, with one build and browser reset per `reload_all`. Any group
validation or enabled-query compilation failure rejects the entire replacement; startup
retains its optional-branch tolerance. Failed reloads keep the old instance, and report
all groups of that runtime as unapplied. Group-specific activation, parameters, credentials
and cache keys remain independent. File edits during construction are read on the next
reload. Concurrent reload requests are serialized, and registration endpoints stay stable.

The legacy `with_services_config_path` build option replaces only the catalogue manifest
branch. To supply a custom root, start with `ServiceInventoryConfig::bundled()`, set its
`manifest_path`, adjust group branch paths if needed, then pass it to
`StreamScraperBuildOptions::with_service_inventory_config`. Branch paths are relative to
the root manifest directory; replacement paths resolve against application resources
unless absolute. Custom roots may instead use explicit `service_types` on each YAML;
legacy YAML needs a configured branch fallback. Rebuilds and administration retain these
settings. The existing Tauri resource mapping includes the entire inventory directory.

Ordered country hints use Core's shared primitives; scraper-query validation retains its existing
contextual error message and ignores empty values without sorting the hints.

`--refresh-ip-countries` constructs the application and delegates inventory
collection and file refresh to Scrapyfy. Its fresh inventory is not populated
from SQLite or proxy-source queries before collection, so successful execution
currently replaces `data/ip-countries.json` with `[]`. The path is relative to
the process working directory. SQLite proxy records are not deleted. This
existing CLI limitation is tracked separately; this extraction does not fix it.

## Source organization and validation

`src/stream_scraper.rs` remains the public facade. Private modules under `src/stream_scraper/` implement catalog operations, playback, persistence setup and controller registration. `src/stream_resolver/` separates HTML fallback fetching, literal redirect recognition and conversion of extracted metadata. TF1 and RTLplay authentication/media/license helpers stay in private modules under their provider directories. Existing public import paths and controller commands remain available.

M6 authentication, API-key discovery and session caches live in
`src/services/m6play_resolver/authentication.rs`; replay metadata, manifest
selection, storyboards and chapters live in its `media.rs` module. RMC/BFM Play
uses private `authentication.rs`, `playback.rs` and `payload.rs` modules under
`src/services/rmcbfmplay_resolver/` for Cognito sessions and authenticated BFF
requests, manifest/DRM selection, and JSON traversal/diagnostics respectively.
The parent resolver files retain replay/live orchestration and provider constants.
Moving these helpers preserves cache lifetimes, login locks, request order,
playback selection and tracing targets.

Constants used by only one service resolver are documented at the beginning of its `src/services/*_resolver.rs` file; private child modules reuse those definitions. Constants genuinely shared by several service resolvers stay in `src/lib.rs`, alongside application and generic facade constants. The common user-agent, diagnostic preview limit and license-token length are defined once there. Defaults, endpoint identifiers, timeouts, token lifetimes, persisted store names and encryption-key bytes retain their values. The executable imports its configuration path and credentials key from the library; those constants are public because the binary is a separate Rust crate. Mutable session/license caches stay with their owners.

Existing unit suites mirror `src/stream_resolver.rs` and `src/stream_scraper.rs` under crate-root `tests/`. Shared test-only helpers live under `tests/support/`, with conditional `#[path]` loading. `autotests = false` prevents Cargo from also treating the mirrored files as integration targets requiring public-only access. The Scrapyfy development dependency still enables `test-support`. Resolver fixture setup configures the application data directory before building the runtime, allowing isolated test execution. An atomic suffix keeps concurrent fixture directories distinct even when clock timestamps coincide. Source-check navigation is declared in independent YAML contracts, including category and deferred-section dependencies.

From `server/`, the regular command runs the local resolver/static metadata
checks without provider calls or explicit skip filters:

```sh
cargo test -p arachnea-stream --all-features
```

There are fourteen local tests and five ignored live integration entry points:
all discovered services, one selected service, home, search and entry checks.
Omitting `--all-features` uses the same policy without optional performance
diagnostics. An ignored scenario is not counted as successful live coverage.
Native GUI behavior and provider health require separate validation.

## Subtitle translation pipeline

`translation/get_services` returns the effective public catalog. `GET
<api-base>/translation/translate_url` returns complete `text/vtt` with an ETag,
or an empty `304` after conditional revalidation. The query requires `url`,
`target` and `content-type: text/vtt`; `source`, `track_id` and `policy` are
optional. The frontend JSON-encodes query values, retains the file/ETag pair and
retries without a validator if the body is missing. `HEAD` returns `405 Allow:
GET` before retrieval or translation. The former routes and parameter names
have no compatibility aliases.

`arachnea-translation` owns document contracts, MIME dispatch, WebVTT,
orchestration, revalidation and the handlers. Stream injects the current runtime
snapshot and configures the shared authorized retrieval adapters. Rust consumers
import document contracts, retrieval and catalog types directly from
`arachnea-translation`; the former Stream translation compatibility modules
and unused translation accessors have been removed.
Application translation requests use `translation/translate_url`. Its composite ETag binds the source,
document type, languages, policy, access scope, pipeline and effective provider
configuration, including loaded metadata. Source freshness and eligibility are
rechecked before `304`. No subtitle file is stored server-side.

`SubtitleHttpRetrieval` validates and pins public DNS addresses at every hop.
Direct sources use the HTTP client; known application proxy paths are decoded
in-process by the shared proxy decoder and use the application routing core.
Countries, fallback policy, cookies, header actions, response policies and
allowlisted TLS options retain their normal semantics. Host and TLS names stay
logical while the proxy connects to the validated IP, using CONNECT even for
plain HTTP through an HTTP proxy. Source headers and cookies are cleared across
origins. Source and transformed-result byte counts are checked; proxy responses
must honor `Accept-Encoding: identity`. Redirected or transformed sources use a
content hash rather than replaying a validator from a different representation.

Finite HLS WebVTT media playlists are assembled before translation, with timestamp-map
normalization, duplicate cue removal and aggregate byte/cue bounds. Assembly is limited
to 4096 segments and 120 seconds. Live, encrypted, discontinuous and byte-range
playlists are rejected. Segment requests retain proxy routing and destination checks;
revalidation hashes the assembled document. Provider URL mode is disabled for assembly.

HTTP, proxy and HLS retrieval implementations live in `arachnea-translation`;
Stream activates `retrieval-proxy` and `document-vtt` and imports
`document::http::SubtitleHttpRetrieval` directly. Provider metadata remains fixed to the loaded
catalog revision throughout selection and execution.

Stream implements `TranslationSnapshot` to expose the catalog, aggregator,
service group and configured retriever. It calls `api::register_routes` once
with a factory returning `reloadable.current()`. Translation constructs both
route handlers and retains one snapshot for the complete request; Stream has no
translation route delegates or `stream_scraper/subtitle_translation.rs` module.
The application supplies the shared proxy runtime. Sources requiring
headers are excluded from provider URL translation.

The orchestrator can use a provider URL capability when the caller explicitly
marks the exact source URL public and credential-free; query strings, fragments,
redirects and unit-budgeted services disqualify that route. It checks the source
afterward and rejects changed documents, altered cue structure, timing or markup.
Local qualification covers text/URL execution and conditional retrieval using a
simulated provider and HTTP proxy. Real providers remain to be qualified with
credentials. The REST/Tauri file endpoint returns `405` to `HEAD` without retrieval or translation.

Concurrent uncached requests can translate independently. Provider account
budgets bound concurrency; no source/result index, durable lock or file cache
is created. A client that has lost its body must omit its old validator.

The WebVTT pipeline parses and serializes complete documents while keeping the
signature, optional header metadata, cue identifiers, raw timing lines and
settings, payload lines and `NOTE`/`STYLE`/`REGION` blocks. Input must be valid
UTF-8; an initial BOM is accepted and CRLF/CR line endings are normalized to LF.
Timestamps use `mm:ss.mmm` or `hh:mm:ss.mmm` and require an end later than the
start.

Only visible cue text is submitted to translation. Inline markup and internal
timestamps remain in place and act as protected segment boundaries, so a
provider cannot alter or drop them. Entities are decoded before translation and
re-escaped on output, and a translation cannot inject tags or blank lines. Long
text runs are split at sentence, word and finally Unicode-character boundaries
using the longest prefix that fits the provider limit; whitespace joiners are
restored on reconstruction. Each part maps to a stable block identifier
(`cue-{block}:run-{run}:part-{part}`), and applying results rejects missing,
extra, reordered or empty segments instead of publishing a partial document.

Local bounds default to 4 MiB of decompressed input, 10,000 cues and 500,000
translatable units (`LocalSubtitleLimits`). Batch planning is delegated to
`arachnea-translation`.

The effective translation catalog exposes `translation_max_concurrent_requests`,
`translation_max_units_per_window` and `translation_budget_window_seconds`. The
generic bridge maps provider HTTP statuses to normalized categories. Translation
provides a process-local budget shared by service identifier; reloading account
limits preserves consumed quota and active reservations. A zero unit quota means
no quota limit but concurrency remains bounded. Document orchestration combines
offline Scrapyfy body measurement, deterministic candidate ranking and live
account availability before execution. It carries the selected local limits
into execution and never switches providers after a translation failure.
Budgets are fixed windows starting with first use, reset on process restart and
cannot observe other clients using the same provider account. Separate YAML
services using one account must be configured to share its quota conservatively.
The module is compiled with the stream crate:

```sh
cargo check -p arachnea-stream
```

## Service integration checks

From `server/`, use the existing Rust `test_all_services` test directly:

```sh
# All sources, when ARACHNEA_TEST_QUERY_SOURCE is not defined
cargo test -p arachnea-stream --lib stream_scraper::tests::test_all_services -- --exact --ignored --nocapture

# One source
ARACHNEA_TEST_QUERY_SOURCE=anime-sama \
  cargo test -p arachnea-stream --lib stream_scraper::tests::test_all_services -- --exact --ignored --nocapture

# All sources explicitly
ARACHNEA_TEST_QUERY_SOURCE='*' \
  cargo test -p arachnea-stream --lib stream_scraper::tests::test_all_services -- --exact --ignored --nocapture
```

An absent variable or exact `*` selects all discovered production YAML files.
An ID or services-relative path selects one source; empty, non-Unicode, unknown
or ambiguous selections fail explicitly. The legacy `test_service` entry point
uses the same rules. Select one exact full-scenario entry point to avoid duplicate
runs. No JavaScript launcher, extra binary or Cargo alias is needed. From the
repository root, add `--manifest-path server/Cargo.toml` after `cargo test`.

Rust resolves service IDs from the production YAML `id`, checks ambiguity, and
recursively discovers `.yaml` files under `server/services/arachnea-stream/`.
No provider list is maintained in code or selected from the fixtures.
The explicit all-source selection includes sources disabled in production and YAML files
not registered in the manifest. Registered sources retain their manifest parameter
overrides; unregistered sources use their own YAML defaults.

Each production path requires the matching independent contract under
`tests/fixtures/services/`, preserving the `arachnea-stream/dark-stream/` or
`arachnea-stream/legal-stream/` hierarchy. All selected contracts are validated
independently before provider requests. A missing contract is reported as
`not_tested`; an invalid contract is a source failure. Both leave other valid
sources eligible for execution. No expectations are generated from production.
Runtime failures and recoverable source panics also leave later services running.

Use `capabilities.not_expected` in a test contract to explicitly declare operations
absent from the production YAML. The loader verifies their absence; they are not
called and do not contribute table rows or severity totals. Production operations
without test scenarios, including operations unsupported by schema v1, appear as
`Skip` with `Warning` severity and an explicit test-not-implemented message. The
table separates status (`Passed`, `Skip`, `Blocked`, `Failed`) from severity
(`Ok`, `Warning`, `Error`). A missing source contract also appears as `Skip`/`Warning`
and continues to fail the aggregate for incomplete source coverage.

Reference inputs may declare ordered `fallbacks`: the runner tries the primary
reference first, then each fallback in declaration order, and only blocks the
consumer when no target yields a usable value. Every fallback is validated as a
backward reference that mirrors its upstream `expect.items_path`, and diagnostics
name the reference that supplied the input.

Steps for `get_category`, `get_section` and `get_recommendations` may declare
`source_params`, a mapping of provider-defined runtime parameters. Values are
nonblank literals or references with the same dependency rules as inputs, and the
runner forwards them to the typed facade for the selected source. Reserved keys
(`name`, `source`, `query_url`, `page`) and other operations are rejected;
pagination stays derived from `page` and the manifest `page_size`. This lets the
Antenne Réunion `home_type` and TF1 `channel` category/section steps run without
provider branches in Rust.

The runner supports 14 operations, including seasons, live catalogs and channels,
banners, recommendations, legacy episodes and source-owned YAML stream resolution.
The 55 previously unsupported production operations now have scenarios.
`get_live` uses `query_url` as its channel argument; do not duplicate it as a
source parameter.

At batch 5 completion, the scan discovers 21 configurations with nine contracts
and twelve missing contracts. An all-source run executes the nine covered sources
and reports the twelve others as not tested. The final summary includes counts
(`selected`, `attempted`, `passed`, `failed`, `not_tested`, `not_applicable`) and
one result/reason per source. Aggregate failure for any failed or untested source
occurs only after the other services finish and the summary is printed.
The twelve contracts will be authored separately and discovered automatically. Historical
`server/data-test/` expectations were removed after migration.

A filtered operation selects its effective transitive prerequisites:

```sh
ARACHNEA_TEST_QUERY_SOURCE=arachnea-stream/legal-stream/rtlplay-be.yaml \
  cargo test -p arachnea-stream --lib stream_scraper::tests::test_query_search -- --exact --ignored --nocapture
```

Without a source selection, or with `*`, the ordinary metadata test validates
all 21 checked-in contracts and their static metadata. It preserves capability
advertising, empty/unknown home-filter and request parsing assertions. Filtered
live checks use the same selection rules; set a service ID to target one source,
or leave the variable undefined/use `*` for all.
Prefer an exact test filter; a broad `--ignored` selection can execute overlapping
full and filtered scenarios.

`ARACHNEA_TEST_SEARCH_TERM` and `ARACHNEA_TEST_ENTRY_URL` remain explicit diagnostic
overrides for executed search/detail steps. The Rust tests read these variables
directly; blank or irrelevant overrides fail configuration. A filtered detail override
removes only its replaced input dependency. Runs using overrides are labelled
diagnostic, and filtered checks cannot claim complete source health.

The six scraper test definitions use the strict v1 loader in
`tests/support/source_checks.rs`. `tests/support/stream_scraper.rs` prepares one
isolated Stream collection per source, retaining independent in-memory application,
session and activation stores and temporary credentials. Adapters and bounded
execution live in `tests/support/source_checks/`; shared JSON assertions stay in
Scrapyfy test support. No provider-specific branches or reference defaults belong
in the generic Rust harness.

Every scenario operation uses a fresh context without validators and a fresh
cache directory. Server-cache handles close before cleanup, with a separate
five-second shutdown bound. Step/source deadlines and no runner retries bound
execution; they do not cap internal HTTP fan-out or prove playback/DRM. Reports
include per-source/step counts, minima, paths, invalid JSON kinds, blocked steps,
exclusions and uncovered operations. Input references use fingerprints and URL
origins, without paths or secrets. Opaque envelope failures remain contract
failures because their typed transport cause is unavailable. `partial_coverage`
also accounts for uncovered production capabilities.

The 2026-10-29 batch 4 qualification observed 40/42 passed steps across nine
contracts, retaining LN24's Belgian proxy-routing envelope failure and RTL Play's
null-description mismatch. Those results remain historical; batch 5 changes
execution selection without waiving either failure. CI may use the ordinary
local Cargo command; no live CI job, schedule or monitoring is installed.

See [the service-test YAML guide](../../../docs/specifications/arachnea-stream-source-checks-en.md),
[batch 4 results](../../../docs/dev-tracking/source-checks-lot4-2026-10-29.md) and
[batch 5 execution policy](../../../docs/dev-tracking/source-checks-lot5-2026-10-30.md).

## Direct fallback when a country proxy is unavailable

Stream scraper and resolver requests enable `fallback_direct` on their proxy core.
The `/proxy` web handler is also instantiated with `fallback_direct: true`.
If no usable proxy exists in the requested countries, routing falls back to a
connection without any remote proxy. Other transport and origin failures retain
their existing error behavior. A geo-restricted origin may still deny direct access.

The web proxy's `opts` JSON can override the default with `{"fallback_direct": false}`
or `true`. Alternatively, use `Arachnea-Proxy-Fallback-Direct: false` or `true`;
the URL option takes precedence over that header. Proxy privacy restrictions remain
applicable. An unavailable country proxy is returned as a source-attributed error
alongside successfully extracted data in `get_entry` and other scraper aggregation
responses. The existing frontend error adapter receives both through the usual
`data` / `errors` envelope. Responses containing errors are not converted to HTTP 304.

## Localized proxy persistence

The physical `proxy-inventory` store owns the `proxy-inventory`,
`proxy-preferences` and `proxy-failures` tables in the application data
directory's `data/proxy-inventory.sqlite3`, sharing one SQLite connection.
Each table has its own typed view and schema. Preferences retain up to three
accepted endpoints per exact destination without age expiration. Failure records
retain bounded rediscovery protection (1,024 endpoints, 48 hours from eviction,
cleaned on demand). These stores are shared across aggregator rebuilds; no worker
is started. Compatibility application constructors use memory-only stores.
The other physical stores use `data/cloudflare-session.sqlite3` and
`data/arachnea-services.sqlite3`. WAL/SHM files, when present, are adjacent
`<STORENAME>.sqlite3-wal` / `<STORENAME>.sqlite3-shm` files. Old
`<STORENAME>/records.sqlite3*` databases are ignored, not imported or deleted.
The first run with this layout starts with empty proxy records, accepted
histories, eviction protection and Cloudflare sessions. Existing service
activation overrides and stored credentials in the old services database must
be configured again. New-format data survives subsequent restarts; no legacy
reset directory or schema marker is created. Sharing one database does not
make endpoint eviction and preference cleanup a single transaction.

`arachnea-stream` is the executable Rust backend crate. It wires the stream service facade, player resolvers, configured scraper sources, credentials storage, and the selected controller backend.

## Responsibilities

- Own the `arachnea` backend executable entry point in `src/main.rs`.
- Own the stream facade in `src/stream_scraper.rs`.
- Own player resolver services in `src/services/`.
- Own episode and player identities, resolved embed URLs and any associated cache policies. `arachnea-http` provides generic browser operations; the removed, unused `ResolvedIframeCache` is not part of the active resolution flow.
- Depend on `arachnea-core` for controller and persistence primitives.
- Supply the Tauri context, embedded frontend assets, custom URI scheme, and API prefix to `arachnea-core`.
- Depend on `arachnea-scrapyfy` for generic scraper query execution.

Protected playback dispatch passes a borrowed internal `PlayerStreamRequest`
containing the resolver identifier, target, service parameters and proxy countries.
All eight provider implementations share this input contract; aggregator, credentials
store and endpoint settings remain separate. This grouping introduces no allocation
or change to authentication, DRM, routing or returned streams.

## Application Assets

Tauri application assets live in this crate:

- `tauri.conf.json`
- `capabilities/`
- `icons/`

The crate build script runs Tauri build helpers from this crate root so these files remain the source of truth. `src/main.rs` passes the generated Tauri context and embedded assets into the generic Tauri controller implemented by `arachnea-core`.

The private `ResolveAttemptResult::Stream` and `ResolvedStream::Stream` variants
own boxed player streams. Successful YAML resolution allocates after proxy
shaping and forwards that same box through direct/HTML fallback result handling.
Protected-provider and explicit scraper-query results are boxed once at the
facade boundary. Failed attempts, terminal errors and iframe fallback add no
stream box. The untagged JSON union, field names and omitted fields are unchanged.
This adds one allocation per successfully returned stream; no runtime speedup is
claimed.

Stream's direct in-process proxy configuration now uses
`HttpProxyConfig::Arachnea(Box::new(core))`. Cloning that variant allocates a fresh
box while preserving the core's existing clone behavior; see the HTTP README.

## Commands

The private CLI parser boxes both parsed option values together only for an
ordinary backend startup and moves them out before controller setup. Help,
country refresh and parsing errors retain their existing paths. This adds one
startup allocation; persisted settings and command-line overrides remain distinct
and retain their original precedence.

The `load_home` REST/Tauri command accepts optional exact `sources` identifiers.
Omission selects all loaded sources; `[]` returns an empty success without
provider calls or ETag. Null, invalid types and blank identifiers are rejected.
Unknown/unavailable/unsupported sources return per-source errors alongside any
valid results, never a fallback to all sources. Filtered error responses omit
the ETag; unfiltered requests preserve their existing cache behavior.
`get_service` advertises sorted `supported_queries` filtered to Stream operations
from the loaded catalogue registry (excluding hoster recognition and internal helpers),
joined by metadata id; filters never reactivate disabled sources. See the stream
FR/EN specifications for transport examples.

New YAML rail identity mappings use the `key` field with `rail:<provider-id>`
values (Arte, TF1, France TV, RMC BFM Play), independently from display titles.
LN24's single category rail uses `rail:category-content`. Existing keys are not
renamed. Local HTML rails without persistent container ids retain documented
descriptor/fragile-label fallbacks; random slider UIDs and array positions are
not stable identities. See the Section contract in the stream specifications.

- `cd server && cargo run -p arachnea-stream --bin arachnea` - Run the backend executable. Add `--server-public` to bind the server to `0.0.0.0` so the web interface and API are reachable through any local network hostname or IP (for example `http://localhost:8080/`).
- `cd server && cargo check -p arachnea-stream` - Type-check this crate.
- `cd server && cargo test -p arachnea-stream` - Run local tests; live integration scenarios are ignored by default.
- `cd server/crates/arachnea-stream && cargo tauri build` - Build the Tauri desktop application and release bundles.
- `cd server/crates/arachnea-stream && cargo tauri build --target <target-triple>` - Build a platform-specific Tauri bundle once the target and native platform toolchain are installed. See the root and server README files for cross-platform setup notes.

## M6 Play Geographic Routing

When `get_stream` receives no explicit `proxy_countries`, the M6 resolver reads
`areas[*].zone_id` from the selected replay clip (`clips[0]`) or live object
(`live`). Area `11` selects `AD, FR, GP, GF, MQ, YT, MC, NC, PF, RE, BL, MF,
PM, TF, WF`, using the same area mapping as the catalogue YAML. Area `34`
indicates worldwide availability and takes precedence when both areas occur.
Missing or unknown areas add no geographic routing hints. Explicit caller
countries retain precedence.

Replay manifest redirect resolution and the returned proxy URL use the resulting
countries; live manifest proxy URLs carry them as well. This works even when
the catalogue player omitted country hints or `get_stream` was called directly.
Authentication and the initial metadata lookup retain the caller's routing
hints; DRM license handling is unchanged. Country hints allow a direct route
when the local country is already allowed, according to the existing proxy policy.

## M6 Play API Key Preparation

Replay and live session setup share a 20-second total budget for the optional
login-page and JavaScript-bundle lookup of the public Gigya API key. The longer
budget lets cold localized-proxy discovery find a French route for those two
`www.6play.fr` requests before setup falls back. If lookup fails or exceeds that
budget, setup uses the existing bundled fallback key.
This deadline ends the awaited lookup; it does not add a detached refresh task.

The process keeps one API-key cache entry, shared across logins under the existing
login lock: discovered keys live for 15 minutes, and fallback keys for one minute
before another web lookup is allowed. Cache locks are never held during network
requests. A parsed Gigya JSONP response with a nonzero numeric `errorCode`
invalidates the submitted key's cache entry for the next login attempt, without
replaying the POST. Front-auth or transport failures do not invalidate this key.
The cache is memory-only and is separate from credentials and the session cache.
Diagnostics report lookup/cache use, duration and fallback without key values.

This bounds API-key preparation, not the complete `get_stream` operation. The
existing proxy routing, per-request search budgets, session handling and safe
replay rules continue to govern subsequent authentication and video requests.

## M6 Play Premium Metadata

The M6 Play YAML source emits `price: premium` only when `freemium_products`
include a product of type `content`. `contains_freemium` is not an access
restriction indicator: it can be true even for programmes with free episodes.
Programme details also inspect the first 100 published full videos with one
additional middleware request, since programme-level products can be empty
even for paid replays. A premium programme flag means that an explicit paid
content product exists on the programme or one of those videos, not that every
episode requires a subscription. Season episodes are evaluated individually.
Optional playback benefits and absent content-access products do not mark
content as premium. Catalogue cards use only their own explicit products;
paid videos beyond the detail lookup's first 100 items are not inferred.

Algolia search and layout recommendation cards currently omit this field
because their programme payloads do not provide the same explicit access
indicators. No additional per-card requests are made to infer access.

## TF1+ Programme Players

TF1+ detail extraction keeps the editorial-list lookup and also requests the
public programme cover watch action by exact programme slug. Only
`WatchButtonAction` items with a `REPLAY` video supply resolver targets; order
and navigation actions are excluded from player discovery. This covers films
without editorial lists without relying on search ranking or accidentally
selecting another programme.
Watch-action video links use `program.initialChannel.slug`, and `price: premium`
is emitted only when the video's `decoration.showPayBadge` is true.

TVOD `OrderAction` items supply the rental amount from `buttonDecoration.ctaLabel`
as a canonical monetary `price` (for example, `3.99 EUR`), not a subscription
marker or a playable resolver target. The euro amount is extracted dynamically;
missing or unrecognized monetary labels do not produce a price.

Search video cards extract monetary amounts only from `TVOD` offer prices.
They emit `premium` only when `video.rights` is exactly `["MAX"]`; optional
SVOD and ad-free offers also occur on free replays and trailers and are not
evidence of paid-only access. Search programme cards with `PURCHASE_REQUIRED`
fetch their exact programme call-to-action to obtain a TVOD amount, adding one
request per such card. No rental amount or subscription marker is inferred
from `isAVOD: false` or a missing free offer.

Detail `count-season` requires an explicit season label such as `5 saisons`.
A leading four-digit year in the programme sublabel is exposed as `year`, not
as a season count (for example, `2013 · 2h07`).

Recommendations remain limited to the contextual "Si vous aimez…" rail. An
"Aucune recommandation disponible" slider does not expose recommendations,
and "Populaires cette semaine" is not used as a substitute.

The persisted `ProgramCover_CallToAction` query ID in the source YAML must track
TF1+ client changes. Player discovery does not bypass authentication, geographic
availability, subscription requirements, or DRM enforced during resolution.

Detail and season players also load their allowed territories from the public
`mediainfocombo` response's `media.geoList`, even when playback is denied. The
ordered list is exposed as `resolver.proxy.countries` and forwarded through the
existing frontend geo-routing contract. This adds one metadata request per
extracted video player; no local territory list is substituted.

TF1 replay and live negotiation install a mediainfo response classifier that
inspects the JSON body before accepting a localized proxy. TF1 reports a
geo-restriction with HTTP `200` and `delivery.code >= 400`, so the classifier
rejects that proxy for the destination and the localized search retries another
eligible candidate. HTTP `403` remains a rejection as well. The same classifier
keeps the previous status behavior for non-mediainfo requests. Body inspection
is requested only when the original or effective URL identifies mediainfo,
preserving protection across redirects. CDN responses are classified from their
status without waiting for a prefix; the Rquest collector preserves the skipped
inspection's bounded reception window before its ordinary body timeout. This
advances classification without shortening the time allowed for reception;
the full manifest must still be downloaded before the resolver returns. The
callback remains opted out of additional redirect-transport retention.

TF1 replay and live negotiation emit INFO diagnostics with the requested and
configured proxy countries, mediainfo HTTP status, delivery code, delivery
country, remote territory list, and the existing country-change retry decision.
Scrapyfy logs at DEBUG whether a proxy transport is configured when it forwards
non-empty country hints. These diagnostics do not include credentials, bearer
tokens, headers, or response bodies.

Gigya bootstrap transport failures produce a warning with the fixed endpoint,
elapsed milliseconds, and the underlying error chain. The public error remains
`Failed to bootstrap the TF1 Gigya web session.` No credentials, cookies,
tokens, or response bodies are added to this diagnostic. Routing, timeouts,
and retry behavior are unchanged.

## Configuration Reload

The administration reload action rebuilds the runtime for Stream, proxy sources
(`arachnea-proxies`), and IP-country sources (`arachnea-ip-countries`). Sources
enabled after startup are included even when every proxy source was initially
disabled. The public `/proxy` route resolves the current runtime for each request;
in-flight requests retain their original runtime. Once a replacement is built,
the shared chaser-cf Chrome instance is closed and its manager is released before
the replacement is published. Active browser operations can be interrupted;
the next browser operation initializes Chrome with the current configuration.
A build failure leaves Chrome untouched. A browser-reset failure rejects the
replacement and is reported as a reload error.

Proxy and IP-country providers own independent source snapshots rather than
borrowing the application's aggregator. A successful rebuild replaces the
in-memory inventory and its provider-refresh cooldown, while preserving the
typed persistent proxy cache. Proxy lists remain loaded on demand when a request
requires country-based routing; reloading does not eagerly collect all lists.

## Resolved Stream Chapters

Player resolvers can expose an optional ordered `chapters` list on
`ResolvedPlayerStream`. Each chapter uses playback seconds and serializes with
the following shape:

```json
{
  "start": 246,
  "end": 253,
  "type": "intro"
}
```

- `start` is the inclusive chapter start time in seconds.
- `end` is the exclusive chapter end time in seconds and must be greater than
  `start`, except for the M6 zero-valued outro marker described below.
- `type` identifies the chapter behavior. It is serialized from the Rust
  `type` field.
- `title` is optional. When omitted, the public frontend resolves a localized
  label from `type` when it knows that type.

Resolvers should omit invalid or incomplete ranges instead of returning
negative, non-finite, empty, or reversed intervals. When the source provides a
finite media duration, generated chapter ends should not exceed it. Resolvers
should return chapters ordered by `start`; overlapping ranges are permitted
only when they represent distinct source concepts that cannot be normalized
without losing information.

M6 replay also derives an `outro` from `clips[0].tc_ending_credits` (start)
and `clips[0].duration` (end), in seconds, even if the clip has no `chapters`
array. When `tc_ending_credits` is zero, both `start` and `end` are returned as
zero, regardless of the duration; this source-specific marker is an exception
to the nonempty-range rule. Missing or invalid credits metadata adds no outro.
When `tc_ending_credits` is positive and finite, regular chapters end no later
than that timestamp. Chapters starting at or after the credits, or otherwise
left with an empty interval, are omitted. A zero timestamp does not trim them.

### Frontend chapter types

The chapter contract accepts source-defined type strings, but the public
frontend currently gives the following types dedicated behavior:

| Type | Meaning | Dedicated skip button | Auto-skip preference |
| --- | --- | --- | --- |
| `chapter` | Generic named or unnamed content chapter | No | No |
| `previously` | Recap of previous events | Yes | Yes |
| `intro` | Opening or introduction | Yes | Yes |
| `coming_next` | Preview of the next episode or upcoming content | Yes | Yes |
| `outro` | Closing credits or end sequence | Yes | Yes |
| `ads` | Advertising period | Yes | Yes |

The non-advertising auto-skip preferences (`previously`, `intro`,
`coming_next`, and `outro`) are applied only while episode autoplay is enabled.
The `ads` preference is independent of episode autoplay. All auto-skip
preferences default to disabled.

### FranceTV marker mapping

FranceTV disables proxy destination TLS prevalidation for its resolver and license
requests and for generated manifest proxy URLs, including inherited HLS key URLs.
The final client's TLS certificate verification remains enabled.

Resolver, license and generated manifest requests share a proxy domain group for
`ftven.fr` and all its subdomains. Accepted proxies can supply defaults across that
group while remaining subject to country, health and destination eligibility.

The FranceTV resolver builds chapters from the K7 response's `video` object:

| K7 field | Chapter type | Start | End |
| --- | --- | --- | --- |
| `previously` | `previously` | `timecode` | `timecode + duration` |
| `skip_intro` | `intro` | `timecode` | `timecode + duration` |
| `coming_next` | `coming_next` | `timecode` | `timecode + duration` |
| `closing_credits` | `outro` | `timecode` | `timecode + duration`, or `video.duration` when the marker has no duration |

All FranceTV values are expressed in seconds. Calculated ends are bounded by
`video.duration` when that duration is finite and positive. Missing, `null`, or
invalid markers are ignored without preventing stream resolution.

FranceTV can report `coming_next` and `closing_credits` with the same start
time. In that case, the resolver keeps the next-content preview first and moves
the `outro` start to `coming_next.end`. If the adjusted start reaches or exceeds
the bounded outro end, the empty outro chapter is discarded. For example, a
2889-second video with `coming_next = { timecode: 2859, duration: 12 }` and
`closing_credits = { timecode: 2859 }` produces:

```json
[
  {
    "start": 2859,
    "end": 2871,
    "type": "coming_next"
  },
  {
    "start": 2871,
    "end": 2889,
    "type": "outro"
  }
]
```


## M6 default proxy domain group

M6 resolver HTTP clients supply the optional generic `proxy_domain_group`
containing `m6.fr`, `6play.fr`, `6cloud.fr` and `bedrock.tech`. Their subdomains may
try a proxy accepted by another member before ordinary hierarchical discovery,
when no exact eligible preference exists. This is a default candidate, subject to
country/capability checks, target exclusions and response classification. It does
not force a common IP or change the routing of the final returned stream URL.
The domain configuration belongs to the M6 resolver; the shared proxy crate has
no built-in source domains.


## Performance diagnostics build

The `performance-diagnostics` feature is disabled by default and forwards to
`arachnea-proxy`, `arachnea-http` and `arachnea-scrapyfy`. Normal builds retain
operational errors and all proxy validation, refresh, timeout and cancellation
behavior, without performance-only observers/counters or media body wrapping.

From the repository root on macOS, start normally with:

```sh
cd /Users/jdecker/Downloads/arachnea/server
RUST_LOG=info cargo run -p arachnea-stream --bin arachnea
```

To compile and enable detailed performance traces:

```sh
cd /Users/jdecker/Downloads/arachnea/server
RUST_LOG='info,arachnea_proxy=debug,arachnea_http=debug,arachnea_scrapyfy::scrapyfy::scraper_agregator=debug' cargo run -p arachnea-stream --bin arachnea --features performance-diagnostics
```

Routine proxy selections, probes, successful tunnels and recoverable attempts are
DEBUG. Terminal localized HTTP failures and degraded direct fallbacks remain WARN;
critical persistence/runtime failures remain visible. Cargo `--all-features`
includes the optional diagnostics, independently of the logging filter.

## Service configuration and administration

YAML `constants` holds configuration editable only in YAML; `parameters` now requires
`label` and a `regex` or `select` editor and supplies administrator-editable defaults.
Both sections resolve cross-references and actions before query conversion. Nonempty
JSON manifest parameter overrides are retired: migrate their effective values into YAML.
Optional root `metadata` maps service-specific tag names to string arrays.

Administrator overrides use one row per `(service_store_id, source_id, parameter_name)`
with a raw string `value` in `arachnea-services-parameters`, a table of
`data/arachnea-services.sqlite3` in Stream. Saving replaces a source’s complete row set
atomically; restoring defaults deletes that scope. The table is opened directly with
its current schema. Historical per-source JSON tables are incompatible and are not
converted, reset or deleted automatically.
The memory constructors provide an equivalent isolated store. Saving or restoring defaults
requires the existing runtime reload; cache configuration identities include saved values.
Admin logos and player resolvers use effective constants and parameters.

The admin UI supports configurable metadata filters, Options for editable sources,
and a cancellable Restore defaults action followed by Save. Stream initializes all video
language tags to `fr` and exposes tags through `service_stream_metadata`. Editable options
are dark-stream `base_url` and TF1 `country` (`fr`, `be`, `lu`, `ch`, including `fr-ch`).
See the English/French Scrapyfy and Stream specifications for schema, migration, API
operations and filter configuration.

## Browser executable

The `chaser-cf` Cloudflare solver can use a bundled Chrome executable instead
of relying only on `CHROME_BIN` or system Chrome detection. The Settings page
exposes the `chrome-executable` pattern, also accepted as
`--chrome-executable <pattern-or-absolute-path>`; a command-line value is pinned
and locks the administration field. The default pattern is:

```text
bin/chrome/{target}/{exe:chrome}
```

`{target}` expands to the current platform identifier (`windows-x86_64`,
`windows-arm64`, `linux-x86_64`, `linux-arm64`, `darwin-x86_64` or
`darwin-arm64`) and `{exe:chrome}` expands to `chrome` or `chrome.exe`. Relative
patterns resolve against the application resource root; absolute paths are used
unchanged. See `server/bin/README.md` for the expected directory layout.

A resolved file overrides `CHROME_BIN`; when it does not exist, the solver falls
back to `CHROME_BIN` and then to system Chrome detection. Changing the resolved
path rebuilds cached HTTP transports on their next use. A browser process that
already started keeps its previous executable until a runtime reload or application restart.

Normal desktop or server-tray exit closes the shared chaser-cf Chrome instance
before stopping the loopback proxy. Ctrl+C and Unix SIGTERM perform the same
cleanup before exiting with codes 130 and 143 respectively. Browser cleanup has
a five-second bound and prevents new solver browser launches during shutdown.
Forced process termination (such as SIGKILL) cannot run this cleanup.

## Administrator-managed proxy access

The settings page separates **Serveur Web - Arachnéa Stream** from **Arachnéa
Proxy**. Proxy access has its own activation switch, port, network mode and user
API keys. It is disabled by default: internal requests continue on an automatic
IPv4 loopback listener with an in-memory key generated at process startup.
Disabling user access ignores requested port/network values and rejects stored
user keys while retaining them for reactivation. An explicit `--proxy-server-port`
alone does not enable user access.

Example configuration (omit `proxy-api-keys` until creating keys in the admin):

```json
{
  "proxy-enabled": "true",
  "proxy-server-port": "18080",
  "proxy-network": "local"
}
```

CLI options with these names override file settings and lock their fields in the
admin. Enabled access requires a fixed nonzero port. Modes are `local` (loopback),
`private` (all IPv4 interfaces, filtered to local interface subnets) and `public`
(all IPv4 interfaces). The internal key is accepted only over loopback. The
restricted desktop settings popup keeps network and key management hidden;
backend proxy settings are nevertheless supported in desktop mode.

Create named API keys from the proxy block. Each contains 64 random bytes, encoded
as 86 unpadded Base64url characters. Copy the token when created: it is displayed
once. Only SHA-256 verifiers and metadata are stored in the JSON string option
`proxy-api-keys`; a lost token must be replaced. Tokens are never logged or placed
in CLI arguments. Use the token as the client proxy **password**, and an empty
username, `default`, or optional parameters such as `countries=BE,FR` as username.
No hardcoded authentication password is accepted, including `default:local`.
The internal routing username is reserved and cannot be used with a user key.

Settings apply live without changing the admin URL when only the proxy changes.
Port moves rebuild scraper transports and browser sessions on the new endpoint;
bind/build/persistence failures are reported and restoration of the old policy is
attempted. Retired listeners reject new user authentication and drain for at most
30 seconds. Key revocation and access restriction likewise bound existing user
tunnels to 30 seconds. A same-port loopback/all-interface change briefly replaces
the socket, closing its established connections. HTTP Basic does not encrypt the
client-to-proxy hop; use a separately secured transport for remote access. A
container deployment must publish the chosen proxy port explicitly.

## Administration ownership

Stream assembles Scrapyfy's `ScrapyfyAdminRuntimeAdapter` with the application
configuration path, encrypted source credentials, optional REST handle and its
`ReloadableStreamScraper` hooks. Scrapyfy owns generic configuration parsing,
CLI precedence, key creation/revocation, public metadata, JSON persistence, REST
report conversion and proxy transition rollback. The startup path calls
Scrapyfy's `scrapyfy::proxy_settings::configuration` directly.

The Stream hooks only choose service groups requiring an application rebuild,
apply scraper overrides to the current instance, expose the shared proxy runtime
and execute the generic proxy transition under Stream's reconstruction lock.
Concrete scraper/resolver construction, public route/DRM endpoint restoration and
instance publication remain in Stream. The path to config.json, the credential
encryption key and the default Stream namespace are still supplied by Stream.

For source compatibility, `admin_composition::StreamAdminRuntimeAdapter` aliases
`ScrapyfyAdminRuntimeAdapter<ReloadableStreamScraper>`;
`admin_composition::proxy_configuration`, `TypedServiceCredentialsStore` (including
its former module path), the public proxy option constants and
`STREAM_SERVICES_STORE_NAME` remain available through reexports. No configuration,
API-key, database-schema or encrypted-credential migration is necessary.

Catalogue cards use `media-type` for navigation: `collection` targets
`get_category`; `video` / `video/*`, including `video/live`, targets `get_entry`. Existing `audio/*` and `images/*` content temporarily
targets `get_entry` without dedicated format support. The frontend centralizes
these rules in `src/services/mediaRouting.ts`, including links, selections,
search, recommendations and banners. Unknown/conflicting explicit types are
non-openable; absent/empty types retain legacy entry navigation.
Collections carry a source and string-valued `request` parameters including
`query_url`; video cards, including live videos, carry a `link` for `get_entry`. Query `media_types` capabilities
are distinct from each output card's `media-type`. The dynamic Rust facade
transports these fields unchanged; extraction and response shaping remain
YAML-owned. Fawesome preserves films/series and genre/actor collections, accepting
both `name`/`url` and `title`/`feed` rail shapes; its search/recommendations remain
video-only. France TV shared collection anchors now include their category
requests in search/recommendations too. See the Stream FR/EN specifications.

Fawesome's shared player mapping explicitly drops resolver metadata for `drm=0`,
including inline season episodes, so those players use their direct HLS stream
instead of dispatching an unsupported resolver named `0`.

Catalogue live videos from home, category, section, search, recommendation and
banner responses use the ordinary video entry view and their `link` for `get_entry`.
Rumble retains `video/live`; Twitch now emits `video/live` instead of
`video/other/Live`. The Directs navigation entry still loads `list_lives` and
opens the dedicated live view through `get_live`. Only that list and restored
live routes create explicit live targets, using `request.channel` or the legacy
opaque `link`. Optional title, artwork, description and public URL survive reloads
in the existing v1 live route. Restored routes request `get_live` immediately even
if `list_lives` is pending, empty or fails; stale responses cannot overwrite a
newer route.
France TV classifies `is_live` videos per card, keeps collection/category/event
navigation in its rails, includes live and collection rails, and preserves card
order. Its static `get_live` emits the existing live resolver without a catalogue
request. Saved custom-home formats remain compatible. Actual authorized playback still depends on the provider.

Kick search uses the public `search.kick.com/api/v1/search/enriched` endpoint with
URL-encoded terms. It returns channel collections, live streams and category
collections, including available artwork and navigation targets. The provider
returns a finite result window without continuation metadata, so `have_more` is
false; clips and recordings are not part of this search response.
Kick entry details map the provider's `is_mature: true` flag to
`content-advisor: "18+"` for clips, recordings and live streams; false or absent
flags do not produce an advisory.
Kick category artwork is exposed through `img/poster` for catalogue cards.
Category cards are extracted only when `data` is an array of objects with category
names and slugs. Their routing constants also require the category slug, so
live/clip response containers cannot create collection cards with repeated scalars.
Thematic categories expose Livestreams and Clips navigation; Clips uses the
selected category's numeric ID.
Entry channel attribution includes a `get_category` request to the channel's
home, with Home/Videos/Clips navigation and recently streamed categories. Channel
homes defer their banner, stream-video list, clips and recent-category rails.
The banner plays the current live stream or a recent public recording when
offline. The video endpoint returns a finite list without a continuation cursor;
clips and live lists expose a YAML-built `next_url` containing the upstream
cursor and fixed filters. The generic section loader uses it for the next
`get_section` call, including the Popular clips rail on channel pages. Each
load fetches only the requested upstream page, without cursor traversal in Rust.
Sources without `next_url` keep numeric pagination. Recording cards have their own detail
and HLS playback targets. Its YAML resolver returns absolute upstream HLS URLs; the
`scraper-query` bridge applies media proxying afterwards. Banner and entry
player descriptors also enable child-manifest URL rewriting.

## Server accounts and profile persistence

`profiles::ProfileStores::open(application_path)` opens `data/profiles.sqlite3`.
The common and streaming repositories share one SQLite connection with typed
tables for accounts, session digests, profiles, preferences, onboarding, homes,
sections and bookmarks. `ProfileStores::memory()` creates the same layout in
memory. SQLite transactions cover both domains, including mixed preference saves,
first streaming initialization and account/profile deletion. Revision checks,
quota and uniqueness checks, session authorization and lifecycle guards still
apply. Startup checks profile references before exposing the API.


Accounts are created only in the independent administration UI (`admin/`, Users). Creation/reset accepts an administrator-chosen temporary password (4–128 Unicode scalar values). Creation defaults to requiring its replacement before any content access, but the administrator may clear that option at creation or later from the users table; administrator reset always requires replacement. Login names normalize to lowercase ASCII and must contain 3–64 letters/digits/dots/underscores/hyphens. Public credentials and sessions are separate from administrator and provider identities. Existing admin policy still permits loopback/desktop-admin access and requires administrator authentication for remote server clients. The login screen links to administration so the first public account can be created without a public session.

`accounts/login`, `accounts/session`, `accounts/change_password`, `accounts/logout` share REST/Tauri handlers. Browser mutations require POST JSON and a same-origin Origin/Referer matching Host. REST uses an HttpOnly SameSite=Lax cookie scoped to the configured API mount; HTTPS login uses Secure. Serve frontend and API on the same origin (or use the existing Vite same-origin proxy); direct cross-origin credentialed account calls are not supported. Behind a reverse proxy, preserve consistent Host and Origin/Referer and configure the application root. Authenticated requests validate the server session and persist a new 30-day idle deadline at most once per hour per session. The persisted deadline can be less than an hour earlier than 30 days after the last authenticated request. The front reads session state once per document load. The browser cookie has a 365-day Max-Age on issuance and eligible session-state reads. The server enforces the shorter idle deadline and revocation. Catalogue and media replies leave the cookie untouched. Session-state reads without Origin/Referer leave cookie attributes unchanged. Reset revokes all prior sessions; password replacement rotates the current secret and revokes the others. If a password-change response is lost before receiving the rotated cookie, sign in with the new password.

All scraper JSON and binary registrations are protected before callbacks/cache validation: catalogue/search/details/players/streams, the complete proxy subtree including range/manifest/segments/subtitles/images, DRM license forwarding and subtitle translation. Personal/authenticated replies cannot enter a public cache. Only login/session bootstrap assets and the separately authorized administration remain accessible initially. Already delivered bytes or direct provider URLs cannot be recalled.

Desktop secrets never reach JavaScript or browser storage. Core captures the real invoking webview for IPC/custom-protocol calls; remote documents cannot acquire the native account context and admin IPC requires the admin window. Native persistence uses macOS Keychain, Windows Credential Manager or Linux Secret Service (`secret-tool`, commonly supplied by `libsecret-tools`). An unavailable/locked vault produces an explicit memory-only session notice; no plaintext file fallback. Native events and browser BroadcastChannel invalidate session views; focus/visibility polling revalidates them. Interactive native tab, vault and platform packaging checks remain manual validation work.

Account deletion removes sessions, profiles and their personal data in one
transaction. After an uncertain write, clients refresh the relevant account or
profile state. An administrator password reset with a lost reply may require
explicit confirmation before submitting another reset.

Profile endpoints share authenticated REST/Tauri handlers. Creation enforces
Unicode-normalized account-local names and quota in the database transaction.
Profiles acquire streaming settings on first use. Mutations return their result
directly and use revisions for concurrent edits. Reload open browsers after
upgrading the server and its frontend bundles.

The authenticated `profiles/avatars` catalogue and `profiles/avatar/<id>` images use the active controller's API prefix. The manifest and PNGs under crate-owned `resources/avatars/` are checked and embedded at build time; runtime needs no avatar files. The catalogue offers four flat portraits (man, woman, boy and girl) in each of the seven frontend theme colors, four streaming icons (cinema clapperboard, popcorn, television and headphones), six animals (cat, dog, fox, panda, owl and rabbit), plus seven two-color neutral silhouettes in the frontend theme colors. The neutral `blue`, `green`, `purple` and fallback IDs are preserved for existing profiles. New images use at most four colors each; streaming and animal icons have no theme variants. Editable SVG originals and PNG export instructions are documented in [the avatar resources](resources/avatars/README.md). Avatar color is selected independently of the profile theme. IDs, paths, MIME signatures, missing files and fallback are checked; removed IDs remain persisted and consumers render the catalogue fallback. Recompile to change the catalogue. Keep server locale/theme keys, language aliases/limits and streaming defaults aligned with frontend catalogues.

Admin Settings stores `max_profiles_per_user` in `data/config.json` and defaults
to 3. Updates hold the administration configuration lock and become effective
after persistence. Lowering the limit below current usage keeps existing profiles
usable and blocks further creation. Invalid persisted quotas stop startup.

The personal streaming endpoints expose homes, sections and bookmarks and
require an initialized profile to write. New homes receive server UUIDs and
timestamps. Deleting a home clears the matching default in the same transaction.
Individual records and collections have separate revisions. The collection
table keeps deleted record versions so stale updates cannot target subsequently
recreated records.


Custom-home documents still use schema version 1. Entries of `bannerSources`
can be service IDs or category references. Category references accept an optional
`ancestorKeys` array of up to eight parent identities, ordered from the
service home. A section reference accepts an optional `category` owned by the
same service. Existing documents are compatible and require no data migration.

Clients coalesce progress per bookmark at ten-second intervals and attempt a
flush on pause, end, backgrounding and profile switching. If a write reply is
lost, the client reads the server record before sending queued progress. A
different server value requires a fresh edit against the confirmed state.
Unsent changes remain in memory, so abrupt shutdown or connection loss can lose
recent progress.

### Public preference lifecycle

The session/profile gates mount content only after the server validates the
account, selected profile, onboarding and streaming initialization. Last-profile
hints are scoped by account/server and grant no authorization. UI language and
theme start from defaults, then use confirmed common settings. Old local homes,
sections, bookmarks, language, theme and player preferences are ignored without
import or deletion. Volume/mute, navigation and resume hints remain on the device.

Settings use detached drafts with Save and Cancel. Save sends the changed
domains and their expected revisions in a single request. After an uncertain
response, the client reads the committed preferences. A different server state
leaves the draft available for review and explicit reapplication. Manual player
preferences use the same streaming revision checks. Editing track rules clears
persisted manual track choices.

### Profile backup and restore

Paths below are relative to the application data root printed at startup. Source
builds use `server/`; portable releases use the writable executable directory.
Packaged installations use the OS user-data directory (macOS
`~/Library/Application Support/hell-hibou.arachnea`, Linux
`$XDG_DATA_HOME/hell-hibou.arachnea` or `~/.local/share/hell-hibou.arachnea`,
Windows `%APPDATA%\hell-hibou.arachnea`). Container deployments use their persisted
`/app/data` volume. Prefer backing up the complete resolved `data/` directory.

The previous two-file format requires a fresh start. With the application
stopped, move `data/profiles.sqlite3` and any matching SQLite `-wal` or `-shm`
files out of the data directory before upgrading. Keep
`data/arachnea-stream-profiles.sqlite3` with the old backup if you want to retain
the option of starting an older release. Set up public accounts and profiles
again after the upgrade. The application recognizes the old common schema and
stops before writing to it.

| File | Contents |
| --- | --- |
| `data/profiles.sqlite3` | Accounts, sessions, profile settings and all streaming profile data |
| `data/config.json` | Server configuration and the account profile quota |

To back up, stop the application and copy the whole `data/` directory, including
any SQLite WAL and SHM sidecars. To restore, stop the destination and replace its
data directory with the saved one. Keep the application version with the backup.
After restoring, verify account listing, sign-in, profile selection and saved
preferences. A relocated desktop installation may require sign-in again because
the native vault is scoped separately from the database.

## Live TV guide

`list_lives` accepts paired integer `start`/`end` Unix seconds, spanning at most
seven days. Omitted bounds resolve the current UTC day before cache lookup.
All 14 existing live adapters expose non-null `programs` arrays. France TV merges
mobile channel identities with HTML guide blocks identified by their channel
heading, including programs without replay links. Channel slugs normalize
`lcp-public-senat` to `lcp` and `france-inter` to `radio-france`; playback UUIDs
remain unchanged. Explicit ISO start times and durations supply intervals and
artwork is extracted independently of replay links. Sport, Docs, Séries and La
chaîne des Maternelles logos are extracted from the page's SVG sprite as
standalone, percent-encoded SVG data URLs. The sprite URL is discovered from the
page rather than hardcoded. Optional sprite failures retain guide programs;
optional guide failures retain the mobile channels and their current broadcasts.
Only mobile channels with a name and playback identifier are returned. Coverage
follows the days published on the web page, without assumed date navigation.
M6/W9/6ter/Gulli use a bounded daily API. TF1 uses the web live guide for
TV, event, partner and digital channels, extracting the available current, next
and tonight slots. Duplicate slots are removed and the requested window is
applied; this is not a full daily or seven-day schedule. RTLplay reads the public
web TV guide for all six channels across the provider's published days, converts
ISO timestamps with explicit offsets and filters the requested window. The guide
request overrides the application User-Agent because the web endpoint rejects it.
RTLplay preserves its six declarative channels if optional enrichment fails or a
channel is absent from the guide. Antenne Réunion uses the same EPG API as its
channel guide subpages: one optional POST requests all channels from `start` for
the requested span rounded up to whole hours. Program channel IDs join the
existing playback IDs; UTC Unix seconds are deduplicated and filtered to the
exact window. An EPG failure preserves channels with empty program arrays and
diagnostics. ARTE exposes its configured service logo as the live channel logo
and retains all guide image resolution candidates. Unknown broadcast ends keep
a bounded 15-minute visual slot in the frontend; a thumbnail is hidden if that
slot cannot fit the artwork and text, while the program popup retains it.
ARTE reads the daily EMAC `TV_GUIDE` pages behind `/fr/guide/`, joins
programs to `LIVE`, and uses `availability.upcomingDate` as the scheduled UTC
start. Broadcast times identify occurrences so repeated airings of the same
program remain distinct. Ends are estimated as scheduled start plus the positive
integer `duration` in seconds, using the existing YAML `compute_items_field`
post-process. Missing, zero, negative or otherwise invalid durations leave ends
unknown. `durationLabel` is display-only, and replay availability bounds never
supply broadcast ends. Content durations can leave gaps or overlap the next
scheduled program, so these computed ends are estimates rather than guaranteed
broadcast boundaries. Daily requests include a one-day margin for ARTE's
broadcast days crossing midnight, then filter intervals intersecting the exact
window, including a previous-day program whose computed end falls inside it.
TV5MONDEplus enriches its four declared streams from the PSI guide behind
`/fr/guide-tv`: channel 6 maps to TV5MONDE FBS and 18 to TV5MONDE Info. Chefs
and Voyage retain empty guides because the provider currently returns no guide
for those FAST channels. Requests use UTC broadcast days with a one-day margin,
60 items per page and at most three pages per channel/day; exceeding that bound
fails optional enrichment instead of silently truncating it. Broadcast dates
identify occurrences, preserving repeated content. Ends use the guide's explicit
`HH:MM` duration, as its web client does; missing or invalid durations leave ends
unknown. Exact-window filtering and channel-preserving fallback still apply.
LN24 reads `/programme-tv/?jour=YYYY-MM-DD` for days covering the
requested window with a one-day margin. It uses each response's active date
because LN24 clamps unavailable dates, converts local times with
`Europe/Brussels`, and advances the calendar day for programs ending past
midnight. Normalization deduplicates overlapping pages and filters the exact
window; optional guide failures preserve the LN24 channel. RTBF and dated M6
FAST slots retain current programs. Uncovered
channels keep empty guides. mewatch live remains undelivered under its qualified video-403
fallback. Optional enrichment failures preserve channels with diagnostics;
playback continues to use `{source, channel}`.

The frontend displays channel programs with local dates and current-program
metadata. Stage 7 verifies compilation, 14 local Stream tests, existing Scrapyfy
configuration/enrichment/cache scenarios and frontend type/build/CSS checks.
Real REST and native Wry/macOS IPC were exercised with isolated stores and a
local MP4, including conditional replies, invalid windows, off-list routes and
preserved playback. The standalone validation page did not exercise the full
application sign-in gate or use personal credentials.

A December 8, 2026 aggregation returns 78 channels and 187 programs from the 14
adapters. France TV/M6/TF1 provider scenarios pass; RTLplay live operations pass
but search fails, ARTE live resolution fails and LN24 has no usable stream.
A real France 2 attempt returns live/stream descriptors but no decoded playing
frame within 65 seconds. Local MP4 playback and valid descriptors do not prove
provider video, DRM or geographic rights. Those qualifications, mewatch live and
Windows/Linux native UI remain explicit follow-ups. See the [live guide
specification](../../../docs/specifications/arachnea-stream-en.md#510-live-channels--list_lives-and-get_live)
and the [delivery evidence](../../../docs/dev-tracking/live-tv-guide-analysis.md#lot-7--valider-et-documenter-la-livraison-terminé-avec-réserves-fournisseurs).

### BitChute recommendations

BitChute entry details advertise four deferred recommendation subsections with
provider titles. Each link resolves through `get_recommendations`, independently
of entry loading. More from the channel uses its latest videos. Related and
Recent Uploads use the current video's category, and For You uses the news feed,
following BitChute's video-page requests. The current video is excluded.
Recent Uploads sorts each upstream batch by date and retains the original
category when paging. A full upstream page advertises continuation before the
current-video exclusion is applied.

### Odysee recommendations

Odysee video details expose independently loaded Related and More from the
channel subsections. Related keeps the public recsys request and fixed result
batch. More from the channel uses paged claim searches ordered by release time,
with 20 videos per page and the current claim excluded. Anonymous claims expose
Related only. Existing recsys links remain accepted by `get_recommendations`.
