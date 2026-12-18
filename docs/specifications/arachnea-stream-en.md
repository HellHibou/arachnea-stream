# arachnea-stream YAML format specification

Declare `service_types: [arachnea-stream]` at the YAML root. The bundled
`services/services.json` inventory imports the existing group manifests; explicit
service types determine registration independently of the directory. Legacy YAML
without this field inherits the configured manifest branch group. Discovery,
identity and multitype rules are described in the [common specification](arachnea-scrapyfy-en.md#16-service-registration-servicesjson).

## 1. Overview

An arachnea-stream collection declares a streaming source (legal platform or
alternative catalogue). Each source defines named queries that produce
structured catalogue data — home pages, categories, search results, entry
details, episodes, and live channels.

These queries produce the catalogue and player data exposed by the backend.
The YAML must shape the response into the structures described below.

This document only describes fields and conventions specific to the stream
format. The general structure of a YAML file (`id`, `constants`, `parameters`, `http`,
`queries`, `entries`, `actions`, `shared`, etc.) is documented in
[the common YAML specification](arachnea-scrapyfy-en.md).

---

## 2. Collection structure

YAML files are organised in thematic subdirectories:

```
services/arachnea-stream/
├── services.json                 # Source registration and activation defaults
├── legal-stream/                 # Legal platforms
│   └── example-source.yaml
└── dark-stream/                  # Alternative catalogues
    └── example-catalogue.yaml
```

### 2.1 Constants, parameters and HTTP configuration

Each source defines YAML-owned `constants` and administrator-editable `parameters`
with labels, defaults and editor contracts (URLs, country selection). Use HTTP
mode `direct` for direct requests or `auto` for automatic challenge handling.

```yaml
http:
  mode: direct
  user_agent_profile: firefox
```

---

## 3. Standard queries

Implement only supported capabilities. The catalogue and player-discovery queries are:

| Query name | Type | Description |
|---|---|---|
| `service_stream_metadata` | `static` | Service metadata (name, logo, themes) |
| `load_home` | `json` / `html` | Home page (categories, sections, banners) |
| `get_category` | `json` / `html` | Content filtered by channel/category |
| `get_section` | `json` / `html` | Paginated section (list of entries) |
| `get_banners` | `json` / `html` | Promotional banner payload loaded from a home banner link |
| `search` | `json` / `html` | Search with filters |
| `get_entry` | `json` / `html` | Entry detail (programme) |
| `get_recommendations` | `json` / `html` | Deferred entry recommendations (see 5.7.2) |
| `get_season` | `json` / `html` | Season episodes |
| `get_players` | `json` / `html` | Deferred player list |
| `resolve_stream` | `json` / `html` / `text` | Optional source-owned extraction, selected through `scraper-query` |
| `list_lives` | `json` / `html` | List of live channels |
| `get_live` | `json` / `html` | Live channel detail (player) |

Commands producing a global ETag participate in conditional validation on both
transports. REST answers them with `Cache-Control: private, no-cache` and
`Vary: Cookie`, so the browser's private cache stores the response, replays
`If-None-Match` on the next load and resolves `304 Not Modified` with the cached
body without involving the application. Responses without a validator keep
`no-store`. Tauri IPC has no HTTP cache: the native client sends the validator
in the reserved `arachneaEtag` invoke field and receives a conditional reply
under `__arachnea_conditional_reply` with `etag`, `not_modified` and `value`.
Commands without a validator keep returning their bare payload.

---

## 4. Media types

Sources declare their media types via a `shared` section with a YAML anchor:

```yaml
shared:
  media_types_my_source: &media_types_my_source
    - collection
    - video/movie
    - video/show/serie
    - video/show/anime
    - video/show/documentary
    - video/show/sport
    - video/show/other
    - video/news
    - video/live
    - images/manga
    - images/webtoon
```

Type hierarchy:

| Type | Description |
|---|---|
| `collection` | Collection / category |
| `video/movie` | Movie |
| `video/show/serie` | TV series |
| `video/show/anime` | Anime / cartoon |
| `video/show/documentary` | Documentary |
| `video/show/sport` | Sports |
| `video/show/kids` | Children |
| `video/show/other` | Other show type |
| `video/news` | News / magazine |
| `video/live` | Live TV |
| `video/other` | Unclassified video |
| `images/manga` | Manga / scan |
| `images/webtoon` | Webtoon |

`media_types` on a query declares backend selection/filtering capabilities; it
is distinct from the output `media-type` used to route each card. Declare
`collection` for queries that return collections.

---

## 5. Output data structures

### 5.1 Service metadata — `service_stream_metadata`

Static query. Each source returns exactly one row.

```yaml
- name: service_stream_metadata
  scraper_type: static
  entries:
    - name: id
      type: string
      value: "{service_id}"
    - name: title
      type: string
      value: "{service_title}"
    - name: logo
      type: string
      value: "{service_logo}"
    - name: description
      type: object
      value: "{service_description}"
    - name: metadata
      type: object
      value: "{service_metadata}"
    - name: search_themes
      type: string[]
      value:
        - "Action"
        - "Comedy"
        - "Drama"
```

| Field | Type | Required | Description |
|---|---|---|---|
| `id` | `string` | yes | Unique source identifier (e.g. `example-source`) |
| `title` | `string` | yes | Display name (e.g. Example Source) |
| `logo` | `string` | yes | Logo URL |
| `description` | `object` | yes | Multilingual description (e.g. `{ fr: "…", en: "…" }`) |
| `metadata` | `object` | no | YAML-root service tags, or `{}` |
| `category_url_patterns` | `string[]` | no | JavaScript regex patterns that must match an entire public URL for direct lookup of a pinned category or its content |
| `search_themes` | `string[]` | no | List of available search filter themes |
| `themes` | `string[]` | no | Alias for `search_themes` |

The public `get_service` command adds `supported_queries: string[]` to each
metadata row, sorted from the loaded catalogue query registry and joined by the exact
`id`/collection name. Only Stream operations are exposed: `service_stream_metadata`,
`load_home`, `get_category`, `get_section`, `get_banners`, `search`, `get_entry`,
`get_recommendations`, `get_season`, `get_episode`, `get_players`, `resolve_stream`,
`list_lives` and `get_live`. Hoster recognition (`can_resolve_url`, `can_resolve_html`)
and internal helper queries remain private. This is not a manually maintained YAML field.
A multitype source contributes one catalogue row when its Stream role is enabled,
and none when only its hoster role is enabled. Searches also stay in the Stream group. An unmatched
metadata id receives an empty list; the source-home selector only lists rows
advertising `load_home`. Administratively disabled/unloaded sources are not
reactivated by discovery or request filters.

For a matching URL on a source that advertises `get_category`, custom homes
resolve the category by its source ID and `query_url`. Category content and
banners use `get_category`. A pinned section still resolves by its stable
section identity. Only declare patterns for stable public URLs that
`get_category` accepts without additional parameters. With no matching pattern,
the lookup follows the category path from `load_home`.

---

### 5.2 Home page — `load_home`

The public REST/Tauri command accepts an optional `sources: string[]` of exact
backend collection identifiers (not display names or category descriptors):

- `{}` keeps the existing all-loaded-sources behavior.
- `{"sources":[]}` returns `{"data":[],"errors":[]}` without provider calls or ETag.
- `{"sources":["example-source","example-catalogue"]}` executes only those sources; duplicates
  are removed and the selection is sorted.
- Explicit `null`, wrong JSON types and blank identifiers are rejected during
  deserialization. Identifiers are not trimmed or corrected.
- Unknown, disabled/unloaded or unsupported sources produce contextual entries
  in `errors`, with no fallback to all sources. Mixed selections preserve valid
  results. Explicitly filtered responses containing errors do not publish an
  ETag; unfiltered requests preserve the existing cache behavior.

REST uses `GET /api/load_home?sources=%5B%22example-source%22%5D` (JSON-encoded array).
Tauri uses `invoke('load_home', { sources: ['example-source'] })`. Omitting the field
differs from passing an empty array. The response shape and source provenance
remain unchanged; `get_category.sources` retains its descriptor-based meaning.

The public frontend uses `/sources` for an overview of the sources advertising
`load_home` and exposes `/source/:sourceId` for isolated source homes. The
sidebar `Accueil`/`Home` link always opens `/sources`, while `/` resolves the
profile's configured default home. It discovers metadata without loading every
provider home.
Source-home bookmarks are filtered by source; section preference writes use
`source:<encoded-source-id>:<legacy-key>` in the existing additive IndexedDB
store, with legacy styles as read-only fallback. Existing global preferences
and bookmarks are not migrated or reset.

`load_home` is the lightweight page-discovery query. When the upstream API
provides separate endpoints for banner payloads, category content, or section
items, it should return their links rather than eagerly fetching and embedding
their full contents. The frontend then calls `get_banners`, `get_category`, or
`get_section` on demand.

**Do not use YAML `sub_queries` in `load_home` to enrich every banner, category,
or section when one of these standard queries can load the same payload.** That
pattern turns a single home request into N+1 requests, increases cache and
provider load, and delays first-page rendering. Use `sub_queries` only when no
dedicated stream query can represent the follow-up contract.

Structure produced by each source:

```yaml
- name: load_home
  scraper_type: json
  entries:
    - name: categories        # Channel filters
      type: object[]
      entries:
        - name: key
          type: string
        - name: label
          type: string
        - name: link
          type: string
        - name: request > query_url
          type: string

    - name: sections          # Content rails
      type: object[]
      entries:
        - name: label
          type: string
        - name: link
          type: string
        - name: entries       # Entry/category/live cards
          type: object[]
          entries: [ … ]
        - name: subsections   # Optional selectable rails
          type: object[]
          entries:
            - name: key
              type: string
            - name: label
              type: string
            - name: entries   # Entry/category/live cards specific to this subsection
              type: object[]
              entries: [ … ]

    - name: banners           # Promotional banners
      type: object[]
      entries:
        - name: key
          type: string
        - name: title
          type: string
        - name: description
          type: string
        - name: image
          type: string
        - name: logo
          type: string
        - name: link
          type: string
        - name: web-link
          type: string
```

#### Category

| Field | Type | Description |
|---|---|---|
| `key` | `string` | Category identifier (e.g. `news`, `sports`, `all`) |
| `label` | `string` | Display name (e.g. `News`, `Sports`, `Full catalogue`) |
| `link` | `string` | URL or path for subsequent calls |
| `description` | `string` | Optional description |
| `request > query_url` | `string` | API URL for `get_category` |
| `request > channel` | `string` | Channel identifier for parameters |
| `request > channel_label` | `string` | Channel name |
| `request > page_size` | `number` | Page size |
| `request > source` | `string` | Source identifier for `get_category` |

For a lazy category, `request > query_url` is the category endpoint consumed by
`get_category`. `request > name` (or `request > source`) must identify the
source that owns that endpoint.

Each row in `get_category.data` can return a `channel` object beside `banners`,
`categories`, and `sections`. It uses the same `name` and `logo` fields as
`get_entry`. `name` identifies the channel and `logo` is an optional image URL.
The client reads the channel after loading the response for the current route.
The top bar uses the channel when all rows agree on its identity. When no
channel is available, it uses the owning service identity for a single service.
The channel name remains visible if its logo is absent or fails to load.
Category URLs carry the label, source requests, and optional origin paths.

#### Section

| Field | Type | Description |
|---|---|---|
| `label` | `string` | Rail title (e.g. `Latest additions`, `Trending`) |
| `key` | `string` | Source-owned persistent rail identity, independent of its title |
| `entries` | `object[]` | Entry, category or live cards (see next section) |
| `link` | `string` | URL for `get_section` (pagination) |
| `next_url` | `string` | Optional URL for the next page, used after inline items have loaded |
| `subsections` | `object[]` | Optional selectable rails below the parent section |

For a lazy section, emit `link` even if `entries` is initially absent or empty.
`get_section` receives this link and the requested one-based page number. Do
not prefetch every section's entries in `load_home` with a `sub_query`.

New rail identity mappings use `key: rail:<provider-id>` for JSON and HTML.
Use the provider's rail/container id, never a media item id, title, array index,
or randomly generated slider id. One fixed category-content rail may use
`rail:category-content`, scoped to its category block. Existing published keys
remain unchanged to avoid invalidating references. Source scope comes from the
parent scraper row. Keep descriptor fallbacks when available for rails without
persistent container IDs. Treat label references as fragile.
Provider ids can change when a rail is replaced; missing references require
repair, not matching to a similar title.

A subsection contains a stable `key`, a `label`, `entries`, and may carry the
same pagination fields as a section (`link`, `next_url`, `current_page`, `have_more`).
Entries from distinct subsections are never flattened or combined: multi-source
aggregation merges them by `key` beneath their parent section. The frontend
renders one active rail at a time and composes its title from the section and
subsection labels.

#### Banner collection

`load_home` and `get_category` can return the same banner collection.

| YAML output path | Type | Description |
|---|---|---|
| `banners > entries` | `object[]` | Inline banner records. A plain `banners` array also supplies inline records. |
| `banners > link` | `string` | Deferred lookup passed to `get_banners`. It can accompany inline entries. Use `get_banners` for deferred data to keep it off the initial request. |
| `banners > source` | `string` | Collection source ID. It defaults to the enclosing row's source and is used for the deferred request and inherited by entries. |

Inline and deferred category banners use the row's `channel.logo` for the
provider logo slot. Missing or failed channel images fall back to the service logo.

#### Banner entry

| YAML output path | Type | Description |
|---|---|---|
| `key`, `id` | `string` | Optional stable ID. `id` takes precedence over `key`. |
| `source` | `string` | Optional source ID overriding the collection source. Legacy records can supply `source > name`. |
| `title`, `subtitle`, `description` | `string` | Main title, secondary text and description. |
| `image` | `string` | Artwork displayed behind the banner content, including during playback. Aliases are `image_url` and `imageUrl`. |
| `logo` | `string` | Optional logo for the featured content, displayed separately from the collection branding. |
| `media-type`, `request` | `string` or `string[]`, `object` | Use the MediaItem routing contract in section 5.3. Categories use `request > query_url` and live targets use `request > channel`. |
| `link` | `string` | Internal entry URL. The client also reads `entry_url` and `entryUrl`. |
| `web-link` | `string` | Public URL. The client also reads `web_url` and `webUrl`. |
| `video-kind` | `object` | Optional playback descriptor. In a query definition, use nested entries or paths such as `name: video-kind > kind`. |
| `video-kind > kind` | `string` | `video` limits playback to the banner. `trailer` also allows page-background playback when that setting is enabled. |
| `video-kind > url` | `string` | Optional direct playback URL. The client also accepts the top-level `video_url`, `videoUrl` and `video` aliases. |
| `video-kind > image` | `string` | Optional poster for the player area. It can display while a source resolves, before native playback, while an embed loads and while an embed is paused. |
| `players` | `object[]` | Optional resolver-based playback. The first player with a nonblank `resolver > kind` and `resolver > target_id` supplies the descriptor. |
| `players > resolver > kind`, `players > resolver > target_id` | `string` | Registered resolver ID and its target. |
| `players > resolver > source` | `string` | Optional source collection ID for a source-scoped resolver. |
| `players > resolver > proxy > countries` | `string[]` | Optional country hints for resolution (see section 5.10). |
| `players > resolver > proxy > rewrite_manifest_urls` | `string` or `boolean` | Optional flag that enables absolute HLS URL rewriting (see section 5.10). |

Banner navigation uses the same media-type registry as section cards. Video
banners explicitly emit `media-type: video` (or an existing video subtype) and
an entry `link`; category banners emit `media-type: collection` and
`request > query_url`, preserving the provider page type. A public `web-link`
does not replace the category request. Legacy banners without a media type
retain entry navigation. When an upstream action can target either a catalogue
page or a video, classify the destination from the response evidence and emit the
matching normalized request or entry link. Keep public `web-link` navigation
separate from API request descriptors. Give each extracted grid a usable section
title so the untitled-section filter does not discard it.

A usable direct URL takes precedence over `players`. With a resolver, the
frontend calls `get_stream` on demand. Older responses can use a string
`video-kind`. The general fallback for a missing or unrecognized kind is
`trailer`. Set the kind explicitly in newly authored banners. A full video can
still contribute its artwork to an image background.

A banner renders when it has a title, artwork, logo, video URL, player poster
or usable resolver descriptor. It shows a navigation button when its fields
resolve to a valid route. For a channel banner, the YAML can use the channel
name as the title and add a featured video's title as the subtitle, its preview
as the player poster and its entry URL as the navigation target. A live banner
can use the same fields and a live target. The YAML selects the video to play,
including any fallback from a live broadcast to a recording.

Example payload emitted by `get_category`.

```yaml
channel:
  name: "Example Studio"
  logo: "https://images.example.org/studio.png"
banners:
  entries:
    - key: studio-feature
      title: "Example Studio"
      subtitle: "Behind the scenes"
      image: "https://images.example.org/studio-cover.jpg"
      media-type: video
      link: "https://example.org/videos/42"
      video-kind:
        kind: video
        image: "https://images.example.org/videos/42-poster.jpg"
        url: "https://media.example.org/videos/42.mp4"
```

---

### 5.3 MediaItem object (catalogue entry)

Content presentation used in home/category rails, subsections, search,
recommendations, banners and live lists. Each card's `media-type` selects its
page through the single frontend registry
`front/public-app/src/services/mediaRouting.ts`:

| Type | Route | Backend operation |
|---|---|---|
| `collection` | `category` | `get_category` |
| `video/live` | `entry-details` | `get_entry` |
| `video` or `video/*` | `entry-details` | `get_entry` |
| `audio` / `audio/*`, `images` / `images/*` | `entry-details` | `get_entry` (temporary compatibility) |

Audio and image content do not yet have dedicated views; this mapping does not
provide complete support for those formats. Type identifiers are trimmed,
lowercased and deduplicated. `video/live` uses the ordinary video entry view.
Family matching respects `/` boundaries. Multiple types resolving to the
same handler are accepted; incompatible combinations such as `collection` plus
`video/movie`, unknown explicit types and invalid non-string types leave the card
non-openable, with a normalization diagnostic for unsupported/conflicting types.
Absent/null/empty types preserve legacy entry navigation, including old bookmarks.
Incomplete collection/live targets never fall back to `get_entry`.

A collection requires `title`, a source (emitted or inherited), and
`request.query_url`. Additional string-valued `request` parameters are preserved;
`request.name` or `request.source` can override the inherited source. `link` cannot
replace the category descriptor. Normalized collections retain their raw types
and request, clear media-only metadata, and have no entry URL. Their artwork uses
the existing thumbnail stack. Deduplication uses the operation and full category
source descriptors. Category-strip selections use this same registry.

Catalogue live videos from `load_home`, `get_category`, `get_section`, search,
recommendations and banners require a `link` accepted by `get_entry`, just like
other videos. `request.channel` does not select the dedicated live view.

The Directs navigation entry still loads `list_lives`. Only this list and restored
live routes create explicit live targets for `get_live`, using a source and
`request.channel` or the legacy opaque `link`. These targets retain a live
descriptor and an internal opaque link; deduplication uses the source and live
identifier. Duration/price labels are cleared for this dedicated view.
Restored live routes call `get_live` immediately, independently of `list_lives`
availability or completion. Optional title, artwork, description and public URL
are retained in the existing v1 live route; older source/channel-only links remain
valid. Late list/selection/stream responses cannot replace a newer target.

Native links and selection events use the same route builder, including search,
recommendations and banners. Deferred/paginated rails, merged subsections and
custom homes preserve media types and targets. Rail descriptors still select
`get_section`; no separate card-kind or section-kind field is used. Existing route
versions and saved custom-home references require no migration. Future supported
media families register their destination and presentation in the same registry.

```yaml
entries:
  - media-type: collection
    source: example-source
    title: "Example category"
    request:
      query_url: "https://example.org/category/1"
  - media-type: video/movie
    source: example-source
    title: "Example movie"
    link: "https://example.org/movie/1"
  - media-type: video/live
    source: example-source
    title: "Example live event"
    link: "https://example.org/live/event-1"
```

| YAML field | YAML type | Required | Description |
|---|---|---|---|
| `source` | `string` | yes for an openable card | Source identifier. It must be emitted by YAML on each `MediaItem`, or on its enclosing result row so the frontend can inherit it. It is not automatically injected for every response shape. |
| `title` | `string` | yes | Main title |
| `title/alt` | `string` | no | Alternative title |
| `link` | `string` | for entry cards | Internal URL for `get_entry` |
| `request` | `object` | for category cards | String-valued target parameters: `query_url` for a category; `channel` may identify a channel in `list_lives` |
| `web-link` | `string` | no | Public content URL |
| `description` | `string` | no | Synopsis / description |
| `media-type` | `string` or `string[]` | for typed navigation | Routing type (e.g. `collection`, `video/live`) and media subtype (e.g. `video/show/serie`). Custom `video/other/<label>` and `video/show/other/<label>` forms display their label directly in the frontend. |
| `duration` | `number` or numeric `string` | no | Formatted duration |
| `release-date` | `string` | no | Publication date (`YYYY-MM-DD`) |
| `expire` | `string` | no | Expiration date |
| `year` | `number` | no | Production or copyright year |
| `theme` | `string[]` | no | Genres / themes |
| `lang` | `string[]` | no | Available languages |
| `audio` | `string[]` | no | Alias for `lang` |
| `language` | `string[]` | no | Alias for `lang` |
| `label` | `string` | no | Substitution label (title fallback) |
| `rating` | `number` | no | Rating / score |
| `price` | `string` | no | `free`, `premium` or `<amount> <CURRENCY>` such as `2.99 EUR`; unknown formats are ignored |
| `episode > label` | `string` | no | Episode label on cards |
| `season` | `string` | no | Season |
| `tags` | `string[]` | no | Tags |
| `key` | `string` | no | Identifier for live channels |
| `img/poster > link` | `string` or `string[]` | no | Poster URL(s) |
| `img/portrait > link` | `string` | no | Portrait URL |
| `img/landscape > link` | `string` | no | Landscape URL |
| `img/preview > link` | `string` | no | Preview URL |
| `img > link` | `string` | no | Generic image fallback |
| `img/logo > link` | `string` | no | Logo URL |

> **Note**: Runtime parameter `{source}` does not automatically create an output
> field. Emit `source` explicitly on cards or their enclosing result row,
> especially for `search`, so that the frontend can open the result.

---

### 5.4 Category page — `get_category`

Follows the structure of `load_home` (categories + sections). Sections
contain `entries` (entry/category/live cards) and pagination metadata:

```yaml
- name: get_category
  entries:
    - name: categories   # Same categories as load_home
    - name: sections     # Paginated rails
      entries:
        - name: label
        - name: link
        - name: current_page
        - name: total_pages
        - name: page_size
        - name: total
        - name: entries   # Entry/category/live cards
    post_process:
      - type: compute_items_field
      - type: derive_pagination
```

`get_category` is the on-demand counterpart of a category emitted by
`load_home`. It receives the category descriptor through `request` fields,
including `request > query_url`, and should fetch the category payload itself.
Do not prefetch every category in `load_home` through `sub_queries`.

A source can discover channel and thematic navigation from its upstream menu.
Map each destination to the appropriate category or live target, retain available
channel artwork and defer paginated content loading to the matching query.

---

### 5.5 Paginated section — `get_section`

Returns a list of entry, category or live cards with pagination. It is the on-demand counterpart of
a section emitted by `load_home`: the backend receives the section `link` and
the requested one-based `page` value.

| YAML field | Type | Description |
|---|---|---|
| `current_page` | `number` | Current page number |
| `have_more` | `boolean` | Whether more pages exist |
| `next_url` | `string` | Optional URL passed to `get_section` for the next page; initial `link` remains stable |
| `total_pages` | `number` | Total number of pages (consumed by `derive_pagination`) |
| `page_size` | `number` | Page size |
| `infer_have_more_from_full_page` | `boolean` | Infer `have_more` from a full page |
| `entries` | `object[]` | Typed entry, category or live cards |

Pagination is typically computed via the `derive_pagination` post-processor:

```yaml
post_process:
  - type: derive_pagination
    total_pages_field: total_pages
    page_size_field: page_size
    remove_fields:
      - total_pages
      - page_size
```

### 5.5.1 Promotional banners — `get_banners`

Returns a `banners` array of banner entries (see section 5.2) for the
`banners > link` emitted by `load_home` or `get_category`. The backend exposes
the link to YAML as both `{query_url}` and `{link}`.

```yaml
- name: get_banners
  scraper_type: json
  base_url: "{base_url}"
  query_url: "{query_url}"
  row_pointer: /
  entries:
    - name: banners
      type: object[]
      pointer: /items/*
      select: all
      entries:
        - name: key
          type: string
          pointer: /id
        - name: title
          type: string
          pointer: /title
        - name: image
          type: string
          pointer: /image
```

Use `get_banners` rather than a `load_home` `sub_query` whenever banner data
has its own endpoint or is expensive to assemble. This keeps initial home
navigation fast and lets banner data use its own client-cache lifetime.

---

### 5.6 Search — `search`

Similar structure to `get_section`:

| YAML field | Type | Description |
|---|---|---|
| `source` | `string` | Source (injected) |
| `current_page` | `number` | Current page |
| `total_pages` | `number` | Total pages |
| `have_more` | `boolean` | Continuation indicator |
| `entries` | `object[]` | MediaItem objects |

The command request accepts `query`, `page`, `mediaTypes`, `themes`,
`sourceParams` and `services` (also accepted as `sources`). `services` is a
list of source ids; an empty or omitted list searches every enabled source,
which is the frontend's "all services" choice. Requested ids that are unknown,
disabled or do not implement `search` are reported as execution errors and
excluded; the command returns an empty result when no id remains. For pages
after the first, the selection is intersected with the sources returned by
the previous page's `sourceParams`.

Available execution parameters:

| Parameter | Description |
|---|---|
| `{search_query}` | Raw query string (encoded) |
| `{search_terms}` | Search terms (alias) |
| `{search_query_json}` | Query formatted for JSON |
| `{media_types}` | Filtered media types |
| `{media_type_filter}` | Filter formatted for URL |
| `{themes}` | Selected themes |
| `{themes_filter}` | Themes formatted for URL |
| `{page}` | Page number |
| `{page_index}` | `page - 1` |

Parameter mappings (`query_param_mappings`) translate internal media types
and themes to URL parameters:

```yaml
query_param_mappings:
  - target_param: media_type_filter
    source_param: media_types
    item_suffix: "&"
    values:
      video/show/anime: "type%5B%5D=Anime"
      images/manga: "type%5B%5D=Scans"
```

---

### 5.7 Entry detail — `get_entry`

Returns a single object with full programme metadata.

| YAML field | Type | Description |
|---|---|---|
| `title` | `string` | Title |
| `title/alt` | `string` | Alternative title |
| `description` | `string` | Synopsis |
| `media-type` | `string[]` | Media type |
| `link` | `string` | API link |
| `web-link` | `string` | Public link |
| `channel` | `object` | Optional channel attribution (see below) |
| `channel > name` | `string` | Display name of the channel |
| `channel > logo` | `string` | Optional standalone logo URL |
| `channel > request` | `object` | Category parameters forwarded to `get_category`, including `query_url` |
| `video/trailer` | `string` | Direct trailer URL; legacy HTTP(S) page URLs are adapted to the generic resolver |
| `trailer > resolver` | `string` | Explicit trailer resolver, e.g. `stream-resolver`; takes priority over `video/trailer` |
| `trailer > target` | `string` | Stable video target for the trailer resolver, rather than an expiring media URL |
| `year` | `number` | Year |
| `release-date` | `string` | Release date |
| `expire` | `string` | Expiration date |
| `duration` | `number` or numeric `string` | Duration |
| `count-season` | `number` | Number of seasons |
| `content-advisor` | `string` | Content advisory (e.g. parental rating) |
| `price` | `string` | Optional access indicator: `free`, `premium` or a decimal amount and uppercase three-letter currency, e.g. `2.99 EUR` |
| `lang/audio` | `string[]` | Audio language labels |
| `lang/subtitles` | `string[]` | Subtitle language labels; these are labels, not playback track URLs |
| `language` | `string[]` | Languages |
| `subtitles` | `string[]` | Subtitles |
| `theme` | `string[]` | Genres |
| `genre` | `string[]` | Genres (alias) |
| `director` | `string[]` | Directors |
| `casting` | `string[]` | Actors |
| `rating` | `number` | Score |
| `program-id` | `string` | Internal programme identifier |
| `seasons` | `object[]` | Seasons (see 5.7.1) |
| `recommendations` | `object` | Editorial recommendations (see 5.7.2, optional) |
| `players` | `object[]` | Players (see 5.9) |
| `img/poster > link` | `string` | Poster |
| `img/portrait > link` | `string` | Portrait |
| `img/landscape > link` | `string` | Landscape |
| `img/logo > link` | `string` | Logo |
| `img/preview > link` | `string` | Preview |

`channel` is additive: responses without it remain valid. The scraper omits the
attribution when the channel cannot be identified or its category cannot be
built. The client also hides the link when the name or destination is unusable;
a missing or failing logo does not prevent the name from being displayed. The
`channel > request` parameters are provider-owned and opaque: the client adds
the entry's source id to build the descriptor sent to `get_category`.

`duration` represents seconds, including when supplied as a numeric string. Use
`normalize_duration` for textual durations before rendering. Access `price` is a
string: use a decimal point, a space and uppercase currency letters; `2,99 €` is
not the canonical format. `free` and absent prices show no access warning.
Arbitrary provider fields (for example `morality`, `quality`, `hoster-infos` or
`server-index`) are not automatically normalized into public player features.
Keep temporary extraction fields local and remove them after post-processing.

#### 5.7.1 Season

| YAML field | Type | Description |
|---|---|---|
| `label` | `string` | Season name |
| `link` | `string` | URL for `get_season` |
| `episodes` | `object[]` | Pre-loaded episodes (optional) |

#### 5.7.2 Recommendations

`recommendations` is an optional section object: a source with no editorial
relation omits it without failing `get_entry`. Its `label` is optional and is
never required to render the recommendations.

| YAML field | Type | Description |
|---|---|---|
| `entries` | `object[]` | Immediate `MediaItem` objects |
| `link` | `string` | URL for `get_recommendations` (deferred or paginated data) |
| `current_page` | `number` | Page already returned (normally `1` for an immediate response) |
| `have_more` | `boolean` | Whether a next page is available through `get_recommendations` |
| `label` | `string` | Optional section label |

A source provides either the cards already present in the detail response
(`recommendations > entries`) or a recommendations `link`. In the latter case,
the frontend calls `get_recommendations` with the current `source`, that `link`
and the requested one-based page (default `1`). The response reuses the
`get_section` shape (`entries`, `current_page`, `have_more`), with no extra
section envelope. Do not reuse `get_section`: its contract covers generic
catalogue rails. Do not load external recommendations through a `get_entry`
`sub_query` and do not invent recommendations from a search or a category: the
relation must be explicitly provided by the source.

Execution parameters available to `get_recommendations`:

| Parameter | Description |
|---|---|
| `{query_url}` / `{link}` | Recommendations URL emitted by `get_entry` |
| `{page}` | Requested one-based page number (default `1`) |
| `{page_index}` | `page - 1` |


A provider can additionally return `recommendations.subsections`, an ordered
array of recommendation sections. Each subsection has a stable `key`, an optional
`label`, and the same `entries`, `link`, `current_page` and `have_more`
fields. When subsections are present, the frontend renders one titled rail per
subsection. Each rail resolves its own link through `get_recommendations` when
visible and maintains independent loading, errors and pagination. The endpoint
returns the existing flat page format for the requested subsection. Providers
with a single recommendation list retain the existing format.

Provider-declared recommendation tabs may use category feeds when the provider's
video page explicitly uses those feeds for that relationship. BitChute uses this
for Related, For You and Recent Uploads. BitChute's Recent Uploads sorts each
upstream batch by publication date and keeps the original category on later pages.

---

### 5.8 Season and episodes — `get_season`

| YAML field | Type | Description |
|---|---|---|
| `current_page` | `number` | Current page |
| `have_more` | `boolean` | Continuation |
| `next_url` | `string` | Optional season URL used to request the next page |
| `episodes` | `object[]` | List of episodes |

When `next_url` is present, the client sends it as the `season` URL for the
next `get_season` call, alongside the incremented page number. The original
season link remains its identity. Without `next_url`, the client reuses that
original link and increments the page. Manual pagination, bookmark lookup and
cross-season episode navigation follow the same rule.

For YouTube, a direct page 2 request can use the canonical playlist URL.
The scraper fetches page 1 to obtain the continuation and returns the episodes
from page 2. Sending the returned `next_url` in `season` allows a single
upstream request and is required for pages 3 and later. When building the HTTP
query manually, encode `season` so the URL's `#youtube_cursor=…` fragment
reaches the API.

#### Episode

| YAML field | Type | Description |
|---|---|---|
| `title` | `string` | Episode title |
| `title/alt` | `string` | Alternative title |
| `description` | `string` | Synopsis |
| `duration` | `number` or numeric `string` | Duration |
| `release-date` | `string` | Broadcast date |
| `expire` | `string` | Expiration date |
| `link` | `string` | Detail link |
| `web-link` | `string` | Public link |
| `season-name` | `string` | Associated season name |
| `episode-number` | `string` | Episode number |
| `season` | `string` | Season |
| `players` | `object[]` | Players (see 5.9) |
| `img/preview > link` | `string` | Preview |
| `img/poster > link` | `string` | Preview fallback |

### 5.8.1 Deferred players — `get_players`

Dedicated command for the deferred loading of the players of a single item
(typically an episode) whose original payload declares no `players`. The backend
runs it with the media URL of that item.

| YAML field | Type | Description |
|---|---|---|
| `query_url` | `string` | Item media URL provided by the backend |
| `link` | `string` | Alias for `query_url` |
| `players` | `object[]` | Players (see 5.9) |

The query produces the same `players` shape as `get_entry`. When a source does
not embed players in its episodes, it must declare `get_players`: the frontend
then publishes the episode media `link` as its `players` collection and loads
that collection through this command. The link may contain a fragment used only
by the scraper to select a client-side episode table; fragments are never sent
to the upstream server and are exposed to YAML as `{url_fragment}`. Without
this query, the API returns no player and playback stays unavailable for those
items.

```yaml
- name: get_players
  scraper_type: json
  base_url: "{base_url}"
  query_url: "{query_url}"
  row_pointer: /
  entries:
    - name: players
      type: object[]
      pointer: /uuid
      select: all
      entries: *entries_player
```

---

### 5.9 Player (`players[]`)

Structure used in `get_entry`, `get_season` and `get_live` to describe
playback options.

| YAML field | Type | Description |
|---|---|---|
| `name` | `string` | Player name |
| `lang` | `string` | Audio language: a code from the shared language catalog (`fr`, `fr-CA`, `en`, `ja`, `ko`, `zh`, `ar`, …) or `original` for the original version |
| `lang/subtitles` | `string[]` | Languages of the subtitles burned into this version's video, as language codes; `null` or absent when the version has none |
| `lang/subtitles/source` | `string` | Provenance tag for `lang/subtitles`; `embedded` means the subtitles are part of the video image and cannot be toggled or translated |
| `streams` | `object[]` | Direct video alternatives; shared metadata stays on the player; see below |
| `resolver` | `string` | Globally unique resolver identifier (flat form, e.g. `stream-resolver`) |
| `target` | `string` | Resolver target (URL or identifier, flat form) |
| `resolver > kind` | `string` | Resolver type (legacy object form, e.g. `example-video`) |
| `resolver > target_id` | `string` | Resolver target identifier (legacy object form) |
| `resolver > stream > kind` | `string` | Stream type (legacy, e.g. `example-license-proxy`) |
| `subtitles` | `object[]` | Shared external WebVTT subtitle tracks |

`lang` carries an audio language rather than a source-specific version code:
source codes such as `vostfr`, `vf` or `va` are converted in each scraper YAML.
`original` is a language of its own and is never treated as equivalent to the
spoken language of the original version (for example `ja`). When the audio is
not French, versions commonly carry French subtitles burned into the video;
those are declared through `lang/subtitles` with the `embedded` tag. A version
with French audio (including `fr-CA`) declares no embedded subtitles. Regional
variants use BCP-47 codes such as `fr-CA`; unknown codes are returned unchanged.
Source version codes that differ only by variant, such as `vf1` and `vf2`, both
map to `fr` and remain distinguishable only by the player name.

Embedded subtitles are not tracks: they must never be added to `subtitles[]`,
which stays reserved for downloadable WebVTT tracks with a `link`. An embedded
subtitle has no activatable track and therefore cannot be disabled or
translated; the frontend exposes a separate version selector instead. At entry
level, `lang/audio` and `lang/subtitles` remain display labels, not player
codes, and are independent of these player fields.

A player supplies either `streams` for direct video or a `{ resolver, target }`
descriptor resolved by the backend. Distinct providers remain separate players;
interchangeable formats, quality labels and languages belong to `streams`.
Shared `storyboard_vtt_url`, `storyboard`, `storyboard_video`, `chapters`, `timeline_heatmap` and `subtitles` are siblings
of `streams` on the player, or at the root of `get_stream` / `resolve_stream` responses.
The video schema has no backward compatibility: the former `stream` wrapper,
`direct-link`, `stream_url` and `manifest_type` are no longer read or produced.
Deploy server and frontend together.

Example with the generic resolver (flat form):

```yaml
- name: players
  type: object[]
  entries:
    - name: name
      type: string
      actions:
        - type: format_text
          argument: "External host"
    - name: resolver
      type: string
      actions:
        - type: format_text
          argument: "stream-resolver"
    - name: target
      type: string
      actions:
        - type: build_url
          base: "https://player.example/embed/{id}"
          fields:
            id: /video_id
```

Example with a registered resolver (legacy object form):

```yaml
- name: players
  type: object[]
  entries:
    - name: name
      type: string
      actions:
        - type: format_text
          argument: "Example player"
    - name: resolver
      type: object
      entries:
        - name: kind
          type: string
          actions:
            - type: format_text
              argument: "example-video"
        - name: target_id
          type: string
          pointer: /id
```

### 5.9.1 Stream resolution — `get_stream`

The `get_stream` backend command receives `{ resolver, target }` and returns an exclusive union:

| Field | Type | Description |
|---|---|---|
| `streams` | `object[]` | Nonempty alternatives without an `id` |
| `streams > url` | `string` | Media or manifest URL |
| `streams > type` | `string` | `hls`, `dash`, `mp4`, `webm`, `ogg` |
| `streams > quality` | `string` | Optional quality label (HD, SD, 1080p) |
| `streams > lang` | `string` | Optional language; absent means unknown |
| `streams > license_url` | `string` | DRM license endpoint for this variant only |
| `streams > license_headers` | `object` | DRM request headers for this variant only |
| `storyboard_vtt_url` | `string` | Shared thumbnail WebVTT URL |
| `storyboard` | `object` | Shared sprite metadata |
| `storyboard_video` | `object` | Seekable preview video: HTTP(S) `url`, optional positive pixel `width` and `height` |
| `chapters` | `object[]` | Shared timeline chapters |
| `timeline_heatmap` | `object` | Optional relative intensity curve shared by variants: `metric` and `segments` |
| `subtitles` | `object[]` | Shared external WebVTT tracks |
| `title`, `image/title > link` | `string` | Optional player title/image metadata |
| `embed-link` | `string` | Iframe fallback, exclusive with `streams` |

`timeline_heatmap` contains a `replay`, `engagement` or `highlight` metric and a
nonempty `segments` array of `{start, end, value}` objects. Finite numeric bounds
describe a half-open interval `[start, end)` in seconds from the content's start,
with `0 <= start < end`. The finite numeric score is in `[0, 1]`; it represents
neither an absolute view count nor a proportion of viewers.

YAML resolver conversion and `PlayerStream` deserialization discard invalid
segments, sort the remaining intervals by start and remove exact duplicates.
Any remaining overlap invalidates the entire curve, including identical bounds
with different scores. Unknown metrics, malformed containers and empty curves
cause the field to be omitted without invalidating playable streams. Additional
properties are ignored. Numeric strings are not coerced; source adapters own any
required conversion.

Gaps, zero scores and source bounds are preserved without renormalization or
clipping to an assumed duration. Direct catalogue player producers must emit
the same valid contract: their scraper results do not pass through typed
`PlayerStream` conversion. Backend transport is supported and YouTube now
produces this metadata; the public player displays valid curves for native videos
with controls and finite media duration.

The frontend normalizes this field to `timelineHeatmap` and defensively applies
the same invariants, including for direct players that bypass Rust conversion.
The curve belongs to the shared video source passed to the renderer, without
copies in technical variants. Entry playback prefers a valid resolved curve,
then the current descriptor's curve for that same timeline. This correspondence
is a producer contract guarantee, not an inference from URLs or durations.
Stale responses are discarded; new sources without a curve receive `null`.
Iframes do not receive this metadata.

The smooth filled SVG curve sits above the seek bar. Its separate upper contour
uses the theme's primary color and a constant 2px stroke, without outlining the
baseline or the sides. The translucent surface keeps its existing color and opacity.
A cubic B-spline blends neighboring interval centers with continuous curvature.
Its control points remain bounded by neighboring values; local peaks may be softened.
This changes presentation only, not transmitted values.
A zero-only range retains a 5px filled base, with control-point height before smoothing
`5 + value * (H - 5)` for actual SVG height `H`. This minimum remains 5 CSS pixels
after resizing; gaps without data stay empty and a score of one maps to full height.
It waits for media metadata,
uses actual media duration and clips bounds outside `[0, duration]` without
stretching the curve. Each gap closes the preceding range and leaves empty space.
Videos without controls and unavailable/infinite durations display no graph.
The overlay passes pointer events through, follows resizing and fullscreen, and
has a translated accessible label for its metric. It adds no focusable points
or redraw on each playback progress event; source replacement and disposal
release the graphic and its resources.
The graph is visible only while hovering the progress control, with a responsive
height capped at 54px. An available graph offsets the storyboard tooltip upward
by that height, preserving the existing gap. Without a drawable graph the tooltip
keeps its usual position; keyboard focus alone does not reveal the graph.

YouTube extraction reuses the storyboard's anonymous `watch` request with
`SOCS=CAI`, without an extra request. It requires the same video ID and exactly
one `MARKER_TYPE_HEATMAP` list in `ytInitialData`. Integer millisecond numbers
or strings are converted to seconds; malformed markers are discarded. The two
page objects are parsed independently, without executing YouTube scripts.
Missing/malformed curves, unexpected documents and optional watch-request failures
do not block native playback; the native storyboard remains a fallback.

Variant quality uses `quality` (for example SD, HD or 1080p). The former variant
field `label` is unsupported; subtitle and player display labels are separate.

`streams` and `embed-link` are mutually exclusive. Each source has its own format
and DRM context; transport headers remain internal to proxy URLs. A source has no
identifier: the frontend uses its index only within the current playback generation.

The client prefers HLS, then DASH, then MP4 (other supported files follow), while
manual language/quality choices take precedence. Fixed qualities and languages are
selected inside the player; active adaptive-manifest controls remain available.
Fatal video failures try unfailed variants of the same language/quality first,
then other qualities, unknown language and other languages. Only variant collection
exhaustion emits a source error to the parent. For entry/episode playback, the parent
then tries remaining servers in the selected server language, with native players before
iframe embeds and stable backend ordering within each group. Entry/episode loads start
at the first server; language changes prefer a server with the current server's name,
then traverse the remaining candidates in sorted order. Failed servers
are skipped until a new episode, language or explicit server selection. Only server
exhaustion displays the final error. Resolver failures follow the same server fallback.
An explicit server selection disables server fallback: that server's resolution or final
video error is displayed immediately. Changing the episode, entry or language restores
automatic server fallback; retaining a server by name is not an explicit server selection.
Embed links are initial classification hints, since they can resolve to native streams.
Known native streams precede unresolved candidates, which precede confirmed iframes;
backend order is preserved within each priority group. A newly discovered iframe is
deferred behind unfailed native and unresolved candidates, including other embed links, unless the user
explicitly chose that server or it was retained by name on a language change. Cross-origin
iframe content errors may not be detectable; iframe security policies remain in force. Active
loads have a 20-second watchdog; pause, autoplay rejection and auxiliary-resource
failures do not count as fatal video errors. Source transitions preserve compatible
playback state, common metadata and the live seekable window.

The following metadata fields are siblings of `streams`.

When a resolver declares `storyboard_vtt_url` with the `resolve_url` action, `proxy: true`, and a
`proxy_replace_all` rule, `get_stream` returns a proxy URL. The proxy then rewrites each WebVTT cue
line that starts with `http://` or `https://` to a proxy URL, then the frontend converts
the `#xywh` coordinates into Video.js sprite configuration. WebVTT files using one sprite image
with uniform cells are supported. If loading or parsing fails, the frontend uses `storyboard` when
available.

`chapters` contains ordered entries shared across the stream variants.

| Field | Type | Description |
|---|---|---|
| `start` | `number` | Required finite start time in seconds. |
| `end` | `number` | Required finite end time in seconds, greater than `start`. |
| `type` | `string` | Required chapter type. Use `chapter` for content chapters. |
| `title` | `string` | Optional display title. |

The public player skips chapters with missing or invalid bounds. When building
chapters from timestamps, use the next timestamp as the current chapter's end.
Use the video duration to close the final chapter when available.

`subtitles` contains browser-consumable external WebVTT tracks in resolver order:

| Field | Type | Description |
|---|---|---|
| `lang` | `string` | Optional language code declared by the source; preserved without conversion |
| `label` | `string` | Optional human-readable label displayed by the player |
| `link` | `string` | Required HTTP(S) or application-proxy WebVTT URL |
| `auto_translate` | `boolean` | Optional flag indicating the track was translated automatically; automatic transcription alone does not set this flag |

Tracks with a blank or invalid `link` are discarded. Blank `lang` and `label` values are omitted;
otherwise a track is retained even when both are absent. `auto_translate` is omitted when absent or
invalid. Empty subtitle lists are omitted from the JSON response. Resolver implementations must proxy
subtitle URLs that require request headers or would otherwise be unreadable by the browser. The public
player adds these tracks as Video.js remote
subtitle tracks after its media source is set and removes its own remote tracks when the source
changes or the player is disposed. Embedded HLS/DASH text tracks remain managed by their respective
playback engines. External subtitle tracks are not preloaded: Video.js retrieves their content
when they are activated, either manually or by a profile. Switching languages can therefore
require a short download. Tracks may be enabled automatically by the configured track selection profiles
(audio language, subtitles according to language priority, audio description as a last resort);
otherwise, no track is enabled by default.

Each `get_entry` load starts the public player with the configured audio/subtitle profiles,
ignoring durable manual track choices from earlier entries. Manual choices made after loading
remain preferred across episode, season and source changes within that entry. Opening another
entry, reopening the same entry or reloading its details reapplies the configured profiles.
Other persisted player settings, including volume and quality, remain available.

For HLS, restored audio/subtitle selections wait until VHS has initialized its
rendition API after loading the initial audio playlist. Switching audio earlier
can interrupt that initialization and leave the quality menu empty during playback.

Within an entry, a manual choice matches the same non-DASH-generated identifier or the same
normalized language, kind and label; an unavailable choice falls back to the configured profile
without replacing the retained manual preference. Explicitly disabling subtitles applies across
that entry's episodes. Preferences retain their `manual` or `profile` origin in storage; standalone
controlled players can still restore durable choices, including legacy preferences without an
origin. Background players do not apply profiles.

Editing track profiles, subtitle language priority, translation authorizations or audio-description
permission clears saved manual audio/subtitle choices and immediately reapplies the updated
settings to mounted user-controlled players. This reset also updates retained state when the media
surface is temporarily unmounted. There is no separate action to reapply preferences.

Both two-letter ISO 639-1 and three-letter ISO 639-2 terminology/bibliographic codes are matched
through the shared catalog (`fr`/`fra`/`fre`, `en`/`eng`, `de`/`deu`/`ger`), including regional
subtags. When the engine exposes no audio track list, an `original` profile still applies its
subtitle mode while audio remains under native engine control. A metadata event reads the latest
settings rather than the settings captured at source assignment.

The public player's settings expose ordered audio/subtitle profiles, one per shared-catalog audio
language plus the original track, and an ordered subtitle language list (up to ten entries), backed
by `videoPlayer.subtitleLanguagePriority`.
The list follows the interface language until customized and can be reordered with the up/down
buttons. The former `videoPlayer.subtitleLanguages` value is read only as a migration fallback
when no priority value exists. For the same matching language, external human subtitle tracks
are preferred over tracks marked `auto_translate: true`. Late HLS track additions reapply
selection throughout the current source, including after playback starts; the listeners and
pending debounce are released on source replacement or disposal.

`storyboard` contains:

| Field | Type | Description |
|---|---|---|
| `url` | `string` | Sprite image URL, optionally containing the literal `{index}` placeholder |
| `width` | `number` | Optional width of one thumbnail; inferred from the first sprite image when omitted |
| `height` | `number` | Optional height of one thumbnail; inferred from the first sprite image when omitted |
| `columns` | `number` | Thumbnail columns per sprite image |
| `rows` | `number` | Thumbnail rows per sprite image |
| `first_page_index` | `number` | Optional first image index for an `{index}` URL template; defaults to `0` |
| `index_padding` | `number` | Optional zero-padding width applied to the substituted `{index}` value; unpadded when omitted or `0` |
| `interval` | `number` | Optional seconds between thumbnails; the frontend uses video duration divided by `rows × columns` when omitted |

For example, a resolver with twelve columns, six rows and `first_page_index: 1` produces the
first sprite URL by replacing `{index}` with `1`. A single-image sprite still declares `rows: 1`.
With `index_padding: 3` and `first_page_index: 1`, the first three URLs end in `001`, `002`, `003`.
When dimensions are omitted, the frontend preloads this first image and calculates the cell size as
its natural width divided by `columns` and its natural height divided by `rows`. For a single-image
sprite, uniform separator lines between cells are removed before passing it to the thumbnail renderer.

Sprite previews retain the thumbnail plugin's existing bandwidth gate: when
Network Information exposes a downlink estimate below 1.5 Mbps, previews may be
hidden even though storyboard metadata is present.

### 5.9.2 DRM license proxy — `get_drm_license`

The `get_drm_license` binary command handles DRM license proxying. Its public path is
`/api/get_drm_license/{source}/{token}`.

### 5.9.3 External host resolvers

For `resolver: stream-resolver`, the target is an external embed URL. Recognition,
`resolve_stream`, HTML reuse, proxy headers, terminal errors and complete hoster
examples are specified in [arachnea-stream-hoster](arachnea-stream-hoster-en.md).
Keep those service YAML files in the `arachnea-stream-hoster` group.

The `scraper-query` and `stream-resolver` paths share one selected-source execution
pipeline. Both provide `url`, `query_url` and `origine`, plus prefetched `html` when
available. The target aliases do not change a query's declarative request URL. Structured
responses are validated before proxy wrapping; nonempty `error_message` values take
precedence over media. YAML can configure inherited HLS child rewriting with the
existing `resolve_url` action and its `proxy`, `proxy_headers` and `proxy_replace_all`
options. Already proxied media URLs retain their options without another prefix.

YouTube uses one YAML for catalogue and hoster resolution and defaults to enabled in
both groups. Existing catalogue player descriptors retain `scraper-query`. Third-party
YouTube targets can use `stream-resolver`; the hoster role does not govern catalogue
players. Stored activation choices remain independent and take precedence over the new
default. On an existing installation, use the administration reset-to-default operation
for the YouTube catalogue role if its former persisted `false` should become enabled.
A preexisting `false` is preserved because synchronized old defaults and deliberate
disable choices cannot be distinguished. The new hoster role defaults to true when
no state exists for its own group.

Anime-Sama emits `trailer: {resolver: stream-resolver, target: "https://www.youtube.com/embed/<video-id>"}`
only for a valid video ID. The embeddable target can also be resolved natively by
the backend. The frontend adapts legacy HTTP(S) trailer and banner page URLs to the
generic resolver; provider URL recognition and conversion stay in the resolver/YAML.
Main and background entry surfaces share lazy native resolution. An `embed-link`
response uses the generic embedded player; after resolution or native playback
failure, the original target can be offered as a fallback without URL conversion.
Provide an embeddable target for that fallback. Trailer embeds require explicit
confirmation even in `unsafe` mode or when allowlisted; `safe` mode blocks them.
Confirmation resets on source changes. Backgrounds retain native playback or artwork.
Native failures renew once; a later activation after both surfaces stop using the
trailer resolves it again. The iframe allowlist compares exact hosts, case-sensitive
path prefixes and configured query restrictions without provider aliases.
Local Chrome qualification verified the real programme-entry/background components,
subtitle cues, storyboard readiness, seeking and looping through an authenticated
application proxy. Native Tauri playback, acoustically audible output, natural signed-URL
expiry and production routing remain deployment checks; see the
[qualification report](../dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026).
Deploy the matching backend, complete service inventory and public frontend together.
Keep persisted activation choices by group. The producer catalogue source must be enabled
independently of the hoster role; Anime-Sama's current `base_url` default is `.tv`,
and an older persisted override must be updated or reset explicitly.

For `resolver: scraper-query`, keep `resolve_stream` in this catalogue source's
YAML and set `resolver > source` to its collection ID. This path runs only that
source's fixed `resolve_stream` query; it does not dispatch arbitrary query names.
The target must be an absolute HTTP(S) URL, exposed as both `{url}` and
`{query_url}`. `{proxy_countries}` is a serialized JSON array. A non-empty
`error_message` is terminal; a missing/empty stream is an error, with no iframe
fallback. Use the hoster specification's stream output fields. Returned stream
URLs must be HTTP(S) or URLs already wrapped through the current application proxy
by YAML actions. No host-recognition queries are needed for this path.

---

### 5.10 Live channels — `list_lives` and `get_live`

#### `list_lives`

`list_lives` supports paired optional window bounds, UTC-day defaults,
non-null `programs` arrays, optional sub-query diagnostics and final-result
validators. Guide availability and playback availability are independent; a
successful listing does not establish that the media stream can be played.

The live view displays a user-local day in a shared, horizontally and vertically scrollable TV grid on desktop and mobile, with white separators at 50% opacity, theme-colored outlines for current programs, a sticky time axis and sticky channel headers. Both vertical edges of each program use the grid border color, including beside artwork after a schedule gap. Channel/program titles and time-axis headings are centered and bold. Controls appear in the order Now, Previous day, date selector, Next day and Refresh; day navigation follows the local calendar across daylight-saving changes. Time ranges show one UTC offset at the end; unknown ends remain explicitly unknown. Program artwork fills the row height and hides rather than shrinking if the cell is too narrow or text would be clipped. Current-program artwork and text stay within the visible cell area. The guide fits the available content width and keeps horizontal scrolling inside the grid. The guide height is capped at the viewport height minus the app toolbar and a 32 px margin, including its title, controls and status messages. Channel logos are centered horizontally and vertically in their headers; the shared home/category card popup shows the channel name and source instead of displaying the source below the logo. Card previews across home, categories, sources and live channels open after one second of hover or focus; leaving or unmounting cancels pending opening. Program cells use the same one-second popup with the title, full time range, available artwork, episode title, channel, source and description, including on hover over past/future cells. The program popup title starts the text beside the artwork instead of appearing above the image. Program popup text flows beside its artwork and continues underneath it; narrow screens stack the image above the text. Channel/program popups use the source display name from service metadata and omit it when unavailable. Live guide channel/program hover popups follow the mouse cursor without measuring the cell bounds; keyboard focus falls back to the cell anchor. Other card popups retain their card anchors. In the live guide only, mouse movement immediately hides the popup and restarts the one-second delay; it reappears after one second without movement. Popup positions remain clamped to the viewport even for long cells. Channel headers and currently airing programs open live playback; past/future program cells are disabled. Channels without programs stay selectable. Date and program changes preserve the player; selecting the same live channel again does not restart resolution. Controls remain available during loading/errors, and retained results identify their own date when it differs from the requested day.

Declare `type: object[]` and `nullable: false` on each `programs` entry. Optional enrichment uses `optional: true` on sub-queries; date conversion uses the existing `get_date` action with an optional `timezone` and explicit Unix formats. See the [Scrapyfy specification](arachnea-scrapyfy-en.md). No new query execution configuration or date parameter mappings are required.

Keep provider-specific endpoints, page layouts, channel aliases and request
headers in the service YAML. Join guide data using stable channel identities;
remove rows without the required channel name or playback `link`, but retain
playable channels with empty guides. Keep `img/logo > link` separate from program
artwork and avoid moving program metadata back to channel level.

Convert explicit broadcast timestamps to Unix seconds. If the upstream supplies
only local times, use its declared timezone and handle midnight crossings without
guessing ambiguous or nonexistent dates. Derive a missing end only from reliable
positive duration evidence; otherwise leave it absent. An estimated end is not a
guaranteed broadcast boundary. The frontend displays unknown-end programs in a
bounded 15-minute visual slot.

Deduplicate program occurrences without collapsing repeated broadcasts, and keep
intervals intersecting the requested window. For unknown ends, filter on the
start. Bound pagination, request counts, elapsed time and extracted items;
report incomplete or failed optional enrichment through diagnostics while keeping
the primary channel data. Published guide coverage may be narrower than the
requested window and must not be extrapolated.

The REST/Tauri command retains the `ScraperAggregationResult` envelope (data, errors and validations). Its data is a list of `LiveChannel` objects, without a per-channel `entries` wrapper.

| `ListLivesRequest` input | JSON type | Rule |
|---|---|---|
| `start` | Optional integer | Unix timestamp in seconds, inclusive start |
| `end` | Optional integer | Unix timestamp in seconds, exclusive end |

Supply both bounds or omit both. Reject non-integer types (including strings, booleans, fractions and `null`), isolated bounds, `end <= start`, and spans exceeding 604800 seconds (seven days). When omitted, resolve the common current UTC day before constructing its cache key. The frontend constructs the selected day's midnights in the user's timezone and converts them to UTC instants; a day may last 23 or 25 hours. YAML adapters translate the window into provider parameters without changing the contract's unit.

| `LiveChannel` field | JSON type | Meaning |
|---|---|---|
| `source` | String | Source injected by the aggregator |
| `key` | String | Channel identifier using existing conventions |
| `title` | String | Channel name, never the program title |
| `link` | String | Opaque playback target passed as `channel` to `get_live` |
| `media-type` | Existing `video/live` value | Preserve the string/array forms accepted by the catalog |
| `web-link` | Optional string | Public live URL |
| `title/alt`, `description`, `img/*` | Existing conventions, optional | Channel metadata only, including its logo |
| `programs` | Required array of `LiveProgram` | Always serialized, including `[]` when no guide is available |

| `LiveProgram` field | JSON type | Rule |
|---|---|---|
| `title` | Required nonempty string | Program title |
| `start` | Required integer | Unix timestamp in seconds |
| `end` | Optional integer | Unix timestamp in seconds, strictly greater than `start` |
| `key` | Optional string | Provider program identifier |
| `title/alt`, `description`, `img/landscape` | Existing conventions, optional | Episode title, synopsis and program artwork |
| Other program metadata | Existing conventions, optional | Languages, themes, classification, duration, etc., when provided |

JSON keys `title/alt` and `img/landscape` are literal; images retain their object structure (for example `"img/landscape": {"link": "https://example.org/program.jpg"}`). In YAML, declare that URL as `img/landscape > link`. Move program metadata into `programs[]`; convert its previous `release-date` / `expire` fields to `start` / `end`, without retaining competing time representations. Preserve actual channel descriptions and logos, and the contracts of other commands sharing YAML anchors.

```json
{
  "source": "provider-id",
  "key": "channel-key",
  "title": "Channel name",
  "link": "opaque-live-channel-id",
  "media-type": "video/live",
  "programs": [
    {"key": "program-id", "title": "Program title", "start": 1796670000, "end": 1796673600}
  ]
}
```

Retain programs intersecting `[start, end)`: their start precedes the window end and their known end follows the window start. Without a known end, do not infer duration from the next slot; retain starts within the window and earlier programs whose intersection is confirmed by the provider. An unknown end remains absent, never `0` or `null`. Discard programs without a valid title/start or with an invalid end without removing their channel. Explicitly convert milliseconds and offset-free dates using the editorial timezone; do not lose offsets through intermediate date strings.

Channel identity is `(source, link)`. Programs inherit its `{source, channel: link}` target; their `key` never replaces `channel`. Deduplicate programs by `key`, otherwise by channel identity and `start`, then sort by start and restrict to the window. Never use array indices as identity or merge different providers. Only currently airing programs can open their channel's live stream; past/future programs and programs with unknown ends are disabled. Channel headers remain selectable on every date. A program is current when `start <= now < end` with a known end; do not invent progress without a verified end.

A missing, empty or failed guide preserves the channel with `programs: []` and its playback target. Do not fabricate a program named after the channel. Guide errors remain contextualized in the envelope without invalidating retrieved channels; main query errors remain visible. An empty array alone cannot distinguish missing coverage from an error. Retain the existing conditional cache: keys include the resolved window and executed sources, validators also reflect programs, and no new functional TTL is introduced.

A player can request geo routing within an allowed country set for a
`scraper-query` resolution by declaring `resolver > proxy > countries` in YAML as a list of ISO alpha-2
codes, for example `countries: ["FR", "BE"]`. Empty, invalid and duplicate
values are discarded; valid values are uppercased while preserving declaration
order at this input boundary; routing does not assign priority to that order.
The frontend forwards the resulting list as `proxy_countries` to
`get_stream`.

The source's `resolve_stream` query can consume the structured JSON list with
`http.proxy_countries: ["{proxy_countries}"]`. Generated proxy URLs embed the
canonical JSON set in their `opts` headers as `Arachnea-Proxy-Countries`.
The proxy ranks all allowed countries together, independently of input order;
accepted destination history and fresh validated capabilities precede unknown
candidates, after importing the relevant persistent caches. A missing or
empty list requests no geo proxy; it does not fall back to a singular country.

#### Geo-routing migration for external integrations

The plural list is the only accepted geo-routing contract. A one-country
request still uses a JSON/YAML list with one item.

| Previous contract (not accepted) | Current contract |
|---|---|
| HTTP header `Arachnea-Proxy-Country: FR` | `Arachnea-Proxy-Countries: ["FR"]` |
| Proxy parameter `country=FR` | `countries=["FR"]` |
| Player YAML `resolver.proxy.country: FR` | `resolver.proxy.countries: ["FR"]` |
| `get_stream` JSON `{ "proxy_country": "FR" }` | `{ "proxy_countries": ["FR"] }` |
| Scrapyfy `http.proxy_country: "{proxy_country}"` | `http.proxy_countries: ["{proxy_countries}"]` |

`Arachnea-Proxy-Country`, `country`, `resolver.proxy.country`,
`proxy_country`, and `proxyCountry` are rejected and must not be emitted by
integrations.

A player can also request the rewrite of absolute URLs found in proxied HLS
manifests by declaring `resolver > proxy > rewrite_manifest_urls: "true"`. The
frontend forwards it as `proxy_rewrite_manifest_urls` to `get_stream`, and the
backend then adds a proxy `ReplaceAll` post-response action restricted to HLS
manifest content types. It rewrites HTTP(S) URL lines and absolute URLs inside
quoted `URI` attributes, including separate audio/subtitle playlists, keys and
initialization resources. Child resources reuse the current request's proxy
options (countries, headers) through `{proxy_inherited}`; relative URLs are
preserved.

#### `get_live`

Returns playback information for a live channel:

| YAML field | Description |
|---|---|
| `players` | Array of players for the requested live channel (see 5.9) |

---

## 6. `shared` section and YAML aliases

Sources use the `shared` section with YAML anchors (`&`) and aliases (`*`)
to factor out repetitive configuration:

```yaml
shared:
  media_types_my_source: &media_types_my_source
    - video/movie
    - video/show/serie

  actions_image_to_url: &actions_image_to_url
    - type: format_text
      argument: "https://images.example.com/{}/raw"

  entries_catalog_cards: &entries_catalog_cards
    - name: title
      type: string
      selector: "h2.card-title"
      actions:
        - type: get_text
    - name: link
      type: string
      selector: "a"
      actions:
        - type: get_attribut
          argument: href
        - type: resolve_url
```

---

## 7. Minimal example

```yaml
id: my-stream-source
service_types: [arachnea-stream]
title: "My Streaming Source"
logo: "https://example.com/logo.png"
description:
  en: "Description of my streaming source."
http:
  mode: direct

constants:
  - name: base_url
    value: https://api.example.com

queries:
  - name: service_stream_metadata
    scraper_type: static
    entries:
      - name: id
        type: string
        value: "{service_id}"
      - name: title
        type: string
        value: "{service_title}"
      - name: logo
        type: string
        value: "{service_logo}"
      - name: description
        type: object
        value: "{service_description}"

  - name: search
    scraper_type: json
    base_url: "{base_url}"
    query_url: "{base_url}/search?q={search_terms}&page={page}"
    media_types:
      - video/movie
      - video/show/serie
    row_pointer: /results
    entries:
      - name: current_page
        type: number
        actions:
          - type: format_text
            argument: "{page}"
      - name: total_pages
        type: number
        pointer: /total_pages
      - name: entries
        type: object[]
        pointer: /items/*
        select: all
        entries:
          - name: title
            type: string
            pointer: /title
          - name: description
            type: string
            pointer: /synopsis
          - name: media-type
            type: string[]
            pointer: /type
            actions:
              - type: map
                default: "video/show/other"
                argument:
                  movie: video/movie
                  serie: video/show/serie
          - name: link
            type: string
            pointer: /id
          - name: img/poster > link
            type: string
            pointer: /poster
    post_process:
      - type: derive_pagination
        total_pages_field: total_pages
        remove_fields:
          - total_pages
```

---

## 8. Operation inputs and authoring procedure

### Runtime inputs

All queries can use collection defaults and `{service_id}`, `{service_title}`,
`{service_logo}`, `{service_description}` and `{source}`. The following inputs belong to specific operations; do not assume they exist in
another operation:

| Query | Runtime inputs |
|---|---|
| `service_stream_metadata`, `load_home` | Collection metadata and defaults; no content URL is required |
| `list_lives` | `{start}` and `{end}` are always resolved in Unix seconds before execution and cache lookup (§5.10); omitted bounds select the current UTC day |
| `search` | `search_query` (raw text), `search_query_json` (JSON string literal including quotes), `search_terms` (URL-encoded text), `media_types` and `themes` (comma-separated), `page` (at least 1), source-specific continuation parameters. The request-level `services` list selects sources but is not exposed as a YAML parameter |
| `get_category` | Source descriptors containing `name` or `source`; remaining descriptor keys become per-source parameters, including `query_url` when declared; `page` and continuation parameters. Repeated descriptors for one source are executed independently, each with its own parameters |
| `get_entry` | `query_url` |
| `get_season` | `query_url`, `page` (at least 1) |
| `get_section`, `get_recommendations` | Nonblank link as `query_url` and `link`, `page` (at least 1) |
| `get_banners`, `get_players` | Nonblank link as `query_url` and `link` |
| `get_live` | `channel` — use `{channel}`, not an assumed `{query_url}` |
| `resolve_stream` via `scraper-query` | `url`, `query_url`, `proxy_countries`; see 5.9.3 |

Pagination helpers are documented in the common specification. A runtime
`page_size` or collection default is necessary to derive `offset`. Source-specific
continuation parameters should be returned under `source_params`; do not compute
the next request from an unrelated source's cursor. Existing continuation
parameters take precedence over category descriptor parameters.

Home/category section rails accept an optional `next_url` string alongside
`entries`, `current_page` and `have_more`. YAML builds this URL, including any
provider cursor and fixed filters. After a successful page, the frontend stores
it per source and sends it as both `link` and `query_url` to `get_section` on the
next load. The request still passes through the backend and YAML. The original
section link and request parameters remain its stable identity; a failed request
retains its continuation URL for retry. A missing, null or blank `next_url`
clears the stored continuation URL. Sources without this field retain numeric
pagination; `have_more` still determines whether another page is offered. Deferred
sections load their initial `link` first. The same rules apply to subsections,
with independent state for each source in a merged rail. No generic cursor
traversal or provider-specific frontend logic is required.

### Build and check a source

1. Register the YAML under `server/services/arachnea-stream/`, directly or through
   an imported manifest. Choose a unique `id`; use that ID in source descriptors.
2. Write `service_stream_metadata` as one static row. Declare media types for the
   actual catalogue queries; reuse an anchored list rather than copying it.
3. Add the supported navigation operations. A `load_home` category must carry the
   descriptor needed by `get_category`; a section link must carry the URL expected
   by `get_section`; an entry link must work as `get_entry.query_url`.
4. Emit stable provider identities for sections where available. Do not manufacture
   stable keys from a rail's position or translated title.
5. For shows, choose embedded episodes or season links. Each season link must work
   with `get_season`. For deferred playback, emit `players_link` and implement
   `get_players`. Do not prefetch all seasons or all player pages on the home page.
6. Choose a direct media link, a registered native resolver, `stream-resolver`
   for external host pages, or `scraper-query` for this source's YAML extraction.
   Make sure every descriptor includes the target and source information its path
   requires. A public webpage is not a direct playable media URL.
7. Use `search_terms` in URL queries; use `search_query_json` without adding extra
   quotes when inserting a JSON string literal into a POST body.
8. Check first page, continuation, empty results and unavailable media. Confirm
   that cards retain their source and navigation links lead to the right operation.
9. Use [the source-check specification](arachnea-stream-source-checks-en.md) for
   existing metadata and live checks. Loading a YAML file does not qualify the
   remote source; report network failures separately from contract failures.

### Additional queries and result envelopes

Helper queries are internal to a collection. Standard episode navigation uses
the documented entry, season and player operations.

Field paths containing `>` become nested JSON. Slash-containing names such as
`img/poster` remain literal keys. The backend wraps query output in an aggregation
result carrying `data`, `errors` and validation metadata as applicable. Write the
payload fields described in section 5 in YAML; do not add a YAML `data` wrapper
unless the payload contract explicitly calls for it. A result may carry partial
errors; an empty payload does not by itself establish that an operation succeeded.

## 9. Administration API

The backend exposes an administration API independent from the browsing
frontend. Over HTTP it is mounted under `/api/admin/<operation>` (after the
optional entrypoint root); on desktop it is callable through the Tauri invoke
handler under the same `<operation>` command names.

### 9.1 Access control

- Desktop clients are always authorized.
- In server mode, loopback clients are authorized without authentication.
- Any other client must authenticate with the administrator password to
  obtain a session cookie (`Set-Cookie: arachnea_admin_session=...;
  Path=/; HttpOnly; SameSite=Strict`).
- Writes must be sent with the `POST` method; requests carrying an `Origin`
  or `Referer` header are refused when that origin does not match the `Host`
  header.
- Failed logins are rate-limited per client address.
- Every response carries `Cache-Control: no-store`.

### 9.2 Operations

| Operation | Method | Purpose |
|---|---|---|
| `status` | GET | Runtime mode, capabilities, whether authentication is required for the caller, and whether the caller passes access control. |
| `login` | POST | Validates the administrator password and issues a session cookie. |
| `logout` | POST | Invalidates the current session. |
| `services` | GET | Full service catalog (including disabled and unavailable sources), localized descriptions, logos resolved from known parameters, and effective activation state. |
| `set-service-enabled` | POST | Persists an activation override for one service. |
| `reset-service-enabled` | POST | Removes the override, falling back to the manifest default. |
| `credentials` | GET | Credential state per service (presence and masked login only). |
| `set-credentials` | POST | Stores service credentials in the encrypted store. |
| `clear-credentials` | POST | Removes stored service credentials. |
| `settings` | GET | Effective server port, network mode and root with their provenance. |
| `update-settings` | POST | Persists port/root/network, then applies them hot to the running server when possible (server mode): answers `applied: true` and `admin_url` when the port or the root changes; otherwise `restart_required: true`. Response detail: `{restart_required, applied, apply_error, admin_url}`. |
| `set-admin-password` | POST | Sets or changes the permanent administrator password (Argon2id). When a permanent password is already configured, the current password is required; a missing or incorrect value returns an unauthorized response. |
| `reload` | POST | Validates and reloads every administrable group; each applicable runtime is swapped atomically. Send the empty JSON object `{}` as its request body. The response retains `{applied, build_error}` for the first group and adds `groups: [{service_store_id, applied, build_error}]` for every group. |

HTTP settings supplied on the command line (`--server-port`, `--network`,
`--entrypoint-root`) are individually hidden in the administration form and
omitted from save requests. `update-settings` ignores these pinned fields even
when explicitly submitted, preserving their existing persisted values. Other
HTTP settings remain editable and persist normally.

Reloading applies updated proxy (`arachnea-proxies`) and IP-country
(`arachnea-ip-countries`) source activation, including when all proxy sources
were disabled at startup. The stable `/proxy` route uses the current runtime;
in-flight requests retain their original runtime. Proxy lists remain loaded on
demand for country routing, not eagerly by the reload action. A rebuilt inventory
resets its in-memory provider-refresh cooldown while retaining persistent records.

A reload discovers one immutable inventory per configuration, validates all groups
before invoking application hooks, then rebuilds each shared runtime scope once.
Stream declares catalogue, hosters, proxies, IP-country and translation as one scope,
including `arachnea-stream-hoster`. Validation and construction consume the same
snapshot, so file edits during a reload are seen by the next request, without mixing
file generations. Enabled definitions in every configured Stream runtime group must
compile, including optional providers and translation. Startup still tolerates errors
in optional branches; a failed reload retains the entire previous runtime generation.

All groups in a shared scope report `applied: false` if validation or construction
fails; diagnostics retain the offending group/path. Other independent runtimes and
REST settings application remain independent. Concurrent reload requests are serialized.
Activation, parameters and encrypted credentials retain their composite group/source
keys: changing a hoster role never overwrites its catalogue role. The batch hook changes
no response fields and successful publication preserves registration endpoints and
existing in-flight requests holding the old runtime, subject to the existing shared
browser reset behavior.

### 9.3 Error format

Errors use a stable shape: `{"error":{"code":"<code>","message":"<message>"}}`
with HTTP statuses such as `400 bad_request`, `401 unauthorized`,
`403 forbidden`, `404 not_found`, `405 method_not_allowed`, and
`429 rate_limited`.


## Service metadata, filters and editable options

Use `metadata.languages` to declare language tags. Optional `geo_countries`
contains countries where the service is accessible, using lowercase ISO 3166-1 alpha-2 codes.
An absent/empty tag means unknown, not worldwide availability. Do not infer restrictions from
source names. These tags do not change catalog selection or proxy routing and do not guarantee
availability for every video. `service_stream_metadata` exposes them under `metadata` through
`{service_metadata}`; the query does not duplicate their definitions.

Declare fixed values in YAML `constants` and editable values in `parameters`.
Declare their defaults in YAML. Nonempty JSON manifest overrides are rejected.
See the Scrapyfy specification for `label` and `editor` definitions.

The admin catalog exposes `metadata`, `has_parameters` and `configuration_error`. Service rows
show metadata tags between title and description, using localized filter labels when configured.
The activation switch indicates enabled state; enabled/disabled badges are omitted.
Credential and parameter buttons appear side by side.
Logos use
saved constants/parameters with their resolved dependencies and actions. Options appears only
for sources declaring editable parameters, including disabled sources. Restore defaults updates
the draft; Save confirms it and removes overrides equal to current YAML defaults. Cancel writes
nothing. Saving/resetting then requires the existing runtime reload.

| Admin operation | HTTP method | Contract |
|---|---|---|
| `service-parameters` | GET | Required `service_store_id`, `service_id`; returns `parameters` with name, label, description, `default_value`, `value`, `has_override`, `editor` |
| `save-service-parameters` | POST | Same identity plus a `values` object; replaces overrides atomically after validating values and query conversion; rejects unknown names and constants |
| `reset-service-parameters` | POST | Same identity; removes all overrides after validating YAML defaults |

Writes return `{ "reload_required": true }`. Operations use the existing admin access/write
checks over both REST and Tauri. Overrides live in the new `arachnea-services-parameters`
table in `data/arachnea-services.sqlite3`; activation/credential fields are unchanged.

Optional `service-filters` in `front/admin-app/public/config.json` maps each service group to
filter definitions, for example:

```json
{
  "service-filters": {
    "arachnea-stream": [
      {"key": "languages", "label": "services.filters.languages", "value_format": "language"},
      {"key": "geo_countries", "label": "services.filters.geo_countries"},
      {"key": "content_types", "label": "services.filters.content_types",
       "value_labels": {
         "local_tv": "services.contentTypes.local_tv",
         "movies": "services.contentTypes.movies",
         "series": "services.contentTypes.series",
         "documentaries": "services.contentTypes.documentaries"
       }}
    ]
  }
}
```

`label` is a nonempty translation key resolved by the existing `t()` function through
`front/admin-app/public/locales/*.json`. Inline translations and literal labels are not
accepted. Available values come from the complete group catalog.
Filtering is local: OR within each tag, AND across tags and text search (ID, title,
description). Switching groups resets the filters.

### Bulk activation of filtered services

A checkbox to the left of search enables or disables all displayed services after text and
metadata filtering. It is checked when all editable displayed services are enabled and
indeterminate when only some are enabled. Clicking the indeterminate state enables the
remaining services. Unavailable services are excluded; the checkbox is disabled when there
are no editable results or an operation is in progress. Hidden groups and services are unchanged.

The action captures visible results and updates only services needing an activation change.
When required credentials are missing, a confirmation lists the affected services and offers
to cancel or enable anyway; no services change before confirmation. Writes use existing
individual operations in order, followed by a catalog refresh. The first failure stops the
batch: already confirmed changes remain applied, without a global transaction. Manual runtime
reload remains necessary, as with individual switches.

Reload results and success confirmations for settings, administrator passwords, profile
limits and service credentials include a Close button. Dismissing a message clears the
current result; subsequent operations can display a new confirmation.

### Settings and user management layout

Settings cards use at most three columns with a target minimum width of 540 px (50% wider
than the initial 360 px), falling back to one column fitting the available width on small
screens. Cards flow from top to bottom in each column, then into the next, with 24 px spacing
and no shared row alignment: short cards no longer leave gaps imposed by taller neighboring
cards. Each card stays intact. The dedicated desktop settings popup keeps a single column.
Forms and save actions retain their behavior. User management displays Refresh at the top
right beside the page title, matching the dashboard; Add stays in the user accounts card.

### Administrator dashboard

The admin entry point (`/`, redirected to `/dashboard`) and successful login open the
dashboard. A menu entry returns to it. Each configured `service-store` group has a clickable
card in configuration order, displaying a server icon to the left of its localized name, enabled services / total, and
status. The counter uses the admin catalog's `enabled` field; it performs no network health
check and does not guarantee the runtime has been reloaded. The total includes declared
sources whose YAML cannot be loaded, without counting sources already in the catalog twice.

Optional `service-empty-states` in `front/admin-app/public/config.json` configures the
severity and message when a group has no enabled services:

```json
{
  "service-empty-states": {
    "arachnea-stream": {"severity": "error", "label": "dashboard.empty.stream"},
    "arachnea-stream-hoster": {"severity": "warning", "label": "dashboard.empty.hoster"},
    "arachnea-translation": {"severity": "info", "label": "dashboard.empty.translation"},
    "arachnea-proxies": {"severity": "info", "label": "dashboard.empty.proxies"},
    "arachnea-ip-countries": {"severity": "info", "label": "dashboard.empty.ipCountries"}
  }
}
```

Each entry must reference a configured `service-store` group. `severity` is required
(`error`, `warning`, or `info`); `label` is an optional translation key that must be non-empty
when present. Without an entry, an empty group displays Info without a message. With at
least one enabled service, the status is OK and the message is hidden. Bundled messages
report missing streaming, hosting, or translation services; proxies explain that geolocation
restrictions cannot be bypassed, and IP countries request a country code in settings.
English and French translations are provided.

Separate warnings appear when no permanent administrator password is configured or the
user account list is empty. They link to settings and user accounts respectively. Refresh
reloads all three independent sources (catalog, admin status, accounts). Failed reads display
an error without producing false zero counters or missing-account/password warnings.
Groups missing from the response are shown as unavailable.

### Content types and filter labels

The multivalued `content_types` tag appears in metadata APIs and the administration
filter. YAML, API responses and filters use the same codes.

| Value | English label |
|---|---|
| `local_tv` | Local TV |
| `movies` | Movies |
| `series` | Series |
| `documentaries` | Documentaries |

Sources can combine multiple content types.

Optional filter `value_labels` maps metadata values to `locales/*` translation keys used
both in selections and service-row tags. Unmapped values are displayed unchanged.
Optional filter `value_format` accepts only `language`: it formats raw metadata values with
the shared catalog label `<flag> <English name> - <native name>`, both in selections and
service-row tags. It is declared per filter so country codes such as `fr` or `de` keep
their raw form. Language values are joined with `, ` in tags instead of ` - `.

Each metadata field is displayed as one tag with values separated by ` - `
(or by `, ` for language filters), for example “Content : Movies - Series - Documentaries”.
From the `md` breakpoint, each filter dropdown occupies two grid columns versus four for search.
On smaller screens, fields remain stacked at full width.

### Parameter table layout

`arachnea-services-parameters` stores one parameter per row, with the three-column
primary key `(service_store_id, source_id, parameter_name)` and string `value`.
Source saves/resets replace that scope atomically. The table is opened directly;
historical JSON parameter data is not migrated. An incompatible existing primary key
is rejected without converting or deleting rows. The administration API and reload
behavior are unchanged.
