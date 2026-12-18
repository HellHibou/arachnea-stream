# arachnea-scrapyfy YAML format specification

This is the common reference for writing service YAML. Read it together with the
specification for the service group you are creating:

| Responsibility | Specification |
|---|---|
| Streaming catalogues, navigation and player descriptors | [arachnea-stream](arachnea-stream-en.md) |
| External video host recognition and stream extraction | [arachnea-stream-hoster](arachnea-stream-hoster-en.md) |
| Proxy-list providers | [arachnea-proxies](arachnea-proxies-en.md) |
| IP and outbound-country providers | [arachnea-ip-countries](arachnea-ip-countries-en.md) |
| Stream source-check contracts | [Source checks](arachnea-stream-source-checks-en.md) |

The common and group specifications form the authoring reference. No source-code
lookup is required. YAML identifiers and field names are case-sensitive. Copy
field names exactly, including historical spellings such as `get_attribut` and
`origine`. Examples containing `...` or alternatives separated by `|` are syntax
sketches, not complete files. Complete examples are identified explicitly.

## Select an extraction strategy

Inspect the target URLs and representative responses before writing extraction
rules. Identify which requests provide the required content and which links or
identifiers connect navigation steps. Prefer a stable JSON API or embedded data
over positional CSS selectors when both expose the same required information.

| Observed content | YAML strategy |
|---|---|
| Fixed metadata or recognition based on an input string | `scraper_type: static` |
| JSON returned by an endpoint | `scraper_type: json` with a matching `row_pointer` |
| HTML containing Next.js `__NEXT_DATA__` | `scraper_type: json` with `extract_next_data: true` |
| Content exposed by HTML elements or attributes | `scraper_type: html` with CSS selectors and actions |
| Delimited plain-text records | `scraper_type: text` with row and optional field delimiters |
| Additional data behind links or follow-up endpoints | A documented HTML/JSON sub-query at a supported location |

Implement the capabilities actually requested and supported by the source's
responses. `search` and `get_entry` are catalogue operations, not a baseline for
hoster, proxy or IP-country services. Use the selected group's operation names,
runtime inputs and output contract.

Before concluding that YAML cannot express a source, check request headers,
GET/POST and body construction in section 5, extraction types in sections 6–9,
browser execution in section 10, actions in section 11 and post-processing in
section 12. Authentication or an anti-bot challenge alone does not establish
that a new primitive is needed. Declaring `credentials` describes the account
requirement; it does not implement a login flow. Browser execution depends on
the documented runtime support and configuration; it does not guarantee access
to every protected source. Identify the precise missing operation when the
existing capabilities cannot express the observed flow.

Specifications describe service-independent contracts. Examples use fictional
identifiers and domains; adapt request details and selectors to the target
response. Keep provider-specific endpoints, authentication flows and extraction
recipes in the service YAML or dedicated development notes, not in specifications.

## Authoring procedure

1. Select the service group and read its input/output contract.
2. Choose a unique collection `id` within that group. The file name may differ
   from the ID; callers use the ID. Choose unique query names within the file.
3. Declare string parameters in dependency order. Put shared blocks under
   `shared` and reuse them with YAML anchors and aliases. `shared` is only a YAML
   reuse convention; it is not an executable query or an output field.
4. Choose `static`, `html`, `json` or `text` for each query. Define the required
   fields listed below; do not copy options from another scraper type blindly.
5. Extract one representative response. Use `type: object[]` for repeated objects
   and `type: string[]` for repeated scalar values. Set `select: first` explicitly
   for a scalar when several elements can match.
6. Apply actions in order, then sub-queries and post-processors as needed. Check
   the resulting JSON against the group contract, including empty results.
7. Register the file in `services.json`; loading an unregistered file does not
   make it available. Keep activation intentional.
8. Validate loading and run relevant existing checks. For stream source checks,
   follow the dedicated specification. Successful loading alone does not prove
   that a remote API, selector or playable URL still works.

## Validate a service

Check the following levels separately and report which ones were actually run:

| Level | What it establishes | What it does not establish |
|---|---|---|
| YAML loading and semantic conversion | The configuration is accepted by the loader | That every key has an effect, or remote data is extractable |
| Manifest registration and activation | Paths, collection IDs, overrides and intended activation select the service | Remote availability |
| Extracted JSON contract | Output fields, types and cardinalities match the operation | Complete navigation or playable media |
| Static metadata execution, when present | The metadata query executes and returns its expected payload | Live catalogue, hoster or provider behavior |
| Live operation execution | The observed request and extraction work for the checked input | Other inputs, later pages or playback unless checked |
| Playback, for video services | The checked media and required resources are accessible to the player | Continued upstream availability |

Include representative populated and empty responses, absent optional values,
and continuation or deferred requests when the operation uses them. Successful
loading may ignore an unknown YAML key; compare the keys with the schema as well
as validating the JSON. Keep network failures, authentication failures and
contract failures distinct. Report an unperformed check as unverified.

For streaming catalogues, use [the source-check guide](arachnea-stream-source-checks-en.md)
for contract authoring, metadata checks and live commands. Its catalogue operations
do not constitute a hoster or provider test contract. For hosters, validate
recognition, extracted streams and playback as described in the hoster guide.
For proxy and IP-country providers, validate their own query inputs, flattened
rows and country outputs. Use relevant existing checks for each group; access,
credentials or network limitations can leave live behavior unverified. A failed
production response is not a reason to weaken its expected contract without
establishing that the contract itself is incorrect.

## 1. General file structure

A YAML file describes a **query collection** for a data source. The root structure is:

```yaml
id: my-source-identifier
service_types: [arachnea-stream]
title: "Optional title"
logo: "https://example.com/logo.png"
description:
  fr: "Description in French"
  en: "Description in English"
constants:
  - name: base_url
    value: "https://example.com"
    description: "Base URL of the source"
http:
  mode: auto
  user_agent_profile: chrome
proxy_insecure_tls_hosts:
  - media.example.invalid
queries:
  - name: my_query
    scraper_type: html
    # ... type-specific fields
```
The optional proxy_insecure_tls_hosts collection field permits an explicit TLS exception for exact HTTPS hosts. Certificate validation remains enabled by default: the proxy normalizes the server-side list, checks it for every request and every redirect, and rejects all other hosts. Use it only for a known temporary provider failure and remove the entry once the certificate is renewed.

---

## 2. Root fields

### `id` (required)
Source identifier, unique within each service group. Used as a search key.
Surrounding whitespace is trimmed; blank identifiers are invalid.
Equal identifiers in disjoint groups are allowed; persistence remains qualified by
`(service_store_id, source_id)`.
YAML alias: `name` (interchangeable with `id`).
The root `parameters` key also accepts the compatibility alias `parametres`.

```yaml
id: example-source
```

### `service_types` (optional for legacy definitions)

Explicit list of service group names, retained by raw and runtime collections and
preserved when serialized. If present, the list must be nonempty and contain only
nonblank, distinct strings; `null` is invalid. Names are exact, case-sensitive
identifiers. Scrapyfy does not impose an application-specific list of known groups.
An absent field remains distinct from an explicitly empty list, so legacy YAML and
fixtures remain valid. Programmatic `ScraperQueryCollection::new` collections also
start without an explicit declaration; `service_types()` returns `None`.

```yaml
service_types: [arachnea-stream]
```

The 53 bundled definitions declare their groups explicitly; YouTube declares both
`arachnea-stream` and `arachnea-stream-hoster`. Shared discovery registers
an explicit declaration in every named group, regardless of the file's directory.
The composition declares supported group names and may load a subset of them;
unknown names are diagnosed with the YAML path. A missing field uses the legacy
group inherited from the configured manifest branch. A root-level legacy YAML
without such a fallback is invalid. Legacy single-group loading APIs retain the
caller group as fallback and project explicit declarations onto the requested group.

For example, `service_types: [arachnea-stream, arachnea-stream-hoster]` shares one
definition between the catalogue and hosters. Activation, administrator parameters,
credentials and execution/cache namespaces remain independent by group. Duplicate
query names are rejected in multitype definitions; historical single-type query
conversion retains its existing behavior.

### `title` (optional)
Human-readable source title. If absent, the `id` value is used.

```yaml
title: "Example streaming source"
```

### `logo` (optional)
URL or path to the source logo.

```yaml
logo: "https://example.com/logo.png"
```

### `description` (optional)
Multilingual description map, key = language code, value = text.

```yaml
description:
  fr: "Service de streaming fictif"
  en: "Fictional streaming service"
```

### `credentials` (optional)
Declares whether using the service requires an account and, optionally, where an
account can be created. When absent, no credentials are required.

```yaml
credentials:
  required: true
  signup_url: "https://example.org/register"
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `required` | boolean | no | Defaults to `false`; the service needs credentials when `true`. |
| `signup_url` | string | no | Public registration URL displayed by administration clients. |

### `constants` (optional)
YAML-owned values, editable only in the YAML. Each constant has:

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | yes | Name used as `{placeholder}` in templates |
| `value` | string | yes | Default value (may contain `{placeholders}`) |
| `description` | string | no | Parameter description |
| `actions` | array | no | Actions applied to the resolved value |

Constants and editable parameters resolve by dependency across both sections. Each entry runs its actions once after its dependencies resolve. Cycles and duplicate names are rejected.

Undeclared placeholders are preserved while loading the collection so callers can provide them at execution time. A required placeholder that remains absent then produces a contextual error while resolving the request, rather than while loading the YAML.

For text entries, loading traverses nested entries without rewriting or validating action placeholders. Those placeholders resolve when the entry actions execute; shared query settings still receive collection-level resolution during loading.

The `@` prefix is reserved for dynamic variables produced while a request is extracted. These variables are not collection parameters and are referenced with the `{@name}` syntax. Standard parameters must not use names starting with `@`.

```yaml
constants:
  - name: base_url
    value: "https://www.example.org"
  - name: query_url
    value: "{base_url}/api/search"
```

**Automatic injections**: The following parameters are automatically injected at runtime:
- `source` — collection identifier (`id`)
- `service_id` — collection identifier
- `service_title` — collection title
- `service_logo` — collection logo
- `service_description` — serialised JSON description
- `service_metadata` — serialised JSON service tags
- `page_index` — derived from `page` (`page - 1`)
- `offset` — derived from `(page - 1) * page_size` when both values are positive
- `query_separator` — `?`, `&` or `""` depending on the URL
- `url_fragment` — part after `#` in the resolved `query_url`, only set when the URL carries a non-empty fragment (it is never sent to the server)


Static `object` JSON values preserve nested string arrays as `string[]` (including empty arrays), without wrapping their elements in `_` objects.

### `metadata` and editable parameters

Optional `metadata` maps arbitrary tag keys to string arrays. It is exposed through `{service_metadata}` and the admin catalog, including disabled services; absent metadata becomes `{}`.

`parameters` now contains editable values exclusively. Entries retain the constants’ `name`, string `value`, optional `description` and `actions`, and require a nonempty `label` and an `editor`. The `parametres` alias uses the same new schema; it does not migrate legacy definitions. Constants cannot declare editors. Empty, duplicate and reserved `service_*` names are rejected.

```yaml
metadata:
  languages: [fr]
parameters:
  - name: base_url
    label: Base URL
    value: https://example.org
    editor:
      type: regex
      pattern: '^https?://[^\s/?#]+(?:/[^\s?#]*)?$'
      message: Enter an absolute HTTP(S) URL without query, fragment or trailing slash.
constants:
  - name: api_url
    value: "{base_url}/api"
```

Editor formats:

- `regex` requires `pattern` and `message`, matching the entire value with common Rust/JavaScript syntax, without lookaround, backreferences or inline flags. The server additionally requires `base_url` to be an absolute HTTP(S) URL with a host, without credentials, query, fragment, whitespace or a trailing slash.
- `select` requires a nonempty `options` array of unique string `value` and nonempty `label` pairs. Other values are rejected. Example: `editor: {type: select, options: [{value: fr, label: France - France}]}`.

YAML defaults are validated at load time. Administrator overrides replace raw values before actions and dependent constants resolve. Runtime query inputs remain separate and keep their existing precedence; their placeholders stay deferred.

Overrides live in table `arachnea-services-parameters` of the existing `arachnea-services` store. Each row stores one parameter: primary key `(service_store_id, source_id, parameter_name)`, with a string `value` column. There is no persisted JSON parameter dictionary. Definitions and defaults stay in YAML, and values equal to their current defaults are not stored.

Saving atomically replaces all rows belonging to the selected group/source using the typed store’s `replace_where` operation; restoring defaults removes that scope. Other sources, activation records and encrypted credentials are unchanged. API/runtime dictionaries remain dictionaries assembled from these rows.

The parameter table is opened directly with the current schema. There is no data migration from the historical two-key JSON `values` layout: an incompatible primary key is rejected, leaving the existing table and its rows intact. An absent table is created with one row per parameter. The separate YAML/manifest configuration change described above remains unchanged.

Queries, logos and player resolvers share effective values. Configuration hashes include editable values to isolate cached responses after changes. Saving requires an explicit runtime reload; a failed rebuild retains the prior runtime. The admin catalog reflects saved configuration, so its logo may precede runtime application. Invalid persisted values remain readable in the editor for correction/reset and are reported as `configuration_error` in the catalog.

---

## 3. HTTP configuration (`http`)

Applicable at collection, query and sub-query levels. Collection configuration is inherited by each query, and query configuration by its sub-queries.

```yaml
http:
  mode: auto                    # auto | direct | cloudflare_smart | cloudflare_browser
  user_agent_profile: chrome    # chrome | chrome_stable | firefox | firefox_stable
  user_agent: "Custom UA"       # optional: complete User-Agent override
  proxy_countries: ["US", "CA"] # optional: allowed proxy countries
  proxy_prevalidate_destination_tls: false # optional: request-local destination TLS preflight
  proxy_domain_group: ["example.org", "example.net"] # optional domain defaults
  proxy_affinity: "opaque-session-id" # optional: retain the same eligible proxy
  proxy_rejection_statuses: [403] # optional: destination rejection; safe retries share one budget
  proxy_retry_replayable: false # optional: explicit safe-replay guarantee for modifying operations
  max_redirects: 16             # optional: max redirect count (global default: 16)
```
`http.proxy_prevalidate_destination_tls` is an optional boolean. It uses the
`prevalidate_destination_tls` proxy parameter through the same transport as
`countries`. Omission inherits the parent HTTP setting, then the proxy core's
security default; explicit `true` or `false` overrides it. A changed value
requires a distinct transport policy. `false` skips the additional destination
TLS preflight and its endpoint suspension filter; final-client and upstream TLS
checks remain unchanged. This fetch setting does not implicitly configure URLs
produced by `resolve_url`.

`proxy_countries` is an unordered set of allowed uppercase ISO alpha-2 codes.
Invalid codes are ignored; duplicates are removed and resolved values are sorted
for stable identities. Sorting does not define routing priority. Candidates from
all allowed countries are ranked together, with accepted destination history and
fresh validated capabilities preferred before revalidation or unknown candidates.
Persistent country caches are imported before costly exploration or discovery.
`proxy_countries` is a static YAML list; each list item
supports runtime template interpolation. A runtime JSON country list can be
expanded with `http.proxy_countries: ["{proxy_countries}"]`; static entries can
be combined with it. A single country must also use a one-item list, for example
`http.proxy_countries: ["US"]`. The singular `proxy_country` field is not
accepted. For sub-queries, the template context also includes the entry values
extracted by the parent item when the sub-query performs its own fetch, so a
per-title field can select the proxy countries.

`proxy_domain_group` is an optional static list of domain names. The proxy
normalizes case/IDNA/final dots, ignores invalid entries and deduplicates names.
It applies only to those domains and their subdomains: an eligible proxy accepted
by another group member can supply a default before hostname hierarchy and
ordinary discovery. Exact preferences and eligible explicit affinity retain
priority. Countries, capabilities, target exclusions, content callbacks and
attempt/search budgets remain unchanged. An empty child list inherits its parent;
a nonempty child replaces it. It neither forces a common IP nor changes returned
media URL routing, and has no effect without dynamic proxy routing.

`proxy_affinity` is an opaque process-local identifier. Requests sharing it
reuse the same dynamic proxy while that proxy remains eligible for the country,
protocol and destination. The identifier does not expose the proxy authority,
and its binding expires after 15 minutes of inactivity.

`proxy_rejection_statuses` lists origin response statuses that invalidate the
currently selected dynamic proxy for that destination. Retries follow the shared deadline and replay policy described below. The list is empty by
default and has no effect without an in-process dynamic proxy route. The
rejection is persisted in the proxy inventory for 24 hours and is scoped to the
exact scheme, host and port. After an accepted response (2xx by default), the selected proxy
becomes the preferred candidate for that exact destination while remaining
subject to all normal eligibility checks; different destinations keep separate
preferences.

With the `arachnea-proxy` feature, `http.proxy_response_classifier` selects a
known policy and replaces the legacy list without implicit composition:

```yaml
http:
  proxy_response_classifier:
    type: statuses
    rejected_statuses: [403]
    accepted_statuses: [200, 206]
    cooldown_seconds: 86400
```

Known types are `default` (accept 2xx), `http403` (reject 403, otherwise apply
conservative acceptance), and `statuses`. Statuses must be in 100..599,
acceptance/rejection lists must not overlap, and an explicit cooldown must be
positive and representable. Omitted acceptance statuses mean all 2xx; an empty
list accepts nothing. Omitted cooldown uses the inventory default; an active
exclusion is never shortened. Child policies override parents; `type: default`
explicitly resets an inherited policy. Precedence is code-injected handler,
known policy, legacy list, then conservative defaults. Unclassified 4xx/5xx and
redirects remain inconclusive: no exclusion or new accepted preference.

Classification observes original headers before transformations and the exact
response destination token, never validating prior redirect origins by inference.
Status handlers read no body. Code handlers can request up to 64 KiB within
three seconds and the remaining request timeout; all consumed bytes are replayed.
An incomplete/unavailable prefix cannot demonstrate the absence of a marker.
Handler errors are logged and inconclusive. Engines without early correlated
observation do not infer preferences or exclusions. The public HTTP response
remains materialized. Localized HTTP calls share a 120-second acceptance target,
with at most 15 seconds to finish an already engaged business attempt. All retry
layers share the same deadline without count caps on prechecks, validations or
distinct business endpoints; concurrency remains bounded. No new work begins during grace. Accepted
body collection uses the separate ordinary HTTP timeout (25 seconds in Scrapyfy).

GET/HEAD may retry relevant transport failures or configured rejections.
Modifying requests with uncertain delivery are never retried by default, even
on a configured rejection. `proxy_retry_replayable: true` explicitly guarantees
safe replay of the operation and a reproducible body; it inherits like other
optional HTTP settings, and `false` overrides a parent. Proven pre-send failures
may retry without this flag. Inconclusive results and body collection errors do
not rotate. Browser/custom engines without early correlation reject the scoped
localized HTTP search mode; explicit browser-page execution remains separate.
Contextual Rquest calls retain destination preferences and may reuse compatible
idle transports across derived clients. Every call reselects its route and
exclusively rebinds the lease to its fresh token and deadline. The pool keeps at
most two idle transports per route and 32 globally, rejects entries idle for
60 seconds on access, and only
retains complete accepted attempts or explicitly permitted followed redirects. Cookies and mutable routing handles remain
independent. Keep-alive depends on the server; reconnects use the current context.
Search budgets and replay rules are unchanged; no new YAML setting is introduced.

### HTTP inheritance and defaults

An omitted optional setting inherits its parent. An explicit scalar setting
replaces the parent, including `proxy_retry_replayable: false`. The lists
`proxy_countries`, `proxy_domain_group`, `proxy_rejection_statuses`,
`empty_on_statuses` and `error_on_statuses` inherit when omitted **or empty**; a
non-empty child list replaces its parent. `[]` cannot clear one of these
inherited lists.
`proxy_response_classifier: {type: default}` resets an inherited classifier.
Browser configuration objects replace the corresponding parent object as a whole.

Without an explicit mode, the HTTP layer uses `auto`. Without an explicit browser
profile it uses Chrome; a custom `user_agent` takes precedence. Ordinary HTTP
requests use a 25-second timeout and the redirect default is 16. There is no
scraper YAML `timeout`, `timeout_ms` or `proxy_country` HTTP field. The
`exec_js.timeout_ms` option belongs to that action, not to HTTP requests.

### HTTP modes (`mode`)

| Value | Description |
|-------|-------------|
| `auto` | Default mode, automatic choice |
| `direct` | Direct request without bypass |
| `cloudflare_smart` | Attempts to bypass Cloudflare intelligently |
| `cloudflare_browser` | Uses a browser to bypass Cloudflare |

`direct` selects the HTTP engine without Cloudflare handling; it does not bypass
the configured Arachnea routing transport. A `proxy attempt failed` error can
therefore also describe a failed direct route through the internal proxy core,
without proving that a remote proxy was selected.

### User-Agent profiles (`user_agent_profile`)

| Value | Description |
|-------|-------------|
| `chrome` | Standard Chrome profile |
| `chrome_stable` | Stable Chrome profile |
| `firefox` | Standard Firefox profile (same as `firefox_stable` in practice) |
| `firefox_stable` | Stable Firefox profile |

---

## 4. Scraper type: `scraper_type`

Each query in `queries` must define `scraper_type` with one of the following values:
- `html` — extraction from HTML using CSS selectors
- `json` — extraction from JSON using JSON pointers
- `static` — data declared statically in YAML (no HTTP request)
- `text` — extraction from plain text split by delimiters

---

## 5. Common structure for HTTP scrapers (`html`, `json`, `text`)

The `html`, `json` and `text` scrapers share these fields via `ScraperQueryCommon`:

```yaml
name: "query-identifier"           # required
scraper_type: html|json|text        # required
base_url: "https://example.com"     # required: base URL, available as {base_url}
media_types:                        # optional: content types produced
  - movie
  - series
query_url: "/api/data"              # required: URL template
request_url_actions: []               # optional: actions after URL resolution
request_method: get                 # optional: get (default) | post
request_body_pointer: "/data/payload" # optional: JSON pointer for POST body
request_body_select: first          # optional: first | all (default: all)
request_body_actions: []            # optional: actions on body before sending
request_headers:                    # optional: HTTP headers
  - name: "Authorization"
    pointer: "/auth/token"
    select: first
    actions: []
http:                              # optional: HTTP configuration (override)
  empty_on_statuses: []            # HTTP statuses treated as an empty response
  error_on_statuses: []            # HTTP statuses returned as an error
query_param_mappings: []            # optional: parameter mappings
result_item_field: "entries"        # optional: group field to flatten into rows
pre_process: []                     # optional: body transformations before parsing and fallback ETag hashing
post_process: []                    # optional: post-processing
```

### `http.empty_on_statuses`

`http.empty_on_statuses` lists HTTP status codes that represent a valid absence of
results rather than a failed query. The returned body is ignored and replaced
with an empty response matching the scraper type: `[]` for `json`, or an empty
string for `html` and `text`. The list is empty by default, and unconfigured
statuses keep the normal behavior, including parsing failures. This field
is inherited like the other `http` options from collections to queries and
sub-queries unless overridden locally.

```yaml
http:
  empty_on_statuses: [404]
```

### `http.error_on_statuses`

`http.error_on_statuses` lists HTTP status codes that must fail the query
instead of being parsed. A matching response returns
`ArachneaHttpError::HttpStatus` with the status code and, when present, the
`Retry-After` delay in seconds. Numeric and HTTP-date header forms are accepted;
an elapsed date yields zero. The list is empty by default and inherits from the
collection like the other `http` options unless a non-empty child list replaces
it. Declare a status in only one of `empty_on_statuses` and
`error_on_statuses`; error statuses are checked before body parsing.

```yaml
http:
  error_on_statuses: [400, 401, 403, 429, 500, 502, 503, 504]
```

### `pre_process`

Pre-processing applies to the final body returned by an HTTP request, after
redirects and before HTML, JSON, or text parsing. It also runs before the
content-hash fallback used for conditional validation. Remote `ETag` and
`Last-Modified` validators retain priority when present. Without them, the
transformed body produces the `C:` fragment; a matching fragment stops parsing
and all dependent sub-queries for ordinary queries. Queries with optional enrichment or interval/join post-processors instead validate the final rendered result, as described below. Each root query and sub-query owns its own list;
it is not inherited by children. It does not apply to `input_html`. The `start`
and `end` values may use `{base_url}`, resolved from the runtime parameter when
present and otherwise from the query base URL.

```yaml
pre_process:
  - type: remove_text_blocks
    start: '<script data-volatile="true">'
    end: '</script>'
```

`remove_text_blocks` removes all literal blocks, including both delimiters.
An absent `start` is a no-op. A found `start` without a following `end` is a
configuration error at execution time. Both delimiters must be non-empty.

### `request_headers`

Each header is defined by:

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Header name (e.g. `Authorization`) |
| `pointer` | string (opt.) | JSON pointer to extract value from context |
| `select` | enum | `first` (default) or `all` (values joined with ", ") |
| `actions` | array | Actions applied to the resolved value |

```yaml
request_headers:
  - name: "Authorization"
    pointer: "/data/token"
    select: first
    actions:
      - type: format_text
        argument: "Bearer {}"
```

### `query_param_mappings`

Transforms source parameters into target parameters through a translation table:

| Field | Type | Description |
|-------|------|-------------|
| `target_param` | string | Output parameter name |
| `source_param` | string | Input parameter name (comma-separated values) |
| `values` | map | Mapping table: source key → target value. `{}` = URL-encoded value |
| `item_suffix` | string | Suffix added to each translated item |

```yaml
query_param_mappings:
  - target_param: "category_ids"
    source_param: "categories"
    values:
      movie: "cat_01"
      series: "cat_02"
    item_suffix: ","
```

### `result_item_field`

When a query produces a group whose items should become the result rows, this field indicates the group name to flatten:

```yaml
result_item_field: "entries"
```

With this setting, if the query produces `{ entries: [ { id: 1 }, { id: 2 } ] }`, the result will be `[ { id: 1 }, { id: 2 } ]`.

---

## 6. HTML scraper (`scraper_type: html`)

### Specific fields

```yaml
name: search
scraper_type: html
row_selector: "div.result-item"     # required: CSS selector for each row
row_concurrency: 4                  # optional: max parallel rows processed (default: 4)
input_html: "{html}"                # optional: template resolving to HTML content, bypasses HTTP fetch
entries: []                         # required: field extractors
```

When `input_html` is set, the template is resolved with runtime parameters
(typically `{html}`) and the resulting HTML is used as the response body
without making an HTTP request. The `query_url` is still used as the
context URL for actions, headers, and error messages. When the template
resolves to an empty string, the normal HTTP fetch path is used. A missing
`{html}` is a template error; declare a collection parameter `html` with
`value: ""` when the same query must support both inline HTML and an ordinary GET.

`input_html` requires at least a `query_url` or a runtime `{url}` parameter
for context URL resolution.

`row_selector` is resolved as a template with the runtime parameters before
rows are extracted, so a caller-supplied value can scope the extraction. This
is what `{url_fragment}` is for: a link such as
`https://example.com/page.html#ep3` selects the rows of that tab or block even
though the source has no URL for it. Keep the selector parseable as written
(for example `div[class~="{url_fragment}vs"]`): the configuration is validated
at load time, and a selector whose placeholders stay unresolved simply matches
nothing.

### HTML entries (`entries`)

Each entry can be a **field** (leaf) or a **group** (containing sub-entries).

```yaml
entries:
  # Simple field
  - name: title
    type: string
    selector: "h2 a"                # optional CSS selector
    select: first                   # first | all (default)
    actions:                        # optional: action pipeline
      - type: get_text

  # Group
  - name: images
    type: object[]                   # object | object[] (default: object[])
    selector: "img.poster"
    select: all
    entries:                         # group sub-entries
      - name: url
        type: string
        actions:
          - type: get_attribut
            argument: src
          - type: resolve_url
            proxy: true
```

#### Group `post_build`

An HTML object group may declare ordered transformations that run after all its
child fields have been extracted.

##### `math_formula`

Computes a numeric child from numeric scalar siblings of the same object.

| Field | Type | Description |
|-------|------|-------------|
| `target` | string | `>`-separated child path receiving the computed number |
| `expression` | string | Math expression whose `{path}` placeholders read sibling scalar values |

Expressions are parsed by the built-in deterministic math engine. All
placeholders must resolve to numeric sibling fields at runtime; otherwise the
target is omitted. The expression is validated while loading the YAML.

##### `remove_fields`

Removes temporary sibling fields after a preceding post-build transformation
has consumed them.

| Field | Type | Description |
|-------|------|-------------|
| `fields` | string[] | `>`-separated child paths to remove |

```yaml
- name: storyboard
  type: object
  select: first
  entries:
    - name: count_per_image
      type: number
      actions: [ ... ]
    - name: count_per_row
      type: number
      actions: [ ... ]
  post_build:
    - type: math_formula
      target: rows
      expression: "{count_per_image} / {count_per_row}"
    - type: remove_fields
      fields: [count_per_image, count_per_row]
```

If a formula input is absent or non-numeric at runtime, its target is omitted.

#### HTML entry validation rules:

- A field must define `actions` or `sub_queries` (or both), but not `entries`.
- A group must define `entries` but not `actions`.
- `post_build` is supported only by HTML groups, never by leaf fields.
- `type` is required for both.
- For a group:
  - `type: object` with `select: first` → single object
  - `type: object` with `select: all` → array of objects
  - `type: object[]` → array of objects (incompatible with `select: first`)
- Names support hierarchical paths with `>`:
  ```yaml
  - name: parent>child>field
    type: string
  ```

### `select`

| Value | Description |
|-------|-------------|
| `first` (default for some contexts) | Only the first matching element |
| `all` (general default) | All matching elements |

---

## 7. JSON scraper (`scraper_type: json`)

### Specific fields

```yaml
name: api-search
scraper_type: json
row_pointer: "/data/results/*"           # required: JSON pointer for each row
extract_next_data: false                 # optional: parse HTML as Next.js __NEXT_DATA__
filters:                                 # optional: root filters
  status: ["active", "published"]
sibling_sub_query_concurrency: 4         # optional: sub-query parallelism (default: 4)
sub_query_context_concurrency: 4         # optional: context parallelism (default: 4)
sub_query_fetch_concurrency: 8           # optional: HTTP fetch parallelism (default: 8)
entries: []                              # required: field extractors
sub_queries: []                          # optional: sub-queries
```

### JSON pointer syntax

The JSON pointer system supports:

| Syntax | Description |
|--------|-------------|
| `/data/title` | Simple path in an object |
| `/data/*` | All elements of an array or all values of an object |
| `/data/0` | Numeric index in an array |
| `/data/*[role=mea]` | Filter: array elements where `role` = `"mea"` |
| `/data/*[content/0/idType=8]` | Filter with nested path: elements where `content[0].idType` = `8` |
| `/data/0[status=active]` | Filter on a specific index |
| `/data/*/external_key` | Descend into all sub-elements |

```yaml
# Example: filter by role=cover
row_pointer: "/images/*[role=cover]"

# Example: filter by a nested field in an array object
row_pointer: "/*[content/0/idType=8]"
```

### JSON entries (`entries`)

Each entry can be a **field** or a **group**.

```yaml
entries:
  # Simple field
  - name: title
    type: string
    pointer: "/title"                    # optional JSON pointer
    select: first                        # first | all
    actions:
      - type: get_text

  # Group
  - name: episodes
    type: object[]
    pointer: "/episodes/*"
    select: all
    entries:
      - name: id
        type: string
        pointer: "/id"
      - name: title
        type: string
        pointer: "/title"
```

**Constraint**: In JSON, the `type` entry is **required** for all fields and groups.

**Missing pointer**: If `pointer` is not defined, extraction operates on the row itself.

Entry pointers resolve runtime parameters and request-scoped `{@name}` variables
at extraction time. A variable set by an earlier field's actions can select the
path used by a later group.

---

## 8. Static scraper (`scraper_type: static`)

Makes **no HTTP request**. Data is declared in YAML and `{placeholder}` templates are resolved at runtime.

### Specific fields

```yaml
name: metadata
scraper_type: static
media_types:                            # optional
  - metadata
result_item_field: "entries"            # optional: group to flatten into rows
entries: []                             # required: static entries
```

`result_item_field` is also supported by static queries. It flattens the
declared group's objects into result rows, like HTML, JSON, and text queries.

### Static entries (`entries`)

Each entry can have:

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Field name (supports `>` for hierarchical paths) |
| `type` | string | JSON output type (`string`, `number`, `boolean`, `object`, `object[]`) |
| `value` | YAML value | Scalar or structured value (`{placeholder}` template resolved) |
| `actions` | array | Actions applied after template resolution |
| `items` | array | List of static objects (`{placeholder}` in each value) |

**Rules**:
- `type` is required
- `value` and `items` are mutually exclusive
- If `items` is present, `type` must be `object` or `object[]`
- `value` fields and values within `items` are rendered via execution parameters

```yaml
entries:
  # Scalar value with template
  - name: logo
    type: string
    value: "{base_url}/logo.png"
    actions:
      - type: resolve_url
        proxy: true

  # Object value
  - name: platform
    type: object
    value:
      name: "Example platform"
      url: "{base_url}"

  # List of static items
  - name: quick_links
    type: object[]
    items:
      - label: "Home"
        url: "{base_url}/home"
      - label: "Search"
        url: "{base_url}/search"
```

---

## 9. Text scraper (`scraper_type: text`)

Extracts data from a text response body by splitting into rows (`row_delimiter`) then fields (`field_delimiter`).

### Specific fields

```yaml
name: csv-files
scraper_type: text
row_delimiter: "\n"                    # required: row delimiter
field_delimiter: "|"                   # optional: field delimiter
entries: []                            # required: field extractors
```

### Text entries (`entries`)

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Field name (supports `>` for hierarchical paths) |
| `type` | string | JSON output type (required for fields) |
| `field` | int (opt.) | 1-based index of the field after splitting by `field_delimiter` |
| `actions` | array | Action pipeline applied to the extracted value |
| `entries` | array | Sub-entries (group) |

```yaml
row_delimiter: "\n"
field_delimiter: "|"
entries:
  - name: id
    type: number
    field: 1
  - name: title
    type: string
    field: 2
  - name: duration
    type: number
    field: 3
    actions:
      - type: normalize_duration
```

With a line like `42|Mon Film|1h30`, this produces:
```json
{ "id": 42, "title": "Mon Film", "duration": 5400 }
```

---

## 10. Sub-queries (`sub_queries`)

Sub-queries chain additional HTTP requests from extracted values. HTML and JSON
entries support them. Only JSON root queries expose a sibling `sub_queries` list;
HTML root queries attach follow-up requests to entries instead. Nested HTML/JSON
sub-queries can themselves declare `sub_queries`. A sub-query attached to a field inside an object group runs separately for each extracted object, so its templates use that object's fields and its result replaces only that field's source URL.

Entry-level sub-queries and sibling sub-queries fetched through `request_actions`
resolve their template-capable `http` options with the sub-query parameters before
the request, so `http.proxy_countries` can select proxy countries from an entry
field. Sibling sub-queries executed through the generic `request_pointer` path keep
using the parent client's HTTP configuration.

### Common structure (`SubQueryCommon`)

```yaml
sub_queries:
  - scraper_type: html|json            # required: sub-query type
    # Common fields:
    context_pointer: "/data/items/*"   # optional: pointer for context rows
    context_select: all                # optional: first | all
    filters:                           # optional: context filters
      type: ["movie", "series"]
    row_filters:                       # optional: filters on fetched rows
      lang: ["fr", "en"]
    target: "parent>details"           # optional: destination path in result
    request_pointer: "/url"            # optional: pointer for sub-query URL
    request_select: first              # optional: first | all
    request_actions: []                # optional: actions on URL before request
    request_method: get                # optional: get | post
    request_headers: []                # optional: sub-query headers
    http: {}                           # optional: HTTP config
    pre_process: []                    # optional: body transformations before parsing
    post_process: []                   # optional: post-processing
    # Scraper-type-specific fields
```

### `target`

Path where sub-query results are nested. Format: `"parent>child"` (separated by `>`).
If absent, results are merged at root level.

```yaml
target: "details>episodes"
```

### Browser page fetch

HTML queries and sub-queries can use a retained browser page instead of the
normal HTTP transport. `page_navigate` navigates a root HTML query and returns
its stable page source. `page_click` navigates, clicks an element, and returns
the rendered HTML once a configured selector appears. `page_fetch` navigates
then executes an authenticated JavaScript `fetch()` for an HTML sub-query.
`browser_context: origin` reuses the same browser session when origin, browser
profile, and proxy route match. `browser_context: isolated` is available only
to entry-level `page_click` sub-queries: it opens one page per input value and
runs up to four independent clicks concurrently. The page URL and all request
body/header templates use the current
sub-query parameter context; entry fields are also exposed with
non-alphanumeric characters normalized to `_`.

```yaml
http:
  execution: page_navigate
  browser_context: origin
```

`page_navigate` is HTML-only, supports only `GET`, and uses the query URL as
its navigation URL. It must be configured with `browser_context: origin`.

```yaml
http:
  execution: page_click
  browser_context: origin
  page_url: "{episode_url}"
  browser_click:
    selector: '.player-list .lien[onclick*="''{player_field}''"]'
    wait_for_selector: "#videoIframe iframe[src]"
```

`page_click` is HTML-only and available only to sub-queries. It invokes the
selected page element, so page JavaScript can own CAPTCHA rendering, callbacks,
and same-page requests. It then returns the page HTML after `wait_for_selector`
appears. `browser_click.selector` and `wait_for_selector` are required CSS
selectors and support sub-query templates. Use `browser_context: isolated` on
an entry-level sub-query when each click is independent and should use a
dedicated browser page; results retain their input order. Dynamic template
variables must not be used to communicate between concurrent isolated clicks.

```yaml
http:
  mode: auto
  execution: page_fetch
  browser_context: origin
  page_url: "{episode_url}"
  browser_token:
    source: turnstile_callback
    placeholder: "{browser_turnstile_token}"
    cache_scope: domain
    retry_on_rejection: once
    rejection_statuses: [403]
    rejection_body_markers: ["captcha invalid"]
```

`browser_context` must be `origin`. `page_fetch` is HTML-only and is available
only to sub-queries. The token is
kept in memory and is never exposed to extracted data or diagnostics.
`cache_scope: domain` explicitly reuses it only for the matching origin,
browser profile, and proxy route; omitting it retains one-shot behavior.
`retry_on_rejection: once` performs at most one fresh navigation and submission
after a configured rejection signal.

`http.execution` is optional and defaults to the normal direct HTTP path. When
set to `page_navigate`, `http.browser_context: origin` is required. When set to
`page_click`, `http.browser_context: origin` or `isolated`, `http.page_url`, and
`http.browser_click` are required. When set to `page_fetch`,
`http.browser_context: origin` and `http.page_url` are required.

Scrapyfy closes origin-matching retained browser pages after every root query,
once all of its sub-queries complete. Browser page sessions are therefore
query-scoped and require no YAML lifecycle option.
`page_url`, request headers, and request-body values are resolved as sub-query
templates before the browser request is sent.

`browser_token` is optional. When present, `source: turnstile_callback` and a
literal request-body `placeholder` are required; `turnstile_callback` is the
only supported source. `cache_scope` may be omitted or set to `domain`.
`retry_on_rejection` defaults to `never` and may be `never` or `once`.
`rejection_statuses` and `rejection_body_markers` both default to empty lists;
they classify the matching response as a token rejection only when a token was
submitted.

### HTML sub-query

```yaml
  - scraper_type: html
    row_selector: "div.episode"
    entries:
      - name: title
        type: string
        selector: "h3"
        actions:
          - type: get_text
    context_entries:                   # optional: HTML entry definitions
      - name: season_label
        type: string
        select: first
        actions:
          - type: format_text
            argument: "{season_label}"
```

HTML `context_entries` follow the HTML entry schema (`selector`, `actions`), not
JSON `pointer` syntax; they are prepended to the fetched HTML entries. Use runtime
parameters for values carried by the sub-query context. JSON `context_entries`
use the JSON entry schema and read the parent context row before fetching.

### JSON sub-query

```yaml
  - scraper_type: json
    row_pointer: "/data/*"
    entries:
      - name: id
        type: string
        pointer: "/id"
    request_body_pointer: "/payload"   # optional: POST body from context
    request_body_select: first
    request_body_actions: []
    extract_next_data: false           # optional: parse Next.js
```

### Entry-level sub-queries (`sub_queries` on an `entry`)

HTML and JSON entries can also carry sub-queries. The syntax is the same:

By default, an entry-level sub-query replaces or enriches the field that
triggered it. Set `target: parent` to preserve that field and merge extracted
fields into its parent object instead. This is useful when a link fetch should
add sibling fields such as `web-link` and `players` next to `link`.

```yaml
entries:
  - name: url
    type: string
    selector: "a"
    actions:
      - type: get_attribut
        argument: href
    sub_queries:
      - scraper_type: html
        row_selector: "div.detail"
        entries:
          - name: description
            type: string
            selector: "p.desc"
            actions:
              - type: get_text
```

---

### Entry nullability

Every YAML entry can declare `nullable: false` beside `name` and `type`. The default is `true`, allowing an empty extraction to produce `null`. A non-nullable array produces `[]` when no items are extracted; an empty object produces `{}`. A required scalar without a value reports an error instead of inventing a value. This property belongs to the entry, not to parallel query configuration.

```yaml
- name: programs
  type: object[]
  nullable: false
```

## 11. Actions (`actions`)

Actions are a transformation pipeline applied to extracted values. They are tagged by `type` in snake_case.

### Dynamic Variables `@...`
Some actions can produce dynamic variables shared during one request execution. These variables must use the reserved `@` prefix and are referenced with the `{@name}` syntax.

Rules:

- Standard collection parameters must not start with `@`.
- A dynamic variable added by an action must start with `@` and contain a name after the prefix.
- `extract_variables` rejects duplicates by default with `on_duplicate: error`.
- `on_duplicate: replace` can be used explicitly when the same request-scoped variable block is read multiple times.
- Dynamic variables are not resolved automatically by every action. Use `replace_variables` exactly where dynamic placeholders should be replaced.
- `replace_variables` resolves only known dynamic variables; standard and unknown placeholders are left unchanged.

### `get_text`
Reads the concatenated text content of the selected HTML element.

```yaml
- type: get_text
```

### `html_to_text`
Converts HTML content to plain text via `quick_html2md`. Values that already
contain plain text without HTML tags are retained after whitespace normalization.

```yaml
- type: html_to_text
```

### `get_html`
Adds the selected element HTML to the value list.

```yaml
- type: get_html
```

### `get_attribut`
Reads an HTML attribute (e.g. `href`, `src`, `content`).

```yaml
- type: get_attribut
  argument: "href"
```

### `split`
Divides each value by the separator and replaces the list with the fragments.

```yaml
- type: split
  argument: ","
```

### `map`
Rewrites values through a lookup table.

| Field | Type | Description |
|-------|------|-------------|
| `argument` | mapping | Key → value table. A `null` key matches a null entry |
| `default` | scalar (opt.) | Fallback value when the key is absent. `{}` = original value |

```yaml
- type: map
  argument:
    movie: "film"
    series: "série"
  default: "other"
```

Values mapped to `null` in `argument` are removed from the output list. An empty input list is treated as a null entry, so a `null` key also supplies the value for an absent input. Writing `default: null` does **not** remove unmatched values: YAML null deserializes as an absent optional default, so unmatched values are kept unchanged. To drop values that are not in the table, filter them with a preceding action such as `regex_find_all` instead.

### `regex_find_all`
Applies a regex and replaces the list with captured groups.

| Field | Type | Description |
|-------|------|-------------|
| `pattern` | string | Regular expression |
| `format` | string | Output template: `{1}` = group 1, `{request_url}`, `{base_url}`, etc. |

```yaml
- type: regex_find_all
  pattern: "id=(\\d+)"
  format: "{1}"
```

### `extract_variables`
Extracts dynamic variables from the current values and adds them to the request context. The current value list is preserved unchanged.

| Field | Type | Description |
|-------|------|-------------|
| `pattern` or `regex` | string | Regular expression applied to each value |
| `name` | string | Variable name template, with captures `{1}`, `{2}`, etc. The rendered result must start with `@` |
| `value` | string | Variable value template, with captures `{1}`, `{2}`, etc. |
| `on_duplicate` | string | Duplicate policy: `error` by default or `replace` |

Extracted variables are available as dynamic placeholders `{@name}` for actions that explicitly resolve dynamic variables. A duplicate `@...` variable is a runtime error under `on_duplicate: error`; `replace` updates the existing dynamic value while still protecting standard parameters. Earlier matches are not rolled back if a later match fails.

```yaml
- type: extract_variables
  regex: "\\b([A-Za-z][A-Za-z0-9_]*)\\s*=\\s*(\\d+)\\s*;"
  name: "@{1}"
  value: "{2}"
  on_duplicate: replace
```

### `replace_variables`
Explicitly replaces dynamic placeholders in the current values. This action does not resolve standard parameters and does not modify unknown placeholders.

| Field | Type | Description |
|-------|------|-------------|
| `variable_prefix` | string | Variable prefix to resolve. Only `@` is currently supported. Default: `@` |

```yaml
- type: replace_variables
  variable_prefix: "@"
```

Example: when `@PortPart` is `80`, the value `"({@PortPart}+1)"` becomes `"(80+1)"`. Placeholders such as `{country}` or `{@Missing}` are left unchanged.

### `get_request_url`
Adds the current request URL to the list of values.

```yaml
- type: get_request_url
```

### `get_response_body`
Adds the raw response body to the list of values.

```yaml
- type: get_response_body
```

### `suffix`
Adds a constant suffix to each value.

```yaml
- type: suffix
  argument: ".jpg"
```

### `max`
Keeps only the largest positive integer value.

```yaml
- type: max
```

### `resolve_url`
Resolves each value as a relative URL against the page URL.

| Field | Type | Description |
|-------|------|-------------|
| `proxy` | bool | If true, wraps HTTP(S) URLs through the public proxy |
| `proxy_headers` | object | HTTP headers embedded in the proxy URL and sent upstream; requires `proxy: true`; values support query placeholders, `{request_url}`, and `{request_origin}` |
| `proxy_replace_all` | object[] | Ordered `ReplaceAll` rules attached to the proxy URL; requires `proxy: true` |
| `proxy_follow_redirects` | bool or positive integer | `true` follows upstream redirects using the global default limit (16); a positive integer sets the maximum number of redirects; requires `proxy: true` |
| `proxy_prevalidate_destination_tls` | bool | Request-local destination TLS preflight override; omission inherits the core default; requires `proxy: true` |

```yaml
- type: resolve_url
  proxy: true
  proxy_headers:
    Referer: "{request_origin}/"
  proxy_follow_redirects: true
  proxy_replace_all:
    - pattern: '(?m)^(https?://[^\r\n]+)'
      replacement: '{proxy}/$1'
      content_types: [text/vtt]
```

`proxy_headers` values support named query placeholders, `{request_url}`, and `{request_origin}`. Each replacement rule has a required regex `pattern`, a required `replacement` template supporting `$1`, `$2`,
and other captures plus proxy variables such as `{proxy}` and `{proxy_inherited}`, and an optional `content_types` MIME type
list. The proxy applies the rules to textual response bodies in declaration order.

The local `Arachnea-Proxy-Http-Version: "3"` header in `proxy_headers` selects
HTTP/3 for the application proxy's upstream connection. It is consumed locally,
never forwarded to the site. Omission or `"1.1"` retains HTTP/1.1; other values
are rejected. HTTP/3 requires an HTTPS URL, certificate validation and a direct
UDP-capable route. Unsupported proxy chains fail without route bypass or
transport downgrade. Routing rules, TLS prevalidation and response transformations
still apply. This controls the later download through the generated proxy URL,
not the HTTP client executing the scraper query itself.

`{proxy}` resolves to the public proxy path (e.g. `/api/proxy`). `{proxy_inherited}` resolves to the same proxy path but
includes the `opts_…` segment from the current request URL when present (e.g. `/api/proxy/opts_ABCD`), allowing
ReplaceAll rules to preserve inherited proxy options in rewritten URLs.

`proxy_prevalidate_destination_tls: false` is encoded as the locally consumed
`Arachnea-Proxy-Prevalidate-Destination-TLS: false` routing header, using the same
proxy URL options mechanism as countries. `true` explicitly enables preflight;
omission preserves the proxy default. It requires `proxy: true` even when false,
overrides a matching `proxy_headers` value and survives redirect option retention.
It does not disable the final client's TLS verification or clear proxy security
suspensions. The same field is available on `resolve_url_from_parent`.

`proxy_follow_redirects` is opt-in. Redirect hops are followed by the proxy after reading only their response headers, before the terminal body is relayed. `false` (or omission) preserves the 3xx response behavior. `0` is invalid.

Encoding redirect options into generated proxy URLs requires the `arachnea-proxy`
Cargo feature. The internal JSON conversion helper is compiled with that feature;
YAML parsing and validation remain available without it.

### `resolve_url_from_parent`
Resolves relative URLs against an ancestor of the page URL.

| Field | Type | Description |
|-------|------|-------------|
| `levels` | usize | Number of path segments to go up |
| `proxy` | bool | Wrap through the public proxy |
| `proxy_headers` | object | HTTP headers embedded in the proxy URL and sent upstream; requires `proxy: true`; values support query placeholders, `{request_url}`, and `{request_origin}` |
| `proxy_replace_all` | object[] | Ordered `ReplaceAll` rules attached to the proxy URL; requires `proxy: true` |
| `proxy_follow_redirects` | bool or positive integer | Follow upstream redirects using the global default limit (16), or an explicit positive maximum; requires `proxy: true` |
| `proxy_prevalidate_destination_tls` | bool | Request-local destination TLS preflight override; omission inherits the core default; requires `proxy: true` |

```yaml
- type: resolve_url_from_parent
  levels: 2
  proxy: false
```

### `get_url_host`
Replaces each value with the hostname of the parsed URL (removes `www.`).

```yaml
- type: get_url_host
```

### `build_nextjs_data_url`
Converts each value (page path) to a `/_next/data/...json` URL.

| Field | Type | Description |
|-------|------|-------------|
| `data_root` | string (opt.) | Prefix before `/_next/data` (e.g. `/catalogue`) |
| `route_prefix` | string (opt.) | Prefix between build id and path |
| `page_path_prefix_to_strip` | string (opt.) | Prefix to strip from current path |

```yaml
- type: build_nextjs_data_url
  data_root: "/site"
  route_prefix: "detail"
```

### `ratio`
Multiplies numeric values by a factor.

```yaml
- type: ratio
  argument: 0.5
```

### `math_formula`
Evaluates each current string as a mathematical expression. It has no `formula`
configuration field. Build the expression with `format_text` first; `{}` means
one current input value. Invalid expressions are discarded.

```yaml
- type: format_text
  argument: "{} * 2 + 5"
- type: math_formula
```

Do not confuse this action with group `post_build` math, which takes `target`
and `expression`, or `compute_items_field`, which operates on object fields.

### `replace_text`
Replaces all occurrences of a string with another.

```yaml
- type: replace_text
  search: "&amp;"
  replace: "&"
```

### `format_text`
Formats each value via a template.

Available placeholders:
- `{}` = current value
- `{request_url}` = request URL
- `{base_url}`, `{locale}`, etc. = execution parameters

```yaml
- type: format_text
  argument: "{base_url}/image/{}.jpg"
```

### `build_url`
Builds a URL from multiple JSON response fields.

| Field | Type | Description |
|-------|------|-------------|
| `base` | string | URL template with named placeholders |
| `fields` | mapping | Mapping: placeholder → JSON pointer |

```yaml
- type: build_url
  base: "{base_url}/{program_code}-p_{program_id}/{clip_code}-c_{clip_id}"
  fields:
    program_code: "/program/code"
    program_id: "/program/id"
    clip_code: "/clip/code"
    clip_id: "/clip/id"
```

### `build_json`
Builds and serializes a JSON object from execution parameters. This generic
action is usable in any pipeline, notably to construct a request body without a
network call and to measure its real bytes.

| Field | Type | Description |
|-------|------|-------------|
| `fields` | mapping | Output property name → value source (at least one field) |

Each source is a single-key mapping:

- `{string_parameter: name}` inserts the parameter value as a JSON string, with
  escaping;
- `{json_parameter: name}` decodes the parameter as validated JSON and inserts
  the decoded value;
- `{json_array_projection: {parameter: name, path: /pointer}}` decodes the
  parameter as a JSON array and inserts an array containing the value selected
  by the JSON pointer from every item. An empty `path` selects each item itself.

```yaml
request_body_actions:
  - type: build_json
    fields:
      source: {string_parameter: translation_source_language}
      target: {string_parameter: translation_target_language}
      blocks: {json_parameter: translation_blocks_json}
      texts:
        json_array_projection:
          parameter: translation_blocks_json
          path: /text
```

A missing parameter, an invalid JSON value, a non-array projection source or a
missing projection pointer fails the request instead of producing a partial
body. The action replaces the current value list with one serialized object.

### `build_json_array`
Builds and serializes a JSON array from a JSON array runtime parameter. Each
source item becomes an object whose properties are selected by JSON pointers.
This supports request bodies that require an array of objects, such as batched
provider requests.

| Field | Type | Description |
|-------|------|-------------|
| `source` | mapping | Single-key `{json_parameter: name}` source array |
| `fields` | mapping | Output property name → JSON pointer inside every item |

```yaml
request_body_actions:
  - type: build_json_array
    source: {json_parameter: translation_blocks_json}
    fields:
      Text: /text
```

A missing source, a non-array source, a blank field or a missing item pointer
fails the request. The action replaces the current value list with one
serialized array.

### `extract_field`
Extracts a field from the JSON response body by JSON pointer.

```yaml
- type: extract_field
  path: "/data/build_id"
```

### `get_date`
Normalises dates and can convert instants to UTC Unix seconds.

| Field | Type | Description |
|-------|------|-------------|
| `format` | string or array | Input format(s) tried in order |
| `timezone` | string (opt.) | `GMT`, `UTC` or an IANA identifier; converts offset-bearing date-times and interprets offset-free local timestamps |
| `months` | mapping (opt.) | Month name mapping table (needed for `dd_month_yyyy`) |

Supported formats (`GetDateSource`):

| YAML value | Description |
|------------|-------------|
| `yyyy_mm_dd` | `2026-03-25` or `2026-03-25T20:15:00+01:00` |
| `dd_mm_yyyy` | `25/03/2026` or `25.03.2026` |
| `dd_mm_yy` | `25/03/26` or `25.03.26` (70-year pivot: 70-99→19xx, 0-69→20xx) |
| `dd_month_yyyy` | `Mar 25, 2026` (needs `months`) |
| `days_from_today` | `"3"` → today + 3 days |
| `yyyy_mm_dd_hh_mm_ss` | `2026-03-25T20:15:00+01:00` or `2026-03-25 20:15:00` |
| `unix_timestamp` | RFC 3339 → UTC Unix seconds; local `YYYY-MM-DD HH:MM:SS` or `YYYY-MM-DDTHH:MM:SS` requires an explicit `timezone` |
| `unix_seconds` | Integral Unix seconds with no unit inference |
| `unix_milliseconds` | Integral Unix milliseconds → whole seconds (floor division) |

Without `timezone`, existing textual formats retain their behavior. With `timezone: GMT`, `yyyy_mm_dd_hh_mm_ss` converts `2026-03-25T20:15:00+01:00` to `2026-03-25 19:15:00`. `days_from_today` then uses the requested zone's day rather than the server's day. A Unix timestamp always identifies a UTC instant; the frontend decides how to display it in local time. Ambiguous or nonexistent local times are not resolved arbitrarily. Unix formats discard values that cannot be converted; textual formats retain their historical fallback to the original text. Invalid timezone identifiers are rejected during validation.

```yaml
- name: start
  type: number
  actions:
    - type: get_date
      format: unix_timestamp
      timezone: GMT
```

For provider dates without an offset expressed in another zone, supply that zone in the same action (for example `Europe/Paris`); `unix_timestamp` still produces UTC seconds. No query-level timezone or parameter configuration is introduced for this conversion.


```yaml
- type: get_date
  format: yyyy_mm_dd

# Multiple formats tried in order
- type: get_date
  format:
    - yyyy_mm_dd
    - dd_mm_yyyy
    - dd_month_yyyy
  months:
    Jan: 1
    Feb: 2
    Mar: 3
    Apr: 4
    May: 5
    Jun: 6
    Jul: 7
    Aug: 8
    Sep: 9
    Oct: 10
    Nov: 11
    Dec: 12
```

### `normalize_duration`
Also accepts fixed ISO 8601 durations `PnDTnHnMnS` (for example `PT2H42M39S`), without estimating calendar months or years.
Parses human-readable durations (e.g. `39 min`, `1 h 05 min`, `1 h 05`) into seconds. A bare number directly following an hours token is read as minutes.
Also accepts standalone `mm:ss` and `hh:mm:ss` values. The leading component
can have any number of digits. The seconds and the minutes in `hh:mm:ss`
must have two digits in the range 00–59. Unrecognized values are kept as-is.

```yaml
- type: normalize_duration
```

### `base64_decode`
Decodes each value from Base64 (standard alphabet). Non-decodable values are kept as-is.

```yaml
- type: base64_decode
```

### `hex_decode`
Decodes each hexadecimal value into UTF-8 text. Values containing non-hexadecimal characters, an
odd number of digits, or invalid UTF-8 bytes are discarded. Leading and trailing whitespace is
trimmed before validating complete ASCII digit pairs; an incomplete pair is rejected. ASCII
hexadecimal digits may be uppercase or lowercase.

```yaml
- type: hex_decode
```

### `aes_cbc_decrypt`
Decrypts each hexadecimal value with AES-128-CBC, a 16-byte UTF-8 key, and a 16-byte UTF-8 IV.
Leading and trailing ciphertext whitespace is trimmed before validating complete ASCII hexadecimal
pairs. Odd lengths, invalid hexadecimal data or PKCS#7 padding, and plaintext that is not UTF-8,
are discarded.

```yaml
- type: aes_cbc_decrypt
  key: "sixteen-byte-key"
  iv: "sixteen-byte-iv!"
```

### `request_url_actions`
This action list transforms the URL produced after `query_url` interpolation and before the HTTP
request. It is useful when an input URL must be converted into an API endpoint.

```yaml
query_url: "{url}"
request_url_actions:
  - type: regex_find_all
    pattern: '#([A-Za-z0-9]+)$'
    format: "https://example.invalid/api?id={1}"
```

### `caesar_shift`, `regex_replace_all`, `bytes_shift`, `reverse`, and `json_extract_text`

Generic transformations for text values.

```yaml
- type: caesar_shift
  shift: 13
- type: regex_replace_all
  pattern: '[^A-Za-z0-9]'
  replacement: ''
- type: bytes_shift
  value: -3
- type: reverse
- type: json_extract_text
  path: /source/url
```

`caesar_shift` rotates ASCII letters by a signed offset. `regex_replace_all` performs a global regex replacement. `bytes_shift` applies a wrapping signed delta to every UTF-8 byte and preserves a value when the result is not valid UTF-8. `reverse` reverses Unicode scalar values. `json_extract_text` parses each current value as JSON and returns the scalar addressed by its JSON Pointer.

### `exec_js`
Executes JavaScript in an isolated synchronous `quickjs-jit` 0.14.2 runtime with
the native JIT compiler attached. Returns enumerable numeric globals as
`Name=Value` lines. Each action gets a fresh context; `window` is a separate,
replaceable empty object and `document` provides replaceable write methods.

Anything written with `document.write(...)` / `document.writeln(...)` is returned
as a single `document_write=<content>` line. That is the only channel that carries
a JavaScript **string** back into the pipeline (the value of the last evaluated
expression is not returned): for example `...;document.write(decoded);` followed by
a `regex_find_all` action with `pattern: '^document_write=(.+)$'` and `format: "{1}"`.

The current pipeline value (`text`) is treated as JS code to execute.

Three JavaScript sources run in this order:

1. **Configured scripts** (`scripts`): helpers and stubs defined in the YAML.
2. **HTML scripts** (`inject_html_scripts: true`): inline `<script>` blocks from
   the current `response_body`, in document order. External script URLs are not fetched.
3. **Pipeline text** (`text`): each current value as JavaScript source.

The injected HTML/configured scripts are limited to the first 50 combined sources;
pipeline text is evaluated afterward. Sources use non-strict global script semantics.
A returned JavaScript promise is awaited before the next source; runnable jobs are
drained before proceeding. Rejection, a pending promise exceeding the deadline,
or an observed unhandled rejection fails the action without partial results.
Native asynchronous host functions, `crypto.subtle`, modules, timers, network and
filesystem access are not installed. Scripts requiring cryptographic operations
must use capabilities available in this sandbox.

`timeout_ms` is a positive wall-clock budget shared by runtime/JIT initialization,
all sources, promise jobs and output collection. This replaces Boa's loop budget.
Two CPU workers execute actions while the calling thread waits synchronously.
The queue holds at most 32 actions; saturation fails immediately and queue
residence is limited to 1 second separately from the execution budget. Deadline
interruption is cooperative; synchronous native engine work and compiler teardown
can finish after the deadline. Caller cancellation is not propagated by the
existing synchronous pipeline; a caller response-wait timeout signals the worker.

Per action, limits are 4 MiB of configured/pipeline source and injected HTML input,
64 MiB QuickJS heap, 1 MiB JS stack, and 1 MiB combined output including the
`document_write=` prefix. The JIT has separate limits: 8 MiB each for native code
and metadata, 16 MiB each for snapshots and compiler IR, a 16-job compilation
queue, one compiler worker and 1 second per compilation. These are resource budgets,
not a total process RSS cap. The native compiler must initialize successfully;
there is no fallback to Boa or an explicitly interpreter-only runtime. Unsupported
functions may still execute through the JIT's normal interpreter paths.
Script bodies, results and thrown values are excluded from action diagnostics.

| Field | Type | Default | Description |
|---|---|---|---|
| `timeout_ms` | u64 | 500 | Positive wall-clock budget for the complete action, excluding bounded queue residence |
| `inject_html_scripts` | bool | false | When true, extracts scripts from the HTML response body and executes them first |
| `scripts` | string[] | [] | Hardcoded JS snippets injected before the main code |

```yaml
- type: exec_js
  timeout_ms: 500
  inject_html_scripts: false
  scripts:
    - "function helper(x) { return x ^ 42; }"
```

Typical usage with Spys.one:
```yaml
- type: get_response_body
- type: exec_js
  timeout_ms: 500
  inject_html_scripts: true
- type: extract_variables
  pattern: "^([A-Za-z_][A-Za-z0-9_]*)=(\\d+)$"
  name: "@{1}"
  value: "{2}"
  on_duplicate: replace
```

### `unpack_packer`
Unpacks the deterministic Dean Edwards Packer format without executing JavaScript. The action
accepts only calls whose payload, radix, symbol count, dictionary, and `split` separator are
literals. A non-conforming or malformed value is discarded.

Radices from 2 through 62 are supported.

```yaml
- type: unpack_packer
```

---

## 12. Post-processing (`post_process`)

Transformations applied after extraction and sub-queries, in declaration order. The common HTTP query schema accepts them for `html`, `json` and `text`; HTML and JSON sub-queries also support them.

Tagged by `type` in snake_case.

### `project_json_relations`

Projects a JSON response array into an object. Required fields: `target` is the
`>`-separated output path; `pointer` is an RFC 6901 pointer (empty selects the
root); `key` and `relations` identify each row's string identifier and array of
string identifiers; `pattern` is a Rust regex applied to both. `template` is an
object containing strings, numbers, booleans, objects, string arrays or object
arrays. `values_field` and `pairs_field` name fields written in the template;
`from_field` and `to_field` name the pair fields. Matching identifiers and
non-self edges are deduplicated and sorted; edges whose destination is not a
published identifier are discarded. Invalid JSON or row shapes, unsupported
template values, and an empty resulting edge set fail the query. Use a JSON
query with `row_pointer: /` to apply the projection once to the whole response.

### `remove_fields`

Removes temporary fields from the current result after earlier processors used
them. Required `fields` is a list of `>`-separated paths. A missing path is ignored.
This query-level processor and the HTML group `post_build` operation have the same
name but run at different scopes.

```yaml
- type: remove_fields
  fields: [raw_html, internal > token]
```

### `sort_items`

Sorts an object group in place. All three fields are required:

| Field | Type | Meaning |
|---|---|---|
| `source` | string | `>`-separated path to the object group |
| `field` | string | Non-empty item field path, required even for `reverse` |
| `method` | string | `asc`, `desc` or `reverse` |

`reverse` reverses extraction order. `asc` and `desc` compare the first scalar
value of `field`, numerically when both parse as signed integers and otherwise
lexicographically. Missing values compare as empty strings. A missing source is
a no-op. Sort before `merge_items_by_field` when duplicate merging must preserve
this order.

```yaml
- type: sort_items
  source: episodes
  field: episode-number
  method: asc
```

### `group_items_by_header`

Turns a flat ordered group containing header rows into sections. It does not
sort the source. Header rows define labels and are not copied as entries.

| Field | Type | Required / default |
|---|---|---|
| `source` | string | Required: flat object group path |
| `target` | string | Required: output section group path |
| `is_header_field` | string | Required: boolean field marking a header |
| `label_field` | string | Required: header field holding the section label |
| `entries_field` | string | Optional; `entries` |
| `skip_fields` | string[] | Optional; `[]`; drop an item if any flag is true |
| `first_label` | string | Optional; without it, drop items before the first header |
| `remove_item_fields` | string[] | Optional; `[]`; strip these paths from copied entries |
| `remove_source` | boolean | Optional; `false` |

The output is an array of objects with `label` and the configured `entries_field`.
Empty sections are omitted. If no section is produced, the target is left
unchanged. `remove_source: true` removes the source even if no section is produced.

```yaml
- type: group_items_by_header
  source: flat_episodes
  target: seasons
  is_header_field: is_header
  label_field: title
  first_label: "Episodes"
  skip_fields: [is_advertisement]
  remove_item_fields: [is_header, is_advertisement]
  remove_source: true
```

### `zip_fields`

Materializes aligned child values as an explicit object array. `source` is a
`>`-separated path, traversing explicit parent arrays; `**` recursively visits
all descendant containers. `values_field` names the primary scalar child whose
value count defines the output length. Blank primary values are skipped.
Singleton siblings are broadcast; longer siblings use the same index, with a
missing value left empty rather than repeated. Nested maps are projected the
same way, and array scalar types become their scalar element types. Explicit
source items are materialized individually and concatenated in their original
order. Missing paths are ignored. Static queries do not run post-processors;
use a structured `value` directly for static collections.

```yaml
post_process:
  - type: zip_fields
    source: "** > streams"
    values_field: url
```

### `apply_actions_to_field`

Applies a normal action pipeline to all scalar values from one root field and writes the result to another root field.

| Field | Type | Description |
|---|---|---|
| `source` | string | Existing root field to read |
| `target` | string | Root field to create or replace |
| `output_type` | string (opt.) | Output type assigned to the target |
| `actions` | array | Non-empty action pipeline |

```yaml
- type: apply_actions_to_field
  source: encoded
  target: stream_url
  output_type: string[]
  actions:
    - type: base64_decode
    - type: json_extract_text
      path: /source
```

### `fetch_actions_to_field`

Fetches every URL in a root scalar field, then applies an action pipeline to each response and writes the combined values to a target field.

| Field | Type | Description |
|---|---|---|
| `source` | string | Root field containing request URLs |
| `target` | string | Root field receiving extracted values |
| `output_type` | string (opt.) | Output type assigned to the target |
| `request_actions` | array (opt.) | Actions applied to URLs before fetching |
| `actions` | array | Non-empty action pipeline applied to response bodies |

### `copy_item_fields`

Copies fields between every item of a root group. Source nodes are cloned, so
their values, output types, and nested structure are preserved.

| Field | Type | Description |
|---|---|---|
| `source` | string | Root group containing the items to update |
| `fields` | array | Non-empty list of source/target field mappings |

```yaml
- type: copy_item_fields
  source: players
  fields:
    - source: embed-link
      target: web-link
```


### `extract_regex_items`
Builds group items from repeated regex matches in a text field.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source field containing text to parse |
| `target` | string | Target group path |
| `target_field` | string (opt.) | Field path within each existing target item that receives the extracted items |
| `pattern` | string | Regular expression with capturing groups |
| `entries` | array | Definition of fields extracted from each match |

```yaml
- type: extract_regex_items
  source: "raw_html"
  target: "episodes"
  pattern: '<a href="(.*?)">(.*?)</a>'
  entries:
    - name: url
      type: string
      capture_group: 1
      actions:
        - type: resolve_url
          proxy: true
    - name: title
      type: string
      capture_group: 2
```

Each `entry` in `entries`:

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Output field name (supports `>`) |
| `type` | string (opt.) | JSON output type |
| `capture_group` | int (opt.) | Capture group index (1-based) |
| `actions` | array | Actions applied to the extracted value |

Matches are appended in extraction order. With `target_field`, each existing
explicit item in `target` receives its own copy of the matched items. If
`target_field` is omitted, matches are appended directly to `target`.

### `offset_items_field`
Copies a field from item `n + offset` into item `n`. It reads all values from
the original order and contents of each explicit item group. The copied node
keeps its output type.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Root group path |
| `nested_source` | string (opt.) | Group path within each source item. Offsets are applied separately within each nested group |
| `field` | string | Field path within the offset item |
| `target` | string | Field path within the current item |
| `offset` | integer | Relative index. Use `1` for the next item or `-1` for the previous item |
| `default` | string, number or boolean (opt.) | Literal fallback when the offset item or field is missing |
| `default_field` | string (opt.) | Root field path supplying the fallback |

Use at most one fallback option. If the offset field and fallback are both
unavailable, the target is left as-is.

```yaml
- type: offset_items_field
  source: players
  nested_source: chapters
  field: start
  target: end
  offset: 1
  default_field: duration
```

### `filter_items`
Filters items in a group by testing a scalar field with a regex.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field |
| `field` | string | Scalar field to test in each item |
| `pattern` | string | Regex: if `keep_matching: true`, keeps matching items |
| `keep_matching` | bool | `true` (default) = keep matches, `false` = keep non-matches |

```yaml
- type: filter_items
  source: "videos"
  field: "format"
  pattern: "mp4|hls"
  keep_matching: true
```

### `filter_fields`
Removes specific fields from items in a group when a condition field value matches (or does not match) a regex pattern.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field |
| `field` | string | Scalar field to test in each item |
| `pattern` | string | Regex applied to the condition field value |
| `keep_matching` | bool | `true` (default) = remove fields from matching items, `false` = remove from non-matching items |
| `remove` | string[] | List of `>`-delimited paths of fields to remove |

```yaml
- type: filter_fields
  source: "entries"
  field: "resourceType"
  pattern: "^PROGRAM$"
  keep_matching: true
  remove:
    - img/landscape > link
    - _internal_field
```

### `fetch_regex_items_from_items`
For each item in a group, makes an HTTP request, applies a regex on the response, and adds results to the target path.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field |
| `request_field` | string | Item field containing the URL to fetch |
| `request_template` | string (opt.) | URL template resolved from the source item's direct scalar fields and runtime query parameters |
| `request_actions` | array | Actions applied to the URL before the request |
| `request_headers` | array (opt.) | Headers attached to every request; same structure as the [`request_headers`](#request_headers) section |
| `request_method` | `get` or `post` (opt.) | HTTP method; defaults to `get` |
| `response_pointer` | string (opt.) | JSON pointer selecting response text before regex extraction |
| `target` | string | Target path for extracted items |
| `target_per_source` | boolean (opt.) | Append items below each source item instead of the root target |
| `pattern` | string | Regex template applied to the response body; runtime placeholders are resolved, and `{{name}}` renders `{value}` for a repetition quantifier |
| `entries` | array | Field definitions for extracted items |
| `response_pattern` | string (opt.) | Regex applied once to each complete fetched response |
| `response_entries` | array (opt.) | Fields extracted by `response_pattern` and copied onto every item extracted from that response |
| `copy_item_fields` | array | Fields to copy from source item to target item |

```yaml
- type: fetch_regex_items_from_items
  source: "episodes"
  request_field: "detail_url"
  request_actions:
    - type: resolve_url
  request_headers:
    - name: "Referer"
      actions:
        - type: format_text
          argument: "{base_url}/"
  target: "episodes>sources"
  pattern: '<source src="(.*?)" type="(.*?)">'
  entries:
    - name: url
      type: string
      capture_group: 1
    - name: format
      type: string
      capture_group: 2
  copy_item_fields:
    - source: "id"
      target: "episode_id"
```

### `pivot_items_by_index`
Reorganises aligned value lists into indexed items.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field |
| `target` | string | Target field |
| `values_field` | string | Field containing value lists |
| `nested_field` | string | Field within values_field to use as pivot |
| `nested_value_field` | string | Sub-field of the value to pivot |
| `sort_by` | string (opt.) | Sort field for resulting items |
| `copy_item_fields` | array | Fields to copy from source item |
| `copy_root_fields` | array | Root fields to copy |
| `promote_first_nested_fields` | array | Fields to promote from the first item |
| `copy_target_fields` | array | Fields to copy into the target item |
| `generated_fields` | array | Generated fields (`{}` is the one-based index; `{index0}` is the zero-based index) |

`ScraperFieldMapping` structure (for `copy_item_fields`, `copy_root_fields`, `copy_target_fields`):

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source path |
| `target` | string | Destination path |

`ScraperGeneratedField` structure:

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Field name |
| `type` | string (opt.) | JSON type |
| `format` | string | Template where `{}` = 1-based index and `{index0}` = zero-based index; runtime query placeholders are also resolved |

```yaml
- type: pivot_items_by_index
  source: "qualities"
  target: "sources"
  values_field: "values"
  nested_field: "format"
  nested_value_field: "url"
  sort_by: "height"
  generated_fields:
    - name: "label"
      type: string
      format: "Source {}"
  copy_item_fields:
    - source: "id"
      target: "item_id"
```

### `compute_items_field`
Computes a scalar field via a mathematical expression per item.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field |
| `nested_source` | string (opt.) | Group sub-field |
| `target` | string | Target field for the result |
| `expression` | string | Mathematical expression |
| `variables` | mapping | Variables available in the expression |

`ScraperComputedFieldVariable` structure:

| Field | Type | Description |
|-------|------|-------------|
| `path` | string (opt.) | Resolution path (default: variable name) |
| `scope` | enum | `auto` (default), `current`, `parent`, `root`, `params` |

```yaml
- type: compute_items_field
  source: "qualities"
  target: "height"
  expression: "{height} * 2"
  variables:
    height:
      path: "height"
      scope: current
```

Variable scopes:

| Value | Description |
|-------|-------------|
| `auto` (default) | Searches: current item → parent item → root → parameters |
| `current` | Currently processed item |
| `parent` | Parent item of `nested_source` |
| `root` | Query root node |
| `params` | Execution parameters |

### `derive_pagination`
Derives pagination metadata from extracted fields.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string (opt.) | Source field (optional) |
| `entries_field` | string | Field containing entries (default: `"entries"`) |
| `current_page_field` | string | Field containing current page (default: `"current_page"`) |
| `total_pages_field` | string (opt.) | Field containing total page count |
| `have_more_field` | string | Boolean "has more" field (default: `"have_more"`) |
| `next_value_field` | string (opt.) | Field containing next page value |
| `next_param` | string | Parameter name for next page (default: `"page"`) |
| `source_params_target` | string | Target field for source parameters (default: `"source_params"`) |
| `page_size_field` | string (opt.) | Field containing page size |
| `infer_from_full_page_field` | string (opt.) | Field to infer from full page |
| `remove_fields` | array | Fields to remove after derivation |

```yaml
- type: derive_pagination
  current_page_field: "page"
  have_more_field: "has_next"
  next_param: "page"
  remove_fields:
    - "page"
    - "has_next"
```

### `append_static_items`
Adds static items to a group, with optional deduplication.

| Field | Type | Description |
|-------|------|-------------|
| `target` | string | Target group field |
| `items` | array | List of items (each item is a string→string map) |
| `unique_field` | string (opt.) | Field used for deduplication |

```yaml
- type: append_static_items
  target: "links"
  items:
    - label: "Home"
      url: "{base_url}"
    - label: "Contact"
      url: "{base_url}/contact"
  unique_field: "url"
```

### `set_nested_fields`
Sets one or more fields on every item of a sub-array, using a static value, a
copy from a sibling field, or a hostname extraction optionally translated
through a lookup group.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Source group field containing items |
| `nested_source` | string | Sub-array field within each source item |
| `fields` | array | Field definitions to apply |

`ScraperNestedFieldDefinition` structure:

| Field | Type | Description |
|-------|------|-------------|
| `target` | string | Destination path (supports `>` for hierarchical paths) |
| `value` | string (opt.) | Static value to write (mutually exclusive with `copy_from` and `host_from`) |
| `copy_from` | string (opt.) | Source field to copy from the same item (mutually exclusive with `value` and `host_from`) |
| `host_from` | string (opt.) | Extracts the hostname from the URL in this sibling field (mutually exclusive with `value` and `copy_from`) |
| `lookup` | object (opt.) | Translates the `copy_from` or `host_from` value through a root group (not allowed with `value`) |

`ScraperNestedFieldLookup` structure:

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Root group field containing the lookup items |
| `key` | string | Scalar field read from each lookup item as the key |
| `value` | string | Scalar field read from each lookup item as the value |

When `lookup` is combined with `host_from`, the exact hostname is tried first,
then each parent domain (`video.example.org` → `example.org`). Unmatched values are
written unchanged. `copy_from` lookups use exact key matches only.

```yaml
- type: set_nested_fields
  source: "episodes"
  nested_source: "players"
  fields:
    - target: resolver > kind
      value: "stream-resolver"
    - target: resolver > target_id
      copy_from: web-link
    - target: name
      host_from: web-link
      lookup:
        source: "hosters"
        key: "host"
        value: "label"
```

### `merge_items_by_field`
Merges sibling items that share the same scalar field value. This is useful when
one logical row is repeated in the markup once per variant (for example one
episode block per language) and the variants only differ by the fields listed in
`merge_fields`.

| Field | Type | Description |
|-------|------|-------------|
| `source` | string | Group field containing the items to merge |
| `field` | string | Scalar field read from each item as the merge key |
| `merge_fields` | array (opt.) | Field paths appended from duplicate items into the first item of the same key |

Items are visited in extraction order. The first item of a key is kept as the
output item; later items with the same key append the nodes named by
`merge_fields`: scalar values are appended once (identical values are skipped),
child nodes are merged recursively, and nested item lists are concatenated.
Items without a value for `field` are kept unchanged. The merged group replaces
the source group and keeps its extracted order, so `sort_items` normally runs
before it.

```yaml
- type: merge_items_by_field
  source: "episodes"
  field: episode-number
  merge_fields:
    - players
    - lang
```

---

## 13. Output types (`type` / `ScraperOutputType`)

| YAML value | Description |
|------------|-------------|
| `string` | Character string |
| `number` | Number (integer or floating-point) |
| `boolean` | Boolean |
| `object` | JSON object |
| `string[]` | Array of strings |
| `number[]` | Array of numbers |
| `boolean[]` | Array of booleans |
| `object[]` | Array of objects |

A leaf with no extracted values serializes as `null`, including array-typed leaves. Scalar `string`, `number` and `boolean` declarations reject multiple extracted values. A blank scalar number renders as `null`; nonblank numbers must parse as an integer or finite float. Boolean parsing trims whitespace and ignores ASCII case, accepting `true`/`false`, `1`/`0`, `yes`/`no` and `y`/`n`; other spellings are errors. A declared `object` rejects multiple explicit object items. Conversion errors identify the affected output path. These rules describe serialization of the result tree, not extra YAML fields.


---

## 14. Output data model (`ScraperDataNode`)

The result of a query is a tree of nodes. Each node can contain:

- `values` — scalar values
- `children` — named sub-nodes (hierarchical paths)
- `items` — explicit items (arrays of objects)
- `output_type` — declared JSON type

Hierarchical paths are expressed with `>` in names:
```yaml
name: "media>images>poster"
```

This creates the structure:
```json
{ "media": { "images": { "poster": "..." } } }
```

The Rust API also provides non-mutating readers: `trimmed_value()` reads only
the first scalar and returns `None` when blank; `trimmed_values()` keeps all
nonblank trimmed direct scalars in order, including duplicates.
`first_child_value(name)` prefers a present direct child, even when valueless,
and uses the first explicit item's child only if the direct child is missing;
it returns a raw first scalar without interpreting path separators.
`trimmed_child_values()` reads only the first scalar of each direct child,
omitting absent/blank values without traversing items. These helpers change
neither YAML fields nor JSON rendering.

---

## 15. Complete example

```yaml
id: example-source
title: "Example Source"
description:
  fr: "Une source d'exemple complète"
constants:
  - name: base_url
    value: "https://www.example.com"
  - name: api_url
    value: "{base_url}/api"

http:
  mode: auto
  user_agent_profile: chrome

queries:
  # Static query for metadata
  - name: service_metadata
    scraper_type: static
    media_types: [metadata]
    entries:
      - name: name
        type: string
        value: "Example Source"
      - name: logo
        type: string
        value: "{base_url}/logo.png"
        actions:
          - type: resolve_url
            proxy: true

  # JSON query for search
  - name: search
    scraper_type: json
    base_url: "{base_url}"
    media_types: [movie, series]
    query_url: "{api_url}/search?q={query}&page={page}"
    row_pointer: "/results/*"
    entries:
      - name: id
        type: string
        pointer: "/id"
      - name: title
        type: string
        pointer: "/title"
      - name: type
        type: string
        pointer: "/type"
      - name: year
        type: number
        pointer: "/year"
      - name: poster
        type: string
        pointer: "/poster"
        actions:
          - type: resolve_url
            proxy: true
    sub_queries:
      - scraper_type: json
        context_pointer: "/results/*"
        target: "details"
        request_pointer: "/detail_url"
        request_actions:
          - type: resolve_url
        row_pointer: "/data/*"
        entries:
          - name: synopsis
            type: string
            pointer: "/synopsis"
          - name: duration
            type: number
            pointer: "/duration"
            actions:
              - type: normalize_duration
          - name: genres
            type: string[]
            pointer: "/genres/*"
    post_process:
      - type: derive_pagination
        current_page_field: "page"
        have_more_field: "has_next"
        next_param: "page"

  # HTML query for details
  - name: details
    scraper_type: html
    base_url: "{base_url}"
    media_types: [movie, series]
    query_url: "/program/{id}"
    row_selector: "main.content"
    entries:
      - name: title
        type: string
        selector: "h1.title"
        actions:
          - type: get_text
      - name: description
        type: string
        selector: "div.description"
        actions:
          - type: html_to_text
      - name: duration
        type: number
        selector: "span.duration"
        actions:
          - type: get_text
          - type: normalize_duration
      - name: thumbnail
        type: string
        selector: "meta[property='og:image']"
        actions:
          - type: get_attribut
            argument: content
      - name: images
        type: object[]
        selector: "img.gallery"
        entries:
          - name: url
            type: string
            actions:
              - type: get_attribut
                argument: src
              - type: resolve_url
                proxy: true
          - name: alt
            type: string
            actions:
              - type: get_attribut
                argument: alt

  # Text query (CSV)
  - name: episodes_csv
    scraper_type: text
    base_url: "{base_url}"
    media_types: [episodes]
    query_url: "/episodes.csv"
    row_delimiter: "\n"
    field_delimiter: ","
    entries:
      - name: id
        type: string
        field: 1
      - name: season
        type: number
        field: 2
      - name: episode
        type: number
        field: 3
      - name: title
        type: string
        field: 4
      - name: duration_min
        type: number
        field: 5
        actions:
          - type: ratio
            argument: 60
```

## 16. Service registration (`services.json`)

`server/services/services.json` is the bundled inventory entry point. It imports,
in order, the Stream, hoster, proxy, IP-country and translation manifests; Stream
retains its legal/dark/social imports. It expands to 53 distinct YAML files and 54
group registrations, including YouTube in catalogue and hosters. YouTube now defaults
to enabled in both groups; persisted activation choices still take precedence.
Tauri already bundles the complete
`server/services` directory at `services/`, including this root manifest.

Deploy the runtime and complete service tree together. For native trailer consumers,
also deploy the matching public frontend and producer YAML descriptors in the same
release. Existing per-group activation/parameter overrides remain authoritative;
new defaults do not replace saved choices. See the Stream
[delivery qualification](../dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026)
for the verified scope and remaining deployment checks.

Stream and standalone proxy/IP-country consumers now use this shared root inventory.
`ServiceInventoryConfig` declares the supported groups, their legacy manifest branches
and optional branch replacements. `ServiceInventory::discover` reads and hashes each
canonical YAML once per generation, then indexes ordered registrations by group.
Repeated references to the same file/group/default are merged. Conflicting defaults
for the same registration, or distinct files sharing an ID in a common group, produce
diagnostics naming both paths and their declaring manifests.

Raw definitions are shared through `Arc`. Identical file/effective-parameter combinations
also share the compiled collection within one aggregator. Different parameter overrides
compile separately. Provider snapshots share declarations while compiling against their
own system-proxy handles and retaining their independent runtime context.

The Stream manifest path override still replaces only the catalogue branch. Use
`StreamScraperBuildOptions::with_service_inventory_config` to supply a custom root,
including its supported branches; `with_services_config_path` remains the catalogue
branch override. A replacement must match an imported branch, otherwise loading that
group fails explicitly. Do not pass a complete inventory to a legacy single-group loader.
Custom manifests keep the existing `path`/`import` format and relative path rules.

Administration listings and source lookups discover a fresh generation and share
its group projections, including disabled sources and missing/invalid/conflicting
file diagnostics. `reload_all` also shares one immutable discovery generation per
configuration, including cached root-discovery failures, across all group validations
and the subsequent runtime construction.
Translation metadata uses the runtime inventory rather than rereading YAML. Required
Stream/hoster group errors prevent construction; optional translation/provider branch
failures remain attributed to those groups. Root-manifest read/JSON failures are fatal.
Initial Stream catalogue/default synchronization remains strict about missing catalogue
YAML, as do explicit direct-file loads. Ordinary manifest runtime loading skips missing
files with diagnostics.

Reload adapters may declare `shared_reload_scope(group)` and implement
`rebuild_validated_groups(groups)` to publish one atomic replacement for all groups
sharing a runtime. Independent adapters retain the legacy single-group hook by default.
The coordinator validates every group first, serializes reload requests, invokes each
runtime batch once and reports a shared failure for all groups whose runtime is retained.
`ValidatedReloadGroup::inventory` carries the exact immutable generation to compile;
reconstruction must use it instead of rereading files. Stream groups catalogue, hosters,
proxy/IP-country and translation together; a validation or enabled-query conversion
failure, including in an optional branch, leaves its whole previous generation active.
Startup keeps optional-branch tolerance. Parameter, activation, credential and cache
identities remain qualified by group/source, even when a definition is shared.

Place service YAML under `server/services/<group>/`. A group's `services.json`
is a JSON array. Each entry declares exactly one of `path` or `import`.

```json
[
  {"path": "example.yaml", "enabled": true},
  {"import": "other-sources/services.json"}
]
```

| Entry | Fields and behavior |
|---|---|
| Source | Required `path` string; optional `enabled` boolean, default `true`; nonempty `parameters` overrides are rejected; move defaults into YAML |
| Import | Required `import` string naming another JSON manifest |

Paths are relative to the manifest that declares them. Imports expand recursively
in depth-first declaration order. Repeated or cyclic manifest imports are recognized canonically and skipped
with a warning. Invalid or missing JSON manifests are errors. Missing YAML files
are skipped with a warning; other file access errors fail loading. Keep all paths
valid rather than relying on that skip behavior.

An administrator activation override takes precedence over the manifest's
`enabled`. Disabled YAML files are still read and deserialized into the raw
schema before activation is checked; they must remain valid. Identity, group and
multitype query-name validation also precede activation. Full semantic conversion
is performed for enabled files. Missing persisted activation states are synchronized
from valid group registrations without replacing existing administrator choices.

Manifest parameter overrides are retired and rejected with a contextual migration error.
Administrator values override YAML editable defaults before dependency resolution and query
conversion. Runtime query inputs retain their existing precedence. Rebuild the runtime after
editing configuration so dependent constants and URLs are recomputed.

## 17. Execution and output checklist

- HTTP queries require `name`, `scraper_type`, `base_url`, `query_url`, `entries`
  and their type-specific row locator. Static queries require `name`,
  `scraper_type: static` and `entries`, without HTTP URLs.
- Resolve defaults and runtime inputs, then parameter mappings, URLs, headers and
  body; fetch; preprocess; parse; extract fields and nested groups; run sub-queries;
  apply ordered post-processors; merge query rows. `result_item_field` finally
  promotes the selected group's objects into separate result rows.
- `pre_process`, `post_process`, actions and entries are local ordered pipelines;
  HTTP inheritance does not automatically copy those pipelines to children.
- `select` defaults to `all`. A scalar with several extracted values fails JSON
  conversion. Use `first` deliberately or declare the matching array type.
- A `>` in a field name creates nested objects. A `/` in a field name is literal:
  `img/poster > link` produces `{"img/poster":{"link":"..."}}`.
  JSON pointers use `/`; result-tree paths use `>`; CSS selectors use CSS syntax.
- Empty leaf values render as `null`, even for declared arrays. Do not treat
  `null`, `[]`, an absent field and a failed request as interchangeable.
- Template interpolation does not automatically URL-encode or JSON-escape arbitrary
  strings. Use inputs documented by the owning service, such as encoded
  `search_terms` or JSON-escaped `search_query_json`.
- Unknown YAML fields may be ignored by deserialization. A file that loads may
  contain a misspelling with no effect. Use only the documented keys.
- A query name absent from a collection produces no rows through collection
  execution. Do not advertise a capability just because the caller accepts its name.
- Validate the JSON result as well as loading. Structural validation cannot prove
  that a remote site is available, its response still matches, or its media plays.

### Offline body measurement

The Rust APIs `ScraperQueryCollection::measure_query_body` and
`ScraperAgregator::measure_query_body_on_source` reuse execution's parameter,
URL and body construction, including `request_body_actions`. They return only
the root POST body byte count, without HTTP or exposing credentials, and reject
static/non-POST queries or multiple root URLs. This adds no YAML field.


### Loaded YAML identity

The runtime exposes the hash of the exact loaded YAML bytes separately from
the effective source identity that includes editable parameter overrides.
Existing Scrapyfy cache fragments continue to use the effective identity;
consumers that explicitly need the file-only hash can request it separately.
This adds no YAML schema field.

## Optional enrichment and interval processing

Sub-queries in `sub_queries`, including entry sub-queries, accept `optional: true` (default `false`). A primary named query cannot be optional. Only errors from an explicitly optional subtree are recovered; primary fetch, required sub-query and root post-processing errors remain failures. Effective HTTP settings, including `error_on_statuses`, inherit through nested entries and their sub-queries; explicit child overrides retain priority.

```yaml
- name: programs
  type: object[]
  nullable: false
  pointer: /guideUrl
  sub_queries:
    - scraper_type: json
      optional: true
      row_pointer: /
      entries:
        - name: programs
          type: object[]
          pointer: /programs/*
          entries:
            - {name: key, type: string, pointer: /id}
            - {name: title, type: string, pointer: /title}
            - name: start
              type: number
              pointer: /start
              actions:
                - {type: get_date, format: unix_timestamp, timezone: GMT}
```

Optional fetching stages its output before merging it into the parent. Failure preserves the base objects and their declared empty arrays. Correlated source/operation/sub-query diagnostics are returned through the aggregation envelope's `errors`; direct collection calls retain the successful rows and log recoverable diagnostics. The total optional-fetch budget is eight seconds per source execution, starting at its first optional fetch, with at most two concurrent optional HTTP fetches and a 10,000-slot subtree budget (explicit array items, rows and repeated scalar slots). There is no automatic page traversal: providers must bound their pagination, batches and date segments in YAML. A timeout does not turn a failed primary collection into a successful empty list.

`nullable` declarations are reapplied after post-processing so generated items, including `append_static_items` results, receive the same required empty fields as fetched items. Static object entries can also declare child `entries` to apply field defaults to each static object. Empty arrays never gain a fabricated item.

Queries containing optional dependencies, `join_items` or `normalize_intervals` fetch their dependencies before comparing a deterministic validator of the final result. An unchanged root HTTP ETag alone cannot skip guide retrieval. The rendered result, source YAML hash and existing per-execution cache identity govern conditional reuse; window parameters remain part of that identity. An execution with recoverable errors emits no validator and invalidates a previously cached successful result, preventing an old guide from replacing the empty fallback. Other queries retain their root-validation path. Unvalidated rows prevent the aggregate 304 shortcut; no functional guide TTL is added.

### `extract_json` pre-processing

This existing `pre_process` list also accepts a JSON-literal extraction step:

```yaml
pre_process:
  - type: extract_json
    start: 'window.__data ='
    pointer: /cache
    decode_string: false
```

`start` is a literal marker before the first JSON value; omitted or empty means the beginning of the response. A JSON parser decodes the first value, including escaped quotes and nested braces, without executing surrounding JavaScript. `pointer` is an optional JSON Pointer (default empty, selecting the decoded root). `decode_string: true` explicitly parses a selected JSON string as another JSON document. Missing markers/pointers, malformed JSON, non-string input for `decode_string`, and responses exceeding 8 MiB fail with context. These settings are local to the preprocessing action; they do not enable React Server Components decoding or change `extract_next_data`.

### `join_items`

Performs a left join between two extracted object arrays. All fields below are required:

```yaml
post_process:
  - type: join_items
    source: entries
    key: link
    enrichment: guide
    foreign_key: channel
    target: programs
```

`source` and `enrichment` are `>`-delimited paths. `key` and `foreign_key` are literal direct field names on the respective items; `target` is the direct array field on each base item. Matching enrichment objects are appended without creating channels or removing unmatched base items. Declare `target` with `nullable: false` in the base entries to guarantee its empty-array representation. Keep this join inside one provider execution; never join different providers by a channel identifier alone.

### `normalize_intervals`

Validates, deduplicates, sorts and restricts a nested interval array. All fields below are required:

```yaml
post_process:
  - type: normalize_intervals
    source: entries
    nested_source: programs
    title: title
    key: key
    start: start
    end: end
```

`source` is a `>`-delimited path of base items. The other settings are direct field names. Runtime `start` and `end` parameters must be integral Unix seconds, ordered, with a span of at most 604800 seconds. Each interval requires a nonblank title and valid integral start; a supplied end must be valid and strictly later. An empty extracted end is removed as unknown, never replaced with zero or the next interval's start. Known ends use intersection with the half-open window; intervals without a known end are retained only when their starts lie inside the window. Duplicate keys are removed within each base item, falling back to start time when no key exists, and retained starts/ends render as JSON numbers. Invalid and out-of-window intervals are removed without removing their base item. Use date actions before this processor; it never infers milliseconds or source timezones.
