# arachnea-scrapyfy

## Source organization and validation

Production code lives under `src/`; existing tests mirror the exact source paths under crate-root `tests/`. Shared helpers and feature-gated test methods live under `tests/support/`. Their existing public paths, including `scrapyfy::scraper_manager::tests::test_query`, remain available with `test-support`. Unit suites use explicit conditional `#[path]` declarations; `autotests = false` prevents accidental integration targets.

The unified executor in `scrapyfy/scraper/query_executor.rs` delegates fetching, extraction, entry sub-queries and merging to private modules. The aggregator separates source loading, manifest expansion, execution and feature-gated diagnostics. Query collections separate execution and parameter handling; HTML/JSON conversions and administration settings handlers have dedicated private modules. Public import paths remain available through reexports.

Private helpers borrow URL proxy policy, header-grouping configuration, fetch request/response settings and aggregation-pass options through named views. The fetch request owns only the HTTP method that was already moved into the request. Public APIs, YAML fields, parsing/preprocessing order, source selection, validators and cache interactions remain unchanged; these views introduce no new heap allocation or collection/string clones.

The HTTP facade delegates shared proxy routing to `scrapyfy/http_client/proxy.rs`
and lazy transport construction/versioned caching to `http_client/transport.rs`.
The node model delegates output type names and serde to
`scrapyfy/scraper_data_node/output_type.rs`, typed JSON rendering to `render.rs`,
and raw deserialization/conversion to `raw.rs`. These modules stay private;
existing public type paths, serialized values, routing and tracing targets are
preserved. Each Rust file stays within 1,000 lines.

`src/lib.rs` centralizes documented constants and relevant defaults for cache identities, administration, JavaScript, HTTP, concurrency and proxy providers. Values, feature gates, YAML contracts, cache-key encoding and retry policies are preserved. Mutable caches, routing hooks and registries remain with their owning implementations.

From `server/`, run `cargo test -p arachnea-scrapyfy` for the default configuration or `cargo test -p arachnea-scrapyfy --all-features` for all compiled features. Existing tests use temporary manifests, local persistence, checked-in service YAML and local proxy/HTTP fixtures. They do not validate live providers or native browser windows. The localized proxy command below also checks the SQLite-enabled configuration without requiring optional browser engines.


With `arachnea-proxy`, the crate also enables the proxy crate's
`controller-service` feature for the proxied-media URL helpers used by
`resolve_url`. Standalone builds do not require feature unification from the
application. The localized-proxy test suites run with:

```sh
cargo test --offline -p arachnea-scrapyfy --lib --features arachnea-proxy,sqlite-persistence
```

## Request-local destination TLS prevalidation

`http.proxy_prevalidate_destination_tls` is an optional boolean inherited from
collection to query to sub-query. An explicit `false` overrides an inherited
`true`; omission inherits and ultimately uses the proxy core's enabled default.
The HTTP builder sends the `prevalidate_destination_tls` proxy parameter through
the same transport mechanism as `countries` and rebuilds transports when this
policy changes.

For extracted URLs, both `resolve_url` and `resolve_url_from_parent` accept
`proxy_prevalidate_destination_tls` when `proxy: true`. They encode the
`Arachnea-Proxy-Prevalidate-Destination-TLS` routing header in the generated proxy
URL, consuming it locally when that URL is fetched and retaining it on redirects.
The explicit action option overrides a matching `proxy_headers` entry. The HTTP
fetch setting and the generated URL setting are independent:

```yaml
http:
  proxy_countries: [SG]
  proxy_prevalidate_destination_tls: false
# Within an entry's actions:
actions:
  - type: resolve_url
    proxy: true
    proxy_prevalidate_destination_tls: false
```

This controls only the proxy's extra destination TLS preflight and its security
suspension filter. It does not disable the final client's TLS checks or erase
recorded suspensions. URL option encoding requires the `arachnea-proxy` feature;
YAML parsing and validation are available without it.

## Source tables and node readers

`scrapyfy::source_enabled::memory_source_store()` creates an isolated typed
source-state table; `sqlite_source_store(&database)` opens that same schema on
an existing services database and is gated by `sqlite-persistence`. Both use
`SERVICES_STORE_NAME` (`arachnea-services`) and `SourceServiceRecord::schema()`.
Applications retain database paths and connection assembly; the SQLite helper
shares the supplied connection. Encryption keys, credentials encoding and legacy
store handling are unchanged. Both helpers return configuration/backend errors.

`ScraperDataNode` exposes explicit readers alongside its existing raw accessors:

- `trimmed_value()` reads only the first scalar; absent or blank returns `None`,
  even if a later scalar is nonblank.
- `trimmed_values()` keeps all nonblank trimmed direct scalars in order, including
  duplicates, and returns an empty vector if none remain.
- `first_child_value(name)` reads the first raw scalar of a direct child. Only a
  missing child enables fallback to that child's name in the first explicit item;
  a present child without values still shadows items. No trimming or path parsing.
- `trimmed_child_values()` maps direct child names to their first nonblank trimmed
  scalar, without searching later scalars, items or nested children.

These readers do not mutate nodes, change output types or alter JSON rendering.
Field names and video-specific validation remain owned by Stream.

## HTML document retrieval

`fetch_html_document(&client, url, &policy)` returns a `FetchedHtmlDocument`
containing the final response URL and decoded HTML. The caller supplies an
`HtmlFetchPolicy` with `max_html_bytes` and `max_js_redirects`. `None` disables
literal JavaScript redirect recognition; `Some(n)` explicitly follows at most
`n` hops. `Some(0)` recognizes a redirect but rejects a hop requiring another
fetch. This helper is available without Proxy or SQLite, and is not enabled
implicitly for ordinary scraper queries.

The supplied client's `ScraperHttpConfig::max_redirects` controls HTTP redirects
independently on each fetch. Every retrieved document must have a successful
status, `text/html` media type (parameters allowed), and an accepted body size.
The size check happens after HTTP response materialization, before the existing
HTTP text decoder: it does not bound downloads or allocations.

Literal recognition scans for `window.location.href` assignments without parsing
or executing JavaScript. Relative targets use the final response URL; only
HTTP(S) targets are followed. Self-assignments to that final URL are ignored.
Cycles compare exact requested URL strings, not all intermediate HTTP URLs, and
report the same error as exhausted JavaScript hops. General diagnostics now
refer to HTML documents under `arachnea_scrapyfy::scrapyfy::html_fetch`.

## Source defaults and IP-country refresh

`synchronize_service_defaults_async` registers missing source states through
`PersistenceSourceEnabled::register_defaults`, preserving existing activation
choices, credentials and other record fields. `synchronize_service_defaults`
provides the synchronous adapter on a dedicated thread and Tokio runtime, so it
can also be called from an existing Tokio runtime. Applications supply the typed
store and loaded source descriptors and decide when to synchronize.

With `arachnea-proxy`, `refresh_ip_country_store_from_inventory` collects literal
IP hosts from the aggregator's current in-memory inventory and delegates to
`refresh_ip_country_store`. It does not import SQLite records, discover proxies,
resolve hostnames or deduplicate the IP list. The configured file is replaced
with only the usable geolocation results, including `[]` for missing/empty
inventory or no usable results. Existing mappings are not merged and active
resolver maps are not reloaded. The default `data/ip-countries.json` is relative
to the process working directory. These historical semantics are preserved;
CLI bug fixes remain separate work.

HTTP proxy-country normalization delegates to `arachnea_core::country` and keeps
its permissive, sorted, deduplicated contract. It remains available without
`arachnea-proxy` or `sqlite-persistence`.

## Test-only source-check support

With `test-support`, `scrapyfy::scraper_manager::tests` retains the existing
`test_query` and `TestParams` imports and exposes `read_strict_yaml` and
`assertions::{Expectations, AssertionOutcome, AssertionReport}`. These helpers
have no Stream dependency. The strict YAML reader rejects duplicate/non-string
mapping keys, tags and scalar coercion; the target type supplies its schema.
`Expectations::validate` checks useful-data minima and field paths before
`evaluate` examines public JSON roots. Reports distinguish extraction/contract
failures, include invalid-item counts, paths and observed JSON kinds without
field values, and preserve shape errors even
when other branches contain enough data. `first_valid_string` discovers a
bounded input from valid upstream items without making requests.

The legacy `test_query` now rejects zero rows, blank-only extraction and results
containing only source identifiers. Explicit expectation files reject unknown
keys, duplicate queries/fields and required/optional conflicts. Optional fields
may occur on any subset of rows; new fields remain diagnostic. The existing
production-field fallback and `ignore_entry_not_mapped` compatibility remain
for remaining legacy callers; they never permit wholly empty useful data. Stream
scenarios now use the independent v1 loader and JSON assertions.
The repository no longer contains `server/data-test/` files or callers of the
legacy `test_query` helper. Its optional external expectation-file lookup remains
available for compatibility; Stream uses only its crate-owned v1 fixtures.
See [the service-test YAML guide](../../../docs/specifications/arachnea-stream-source-checks-en.md)
for the independent source-check format, which is separate from production YAML.

## Rust API contracts

### Proxy configuration migration (Unreleased)

Direct Rust construction of the reexported in-process proxy variant now uses
`HttpProxyConfig::Arachnea(Box::new(core))`. The HTTP builder's `proxy_core(core)`
argument is unchanged. Constructing or cloning this variant allocates one box;
cloning still clones the contained core with its existing shared handles and
copied scalar settings. This also applies when Scrapyfy clones HTTP configuration
for derived clients. Owned-core consumers clone `core.as_ref()` at the existing
clone points without allocating an intermediate box. YAML proxy fields, query
behavior, routing and loopback lifecycle are unchanged. See the HTTP README for
owned and borrowed pattern-match migration guidance.

### Execution method migration (Unreleased)

Two public execution methods now take borrowed parameter structures, exported
from both `arachnea_scrapyfy` and `arachnea_scrapyfy::scrapyfy`. External Rust
callers must migrate; the old long signatures are removed.

| Method | New arguments, in order, after `self` |
| --- | --- |
| `ScraperAction::apply_with_dynamic_variables` | `selected`, `texts`, `params`, `ActionResponse`, `dynamic_variables` |
| `ScraperAgregator::execute_query_async` | `context`, `query_parameters`, `group_name`, `query_name`, `params`, `ScraperAggregationOptions` |

Move the action's old response arguments into
`ActionResponse { request_url, response_body, response_json }`. Keep the same
optional response values and dynamic-variable store. The legacy `apply` method
retains its signature and fallback behavior. The fallible method still reports
duplicate-variable and extraction errors without rolling back earlier inserts.

Move the aggregator's last six arguments into
`ScraperAggregationOptions { source_params, scrapper_list,
query_media_type_filter, fields_filters, source_field_name, operation }`.
Keep all supplied values, including `None`, unchanged; these structures add no
defaults or validation. Vector and map references remain borrowed as before.
The owned `QueryParameters` argument stays separate.

These structures add no heap allocation or cloning. Source order, result shaping,
cache modes, ETags, conditional responses and error correlation remain unchanged.
YAML fields, serialized actions and HTTP/frontend contracts are unchanged.

### Constructor migration (Unreleased)

Direct Rust constructor calls now use three public parameter types, available
from both `arachnea_scrapyfy` and `arachnea_scrapyfy::scrapyfy`. This is a Rust
source API change; YAML, HTTP/frontend contracts and serialized formats remain
unchanged. Update calls as follows:

| Constructor | New arguments, in order |
| --- | --- |
| `JsonScraperQuery::try_new` | `QueryEndpoint`, `JsonQueryConcurrency`, `filters`, `row_pointer`, `scraper_entries`, `sub_queries` |
| `TextScraperQuery::try_new` | `QueryEndpoint`, `row_delimiter`, `field_delimiter`, `result_item_field`, `scraper_entries` |
| `ScraperQueryCollection::new` | `CollectionMetadata`, `parameters`, `proxy_insecure_tls_hosts`, `parameter_defaults`, `queries` |

Move the old `name`, `base_url`, `media_types` and `query_url` arguments into
`QueryEndpoint { name, base_url, media_types, query_url }`. The three strings stay
borrowed until construction copies them at the existing points; `media_types`
still moves into the query. Move the old sibling/context/fetch limits into
`JsonQueryConcurrency { sibling_sub_query_concurrency,
sub_query_context_concurrency, sub_query_fetch_concurrency }`. Supply the same
explicit limits; zero still fails, after row-pointer validation. These parameter
types introduce no new defaults or normalization.

For a collection, move `name`, `title`, `logo` and `description` into
`CollectionMetadata { name, title, logo, description }`. The strings remain
borrowed inputs and the existing multilingual map moves into the collection.
Query insertion order and all other constructor statements are preserved;
no additional string/collection clone or heap allocation is introduced.
The existing seven-argument `JsonScraperQuery::new` convenience API is unchanged;
its internal delegation still uses the same 4/4/8 concurrency defaults.

Proxy replacement configuration calls also migrate from `ReplaceAll::new` to
`ReplaceAll::config` with identical arguments and return values; see the Proxy
README. `ReplaceAll::ordered` is unchanged. The old long signatures and factory
name are removed, so external direct callers must migrate.

`ScraperAgregator::default()` delegates to `ScraperAgregator::new()`. It performs the same empty-aggregator construction, independent in-memory-store setup and feature-gated proxy initialization. Existing callers of `new()` retain their behavior and cost.

`HttpClient::new` keeps its base-URL argument for compatibility and does not use it. Derived clients share routing, local-country and session-store handles. Cookie isolation creates a separate cookie cache; it does not create separate routing configuration. Ordinary textual HTTP requests attach a body only for POST; an omitted POST body uses the URL query string. Binary request helpers attach any supplied body independently of the method. Browser-page fetches use their own request-body and token configuration.

Source-scoped controller parameters omit JSON nulls, preserve strings and convert numbers, booleans, arrays and objects into their JSON text. Later entries for the same source overwrite matching parameter names. Server-cache reads and writes are best-effort and degrade to misses or skipped writes, while explicitly requesting the underlying cache handle can return an initialization error. Source-record batch writes inherit transactional guarantees from their typed-store backend.

Text-entry collection loading currently traverses nested entries without rewriting or validating their action placeholders. Those placeholders resolve when actions execute; common query settings retain their load-time collection resolution. The collection parameter argument on the entry traversal is reserved for that shared interface.

## Direct fallback diagnostics

The generic proxy defaults to returning an error when no country proxy is available.
Applications may opt into direct fallback on the injected proxy core with
`with_fallback_direct(true)`. Each source execution collects non-fatal fallback
errors and returns them in the existing `errors` envelope alongside any successfully
extracted `data`, including for `get_entry`. Concurrent sources have separate
collectors. Responses with errors do not expose a client ETag or short-circuit as
HTTP 304, so clients receive the diagnostic even when remote content is unchanged.
No scraper YAML configuration is added by this policy.

## Proxy response policies

With `arachnea-proxy`, YAML `http.proxy_response_classifier` selects a shared
known policy: `{ type: default }`, `{ type: http403 }`, or
`{ type: statuses, rejected_statuses: [403], accepted_statuses: [200, 206], cooldown_seconds: 86400 }`.
The optional policy inherits from the parent unless explicitly overridden.
An injected `HttpClient::with_proxy_response_classifier(ProxyResponsePolicy)`
takes precedence and is retained by configured/isolated-cookie clients. Otherwise
the explicit known policy replaces (does not combine with) the legacy
`proxy_rejection_statuses` list. Status lists and cooldowns are validated when
constructing the transport. Default acceptance is 2xx only; unconfigured 4xx,
5xx and redirects are inconclusive, without an automatic exclusion or new
preference. A 403 rejection remains opt-in, including FranceTV and TF1.

Scrapyfy applies the early Rquest decision to the exact response token, rather
than reclassifying a transformed/materialized body. A custom policy can inspect
a non-destructive prefix up to 64 KiB within three seconds and the remaining
search time. Unsupported engines return an explicit unsupported-operation error
inside correlated localized searches and do not update preferences or exclusions
by inference. The HTTP facade owns safe retries within the common budget.

## Durable localized proxy histories

The application can inject inventory/failure and preference repositories through
`ScraperAgregator::set_proxy_repositories()` before `ensure_proxy_core()`.
Provider snapshots share those repositories, including their commit coordination.
Compatibility constructors use memory-only repositories. Accepted histories are
restored before provider discovery and retain three endpoints per scheme/host/port;
the current country set filters eligibility without deleting other associations.
Destination exclusions survive technical successes and provider refreshes.
Storage failures do not replay a successful business request. Allowed countries
are normalized, deduplicated and sorted for stable request identities. Their order
has no routing priority. The inventory ranks all allowed countries together after
importing their persistent caches, preferring fresh validated capabilities before
revalidation or unknown candidates for both HTTP and HTTPS. Provider requests
also use canonical country sets. Country loads run with concurrency two and are single-flight per country.
Discovery sources publish batches in completion order, independently of ordinary
scraper aggregation, which keeps configuration ordering and its cache contract.
Cache exhaustion, 10 seconds of exploration or eight unsuccessful validations
start discovery without cancelling cache exploration. Country scheduling uses
eligible cache contents and last refresh; observed transport failures preserve a
10-second refresh floor (normal cooldown: 120 seconds).

Already localized rows are published immediately. Unknown countries are resolved
for at most 20 distinct IPs per country load, sharing four concurrent geo lookups
and subscriber-owned per-IP work. Positive/negative results are cached for 15
minutes/60 seconds in a bounded 1,024-entry runtime cache. Endpoint/declaration
deduplication precedes geo work; unresolved countries are never guessed. Dropping
the last load subscriber cancels pending sources and geo work. Probe methods,
response policies and target-scoped suspicion are configured through the injected
`ProxyProbe` (see the proxy crate README); they never suspend a country.

## Geo-proxy request timeout

Localized calls scope one `ProxySearchContext` before waiting for the shared HTTP
client. The target is 120 seconds through accepted response classification, with
15 additional seconds only for an already engaged business attempt. Probes,
loads, redirects and rotations share counters: 64 TCP precheck reservations,
32 full-validation reservations and eight distinct business endpoints. Queued
cancelled work conservatively consumes its reservation. Per-search/shared
concurrency is 8/16 TCP, 2/4 validations and 2/2 country loads.

The HTTP facade owns retries, so Scrapyfy does not create another retry loop or
add 120 seconds to each attempt. GET/HEAD may retry relevant transport failures
or configured rejections; modifying requests require proven absence of sending,
or explicit `http.proxy_retry_replayable: true` and a reproducible body. The
optional boolean inherits normally; `false` overrides a parent's authorization.
Inconclusive responses and errors collecting an already received body do not
rotate. After accepted classification, the ordinary 25-second body transfer
timeout applies separately. Ordinary requests retain their 25-second timeout.
The search is per logical HTTP call, not an entire multi-query resolver sequence.

Derived clients share a bounded pool of idle Rquest transports as well as the
application loopback listener, while their mutable routing handles remain independent.
Each call selects its route again and exclusively rebinds any compatible idle
transport to the current token and deadline before reuse. Up to two idle transports
per route and 32 transports globally are retained; entries idle for 60 seconds are rejected on access. Only complete,
accepted attempts or explicitly permitted followed redirects return to the pool. Connection reuse depends on server keep-alive;
closed connections reconnect under the current request's context. Cookies and
HTTP responses are not shared by this transport pool. Browser or
custom engines lacking correlated early observation reject this search mode;
explicit browser-page APIs remain separate from the correlated HTTP contract.

`arachnea-scrapyfy` contains the generic scraping engine used by Arachnea.

## Proxy Provider Lifetime

With `performance-diagnostics` and DEBUG enabled, each polled provider source
query logs its source identifier, query name, optional
requested country, elapsed time, output row count and termination outcome
(`completed`, `failed` or `cancelled`). Parameters, URLs, response bodies and
credentials are not added to these diagnostics. A completed source query is
separate from downstream country filtering, geolocation, inventory merge and
business acceptance. Other sources and already published batches remain available
after a source failure; the refresh-attempt cooldown is unchanged.

Proxy and IP-country data providers own independent runtime snapshots sharing the
immutable service inventory and capturing effective activation settings. They do not borrow the application
aggregator, so replacing it cannot invalidate an in-flight provider request.
Provider runtimes share persistence and local-country state, but use a separate
system-proxy handle to avoid an ownership cycle with the dynamic proxy core.
These independent routing handles share the application loopback runtime, so
provider bootstrap does not open another listening port.
Applications must publish a newly built core on reload to apply changed sources;
proxy lists are still loaded lazily for country-based requests.

## Responsibilities

- Define scraper query models for HTML and JSON sources.
- Execute configured queries through the shared HTTP client.
- Apply scraper actions and post-processors.
- Load and aggregate query collections from source configuration files.

## Notes

Keep source-specific response shaping in YAML actions or generic post-processors whenever possible. Service-specific Rust should remain limited to behavior that cannot be expressed generically.

### Dynamic proxy response attribution

HTTP response acceptance and configured status rejection use the request-owned
selection from `ArachneaResponse`, not the most recent connection for a destination.
Redirects attribute the final response only to its own origin. Uncorrelated browser
responses do not update dynamic proxy preferences or exclusions. Transport errors
after response headers preserve the proxy and do not trigger transport rotation.
Legacy rejection-status configuration now adapts to the shared classifier above;
safe sequential retries use the shared deadline and replay policy described above.

## Administration HTTP settings

The administration form hides each HTTP server setting (`--server-port`,
`--network`, `--entrypoint-root`) supplied on the command line and omits it
from save requests. The `update-settings` operation also ignores these pinned
fields from any client, preserving their existing persisted values. Each option
is handled independently; unpinned settings remain editable and persist normally.

## Scraper runtime settings

The `settings` administration response exposes the effective current country,
cache sizing and browser executable pattern together with their
CLI/configuration/default source. `update-settings` accepts partial
`current_country`, `cache_max_disk_bytes`, `cache_max_memory_bytes`,
`cache_block_size_bytes` and `chrome_executable` fields; an empty string (or a
zero cache size) clears the persisted override, and command-line-pinned values
cannot be changed. The browser executable default is
`bin/chrome/{target}/{exe:chrome}`, persisted under the `chrome-executable`
additional option and resolved against Core's application resource root. A
missing file falls back to `CHROME_BIN` and system Chrome detection. Changing the
resolved path invalidates cached HTTP transports on their next use, including
when clearing the override. An already initialized process-wide browser keeps
its executable until the application resets the shared browser or restarts.

## Shared application proxy server

With `arachnea-proxy`, application options include `--proxy-enabled true|false`,
`--proxy-server-port <port>` and `--proxy-network local|private|public`.
The same names without leading dashes are accepted in `data/config.json`.
Explicit CLI values take precedence and cannot be edited from administration.
User access is **disabled by default**: the internal listener still starts on
127.0.0.1 with an automatic port and accepts only its ephemeral internal key.
A CLI port alone no longer enables external use or fixes the internal-only port.
Enabling user access requires a nonzero fixed port; zero remains valid only while
disabled. Settings and user keys are retained across disable/re-enable cycles.

Create a shared `LoopbackProxyRuntime` before building the aggregator, then inject
it through `SharedProxyConfigHandle::with_runtime` and
`ScraperAgregator::new_with_typed_stores_and_proxy_handle`. Publish the default
route with `start_proxy_server`. Scrapyfy owns configuration resolution and
user-key persistence through `scrapyfy::proxy_settings::configuration` and the
reusable administration adapter. The executable injects the shared runtime and
its concrete reconstruction hooks; the proxy crate receives resolved policies
and verifiers. `admin::proxy::apply_proxy_runtime` coordinates live application,
transport reconstruction and policy rollback under the application's rebuild
lock. Rebuilt aggregators share the runtime and publish their default route only
after successful construction.
Internal HTTP/SOCKS5 credentials use a routing-lease username and the process key
as password. Tauri/Wry macOS 14+ uses authenticated SOCKS5 on the same port;
other clients use HTTP/CONNECT. See the HTTP crate README for platform constraints.

The `settings` response includes a nullable `proxy` object with requested values,
CLI/configuration/default sources, effective listener state, the last application
error and public key metadata. `update-settings` accepts a nested `proxy` object
with optional `enabled`, `server_port`, and `network_mode`; it never replaces the
key list. Applications normally use `ScrapyfyAdminRuntimeAdapter` and implement
only `AdminApplicationRuntime` hooks for their concrete facade; custom
`AdminRuntimeAdapter` implementations remain supported. Settings/password/key
writes share a mutation lock.

`create-proxy-key` accepts `{ "label": "Browser" }` and returns public metadata
plus a token exactly once. `delete-proxy-key` accepts `{ "id": "..." }`.
Both require the usual administration authorization and POST/origin checks.
Usable tokens are never returned by `settings`. The Scrapyfy adapter stores only SHA-256
verifiers, labels, identifiers and Unix creation timestamps as a JSON-encoded
string under `proxy-api-keys`; this preserves Core's scalar configuration format.
That verifier option is configuration-only, never a CLI secret argument.

External clients use the API token as **password** and an empty username,
`default`, or optional routing parameters such as `countries=BE,FR` as username.
Without a valid token, even explicit parameter headers receive a 407 challenge.
Legacy `default:local` access is removed. User tokens are rejected while disabled;
the internal token is never accepted from remote peers. Keys contain 64 random
bytes encoded as 86 unpadded Base64url characters. Revocation and access restriction
allow existing user tunnels at most 30 seconds to drain.

Only IPv4 is listened on. The private mode uses the same local interface subnet
filter as the Web server. HTTP Basic does not protect tokens from network
observation; secure the remote client-to-proxy hop separately. Container network
modes and published ports must be configured explicitly. HTTPS tunnels remain
opaque, so their origin response statuses cannot drive scraper classification.

### Optional proxy domain groups

`http.proxy_domain_group` is an optional list of domain names whose accepted
proxies can supply defaults to each other, including their subdomains:

```yaml
http:
  proxy_countries: ["FR"]
  proxy_domain_group: ["m6.fr", "6play.fr", "6cloud.fr", "bedrock.tech"]
```

The list is passed through the generic proxy parameters. An empty child list
inherits its parent, as with `proxy_countries`; a nonempty child replaces it.
It affects proxy selection only for group members. Exact accepted preferences,
explicit affinity, allowed countries, target exclusions and content callbacks
remain effective. The list does not force proxy use for returned media URLs or
share cookies, tokens or connections between hosts. Without a dynamic proxy route
it has no routing effect.


## Optional performance diagnostics

`performance-diagnostics` is disabled by default and forwards to HTTP and to an
already enabled optional proxy dependency. Provider source-query observers are
compiled only with both proxy support and this feature. Disabling it removes
their timing/outcome state; progressive publication, failure handling and
cancellation continue unchanged. Country-hint forwarding is logged at DEBUG.
The Stream application's feature enables all relevant diagnostics together;
setting `RUST_LOG` alone does not compile them back in.

## Service configuration and administration

Bundled YAML files declare `service_types: [<group>]`. Raw and runtime collections
retain this optional list, including during serialization; a missing field remains
valid for legacy YAML and programmatic constructors. Explicit empty lists, blank
names, duplicates and `null` are rejected. Group names remain generic strings.
`ScraperQueryCollection::service_types()` exposes the declaration when present.

`server/services/services.json` imports the five group manifests and expands to 53
distinct YAML files and 54 group registrations (YouTube belongs to catalogue and
hosters, enabled by default in both). `ServiceInventoryConfig::bundled` declares that composition;
`ServiceInventory::discover` reads, hashes and parses each canonical file once per
generation. Explicit types select registrations; configured manifest branches supply
the fallback for legacy YAML. Repeated identical registrations merge, while conflicting
activation defaults and overlapping IDs from different files retain both paths in diagnostics.
Unknown composition groups and duplicate query names in multitype definitions are rejected.

`add_service_inventory_group` loads only the requested supported group. Declarations
are shared through `Arc<ServiceDefinition>`; `ScraperQueryService::services` now holds
`Vec<Arc<ScraperQueryCollection>>`, reusing compilation when file, effective parameters
and runtime context match. Group-specific overrides still compile separately. Cache and
persistence keys retain their group namespace. Activation defaults synchronize from
valid groups without replacing persisted choices.

Administration listings and source lookups share fresh discovery across their group
views, keeping disabled services and per-file diagnostics. `reload_all` shares one
discovery generation per configuration across validation and reconstruction, caching
root failures too. Adapters declare `shared_reload_scope` and implement
`rebuild_validated_groups` for atomic publication of a shared runtime; legacy independent
adapters keep their single-group hook. All validations precede reconstruction, each
runtime rebuilds once, and any failed batch keeps its previous generation. Reload
requests are serialized. `ValidatedReloadGroup::inventory` must be reused by the builder
rather than rereading files. Translation metadata uses the registered
inventory. Provider snapshots use the same definitions without rereading manifests,
but compile against separate system-proxy handles. Standalone providers discover the
same bundled root and register only the groups they need.

Stream's existing manifest override replaces only its catalogue branch. A custom root
uses `StreamScraperBuildOptions::with_service_inventory_config`; group branch mappings
also configure legacy fallbacks and replacements. A replacement targeting an unimported
branch is an error. Tauri's directory resource mapping still includes the root at
`services/services.json`. Legacy single-group loaders remain available and project explicit
types onto their requested group. The generic file-reader callback adapters retain their
reader signatures; standard YAML loaders consume the inventory's already-read bytes.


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

`query_collection_parameters` now returns an owned vector containing resolved constants
and editable parameters, rather than a borrowed slice of raw definitions. Player resolvers
therefore receive the same action-processed values used by the queries.

## Reusable administration composition

`admin::ScrapyfyAdminRuntimeAdapter<A>` implements the existing
`AdminRuntimeAdapter` contract using an `AdminApplicationRuntime` supplied by the
executable. Scrapyfy owns configuration persistence, REST report adaptation,
source credentials, proxy settings/key management and rollback policy. Application
hooks only select affected groups, rebuild the concrete scraper facade, apply
scraper settings and expose the shared proxy runtime. For proxy transitions they
hold their rebuild lock while delegating to `admin::proxy::apply_proxy_runtime`
with a concrete rebuild callback. They must not reacquire that lock in the callback.

`admin::configuration::AdminConfigurationStore` receives the loaded options and
an explicit destination path. Its `shared()` handle feeds Core's
`rest_settings_source`, so administration and Web hot application read the same
configuration. Saves preserve unknown additional options and publish memory state
only after successful persistence. Executables still choose the destination and
assemble the underlying SQLite/memory stores. No application crate dependency or
application-specific filesystem path is introduced in Scrapyfy.

`TypedServiceCredentialsStore` is owned by Scrapyfy alongside `SourceServiceRecord`.
It accepts any `TypedEntityStore<SourceServiceRecord>`, an injected encryption key
and a default source-group namespace; SQLite is not required. Login/password
remain independently AES-256-GCM encrypted in the existing source record fields.
`SERVICES_STORE_NAME` centralizes the unchanged `arachnea-services` namespace.
The Stream crate retains its historical adapter, credentials and constant imports
as aliases/reexports. Configuration/credential formats and admin API routes are
unchanged. Proxy implementation modules remain gated by `arachnea-proxy`; the
base admin DTOs, configuration component and typed credentials store compile
without that feature.

## Offline request body measurement

`ScraperQueryCollection::measure_query_body` and
`ScraperAgregator::measure_query_body_on_source` return a root POST body byte
count without sending a request. They merge collection defaults, runtime values
and query mappings, then reuse execution's URL and body action resolvers. Only
one root URL is accepted. Static queries and non-POST requests are rejected;
credentials and bodies remain internal. Translation selection uses this API
instead of estimating a provider payload from intermediate block JSON.


The loaded source exposes both the raw YAML-file hash and the effective
configuration identity. Existing Scrapyfy conditional fragments continue using
the effective identity, including editable overrides; callers can separately
request the file-only hash when their contract requires it.

## JavaScript actions

`exec_js` uses `quickjs-jit` and `quickjs-jit-runtime` 0.14.2 with a native
compiler attached to a fresh synchronous VM per action. The existing action
pipeline remains synchronous; two CPU workers and a bounded queue limit concurrent
VM execution. `timeout_ms` is now a wall-clock budget for the complete action,
with separate bounded queue residence, rather than Boa's former loop budget.
Returned JavaScript promises are awaited; native asynchronous APIs and
`quickjs-jit-stdlib` crypto are deferred. Byse keeps its JavaScript crypto helpers.
See the [English YAML contract](../../../docs/specifications/arachnea-scrapyfy-en.md#exec_js)
for resource limits, error behavior and the preserved source/output formats.

## UTC dates and entry nullability

Use the existing `get_date` action with `format: unix_timestamp` and `timezone: GMT` to produce Unix seconds from offset-bearing timestamps or GMT dates. For offset-free provider dates in another timezone, supply their IANA source zone; the result remains UTC seconds. Existing textual date formats retain their behavior when `timezone` is omitted. Frontend display owns conversion to user-local time. See the [complete action reference](../../../docs/specifications/arachnea-scrapyfy-en.md#get_date).

Declare `nullable: false` directly on a YAML entry beside its `name` and `type` to retain an empty array as `[]`; entries remain nullable by default. These settings require no query-level execution block or parameter mappings.

Optional sub-queries (`optional: true`) retain primary results on failure and expose contextual diagnostics, with an eight-second shared budget, two concurrent optional HTTP requests and a 10000-slot result limit. Enriched queries validate their final rendered result; degraded results have no validator and invalidate prior cache data. Entry `nullable: false` constraints also apply after post-processing. Generic `extract_json` preprocessing and `join_items` / `normalize_intervals` post-processors support embedded guide data. See the [specification](../../../docs/specifications/arachnea-scrapyfy-en.md) for parameters and limits.
