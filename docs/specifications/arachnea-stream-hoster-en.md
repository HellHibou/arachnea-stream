# arachnea-stream-hoster YAML authoring specification

Declare `service_types: [arachnea-stream-hoster]` at the YAML root. The bundled
`services/services.json` inventory imports the existing group manifests; explicit
service types determine registration independently of the directory. Legacy YAML
without this field inherits the configured manifest branch group. Discovery,
identity and multitype rules are described in the [common specification](arachnea-scrapyfy-en.md#16-service-registration-servicesjson).

## 1. Responsibility and prerequisites

This group recognizes external video embed pages and extracts playable streams.
It does not provide catalogue pages, searches, seasons or episode lists. Catalogue
YAML emits a player descriptor; this group resolves its target.

Use [the common YAML specification](arachnea-scrapyfy-en.md) for collection fields,
HTTP settings, entries, actions, sub-queries, preprocessing and post-processing.
Use [the stream specification](arachnea-stream-en.md) for player descriptors and
public playback metadata. These documents contain the authoring contract; no
source lookup is needed.

By convention, place hoster collections in `server/services/arachnea-stream-hoster/`.
Register its file in that directory's `services.json`:

```json
[{"path":"example-hoster.yaml","enabled":true}]
```

Append to the existing array; do not replace other hosters. Manifest order is
resolution priority. Collection IDs must be unique within the group. A collection
requires `resolve_stream` and at least one usable recognition query to be reached.
Recognition queries are individually optional; omitting both makes it unreachable
through the generic resolver.

## 2. Caller and operation inputs

A catalogue can emit this JSON player descriptor through YAML entries:

```json
{"name":"Example host","resolver":"stream-resolver",
 "target":"https://player.example.org/embed/123"}
```

The equivalent legacy object form uses `resolver > kind: stream-resolver` and
`resolver > target_id: <embed URL>`. The target must use HTTP(S).

| Query | Recommended scraper type | Inputs | Required useful output |
|---|---|---|---|
| `can_resolve_url` | `static` | `url`, `query_url`, `origine` | Nonblank scalar `resolver` when the URL matches |
| `can_resolve_html` | `static` or `html` | `url`, `query_url`, `origine`, `html` | Nonblank scalar `resolver` when the document matches |
| `resolve_stream` | `html`, `json` or `text` | `url`, `query_url`, `origine`; `html` only in the HTML fallback phase | One row with `streams`, or a terminal `error_message` |

`url` is the original target for direct recognition/extraction and the final
URL after redirects for HTML recognition/extraction. `query_url` is an alias of that
same target, including when a query's declarative `query_url` points at a different
API endpoint; request URL resolution does not replace the runtime input. `origine` is deliberately
spelled this way: scheme, hostname and optional port, without a trailing path.
`html` is the fetched document, not a URL. Common `service_*` metadata parameters
and `{source}` are also available. Do not assume catalogue search or pagination
parameters are provided. The application supplies its public proxy path when
configured; do not hardcode the application hostname or port.

Recognition tests **only whether any row has a nonblank `resolver` value**. That
value does not dispatch another service; emit `{service_id}` for clarity. A regex
that does not match must produce no value, not the string `false`, which is nonblank
and would match. Match a precise hostname or a distinctive document signature.
Do not claim every HTML page with a generic `<video>` tag.

## 3. Resolution order and failures

1. Visit active hosters in manifest order. Run `can_resolve_url`; absent or
   nonmatching recognition skips direct extraction for that hoster.
2. For a positive match, run `resolve_stream` using a network request. Only the
   first output row is consumed. A usable stream returns immediately. No row or
   an empty stream continues to the next hoster. Technical direct-path failures
   do not by themselves stop the search.
3. If no direct stream succeeds, fetch the target page for shared HTML detection.
   Require a successful HTTP status, `Content-Type: text/html` (parameters such
   as charset are allowed), and at most 1 MiB (1,048,576 bytes) of body.
   HTTP redirect limit is 16. Simple literal `window.location.href = "..."`
   redirects are followed with bounded HTTP fetches; arbitrary JavaScript is
   not executed by this redirect detection.
4. Visit `can_resolve_html` queries in manifest order using the final URL and
   fetched HTML. The first positive match selects the extractor. For an HTML
   query, declare `input_html: "{html}"` in both recognition and extraction when
   they must reuse the body. Without it, an HTML query can fetch again. JSON/text
   queries do not support that HTML reuse field.
5. If the selected HTML extractor returns no stream or fails, return an error;
   do not continue to another recognized service. Recognition must be specific.
6. If the shared fetch succeeded but no HTML recognizer matched, return an iframe
   fallback with both `embed-link` and `web-link` equal to the original target.
   Shared fetch failures (status, type, size, redirect limit or transport) return
   errors; they do not produce this fallback.

A nonblank `error_message` on the first extraction row takes precedence over
`streams` in both phases and stops resolution. Use it for a confirmed business
failure such as a removed video. A blank or absent message has no terminal effect.
Do not emit a permanent error message merely because an optional selector failed.

Uqload emits `error_message: "Video file not found"` when an embed request
lands on the Uqload home page (`div.pg-home`), as retired mirrors can redirect
without preserving the video path. Valid embed player pages retain normal stream
extraction.

## 4. Extracted stream schema

These are fields of the first `resolve_stream` row, before the application wraps
and proxies the result. Use the exact underscore spellings shown.

| Field | YAML output type | Required / meaning |
|---|---|---|
| `streams` | `object[]` | Required nonempty variants; no source IDs |
| `streams > url` | `string` | Required HTTP(S) URL, or an already wrapped URL under the configured application proxy path |
| `streams > type` | `string` | Required canonical format: hls, dash, mp4, webm or ogg |
| `streams > quality`, `streams > lang` | `string` | Optional quality label and language |
| `streams > stream_headers` | `object` | Internal per-variant upstream headers |
| `streams > license_url`, `streams > license_headers` | `string`, `object` | Optional per-variant DRM endpoint and headers |
| `storyboard_vtt_url`, `storyboard`, `storyboard_video` | `string`, `object` | Shared preview metadata |
| `chapters`, `subtitles` | `object[]` | Shared chapters and external subtitle tracks |
| `title`, `image/title > link` | `string` | Optional player title/image |
| `error_message` | `string` | Optional terminal business error, overriding a stream |

Variant quality uses `quality` (for example SD, HD or 1080p). The former variant
field `label` is unsupported; subtitle and player display labels are separate.

Only this structured contract is accepted. No former `stream` wrapper, `stream_url`, `manifest_type`,
`stream-url` or `manifest-type` compatibility aliases. `embed-link` alone does not
produce an extracted video stream. Invalid variants are skipped; at least one
usable variant is required. Shared chapters and subtitles are read at the same level as `streams`.
Use `zip_fields` to materialize aligned extraction fields before conversion.

Use `resolve_url` to turn relative extraction results into absolute URLs. Stream
headers are internal: they are embedded in proxy requests and omitted from public
playback JSON. The converter supplies `Referer: <current source URL>` when the
exact `Referer` key is absent. Header names in this map retain their spelling;
write `Referer` consistently. `request_headers` configures the embed-page request;
`stream_headers` configures later media requests. They are different scopes.

The application proxies media URLs when its public proxy endpoint is configured.
Use `resolve_url` with `proxy: true` for auxiliary images, subtitles or thumbnail
resources that need proxy access, and provide their required `proxy_headers`.
For media-specific redirects or replacement rules, `resolve_url` also supports
`proxy_follow_redirects` and `proxy_replace_all`; their complete syntax is in the
common specification. Inspect the generated URLs rather than adding a second
manual proxy prefix.

Catalogue `scraper-query` and generic `stream-resolver` now share the selected-source
execution pipeline: runtime inputs, query execution, terminal errors, response validation,
conversion and proxying. Candidate recognition stays in this hoster facade. Technical
failures can try another direct candidate; a nonblank YAML `error_message` stays terminal.

For HLS children that need proxy headers and options, wrap the manifest with the
existing `resolve_url` action using `proxy: true`, `proxy_headers` and
`proxy_replace_all`. A rule matching absolute URL lines and quoted `URI` attributes
can use `{proxy_inherited}` in its replacement so children inherit those options.
Ordinary relative children keep resolving under the proxy path. Media URLs already
wrapped by YAML retain their options without another prefix; other media URLs must
use HTTP(S). No additional result field is required.

YouTube declares both Stream and hoster roles in its one social-stream YAML and is
enabled by default for both. Its static predicate uses the same video-ID validator as
native extraction: watch URLs, youtu.be, shorts, embed, live URL forms and nocookie
embeds are recognized. Channels, playlist-only links, spoofed hosts and invalid IDs
are rejected. Recognition does not make HTTP requests; live content remains rejected
by the native player response checks. YouTube configures inherited HLS rewriting through `resolve_url`.
Its catalogue players retain `scraper-query`, independently of hoster activation.

Frontend trailer handling remains provider-independent: consume a returned stream
or `embed-link` through the generic player. If a producer needs an iframe fallback
after failure, supply a stable embeddable target in its descriptor; the frontend
does not convert provider page URLs. Trailer fallback requires confirmation outside
`safe` mode; decorative backgrounds keep native video or artwork. Deploy the backend,
complete inventory and rebuilt frontend together, preserving saved activation choices.
The [qualification report](../dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026)
distinguishes authenticated Chrome verification from pending Tauri, audible-output,
signed-URL expiry and deployment-network checks.

### Sprite metadata

| Child of `storyboard` | Type | Rules |
|---|---|---|
| `url` | `string` | Required nonblank sprite URL; `link` is a compatibility alias; may contain literal `{index}` |
| `columns`, `rows` | `number` | Required positive integers |
| `width`, `height` | `number` | Optional positive integer thumbnail dimensions; inferred by the player when absent |
| `first_page_index` | `number` | Optional unsigned integer; player defaults to 0 |
| `index_padding` | `number` | Optional positive zero-padding width for the substituted `{index}` |
| `interval` | `number` | Optional positive seconds between thumbnails |

Missing required grid data, blank URL or zero grid/dimensions causes the storyboard
to be ignored. Preserve literal `{index}` for the player; it is not a service
parameter. Without `interval`, the player derives it from duration and grid size.
`storyboard_vtt_url` is preferred; sprite metadata is the fallback if VTT loading or
parsing fails. The current VTT renderer supports a single sprite with uniform cells.

### Video storyboard metadata

`storyboard_video` is a source-independent object shared by all playback variants:

| Child | Type | Rules |
|---|---|---|
| `url` | `string` | Required HTTP(S) URL of a browser-decodable, seekable preview video |
| `width`, `height` | `number` | Optional positive integer frame dimensions in pixels; no fixed resolution is assumed |

The preview video shares the main content's timestamp scale in seconds. Its
frames are sought, never played or unmuted. VTT/image storyboards retain priority;
the video is used when neither supplies usable image metadata. Omitted dimensions
come from `videoWidth`/`videoHeight`; one declared dimension is completed using
the file's aspect ratio. Preview frames fit the existing responsive tooltip with
a uniform scale and containment, without cropping or distortion, including when
declared dimensions differ from the actual media ratio. Seeking clamps at the
preview duration and coalesces rapid hover updates. Source replacement and player
disposal cancel pending work, detach listeners and release the preview resource.
Video-only storyboard downloads preserve the original preview file.

YAML resolvers return this object alongside `streams`, never as a playable
variant. The generic resolver proxies the preview with the first variant's
headers, geographic routing and TLS policy, without HLS text rewriting. Invalid
preview URLs are ignored; invalid optional dimensions are omitted for inference.

```yaml
- name: storyboard_video
  type: object
  select: first
  pointer: /preview
  entries:
    - name: url
      type: string
      pointer: /url
    - name: width
      type: number
      pointer: /width
    - name: height
      type: number
      pointer: /height
```

### External subtitles

Each `subtitles` item has required `link` and optional `lang` and `label`, all
strings. Use an HTTP(S) or application-proxy URL serving browser-consumable WebVTT.
Blank/invalid links are discarded. Blank optional values are omitted; language
codes are preserved. An empty track list is omitted from public JSON. Proxy tracks
that require headers or cannot otherwise be read by the browser. No external track
is enabled by default.

## 5. Complete URL-recognized HTML example

This complete file illustrates extraction from a hypothetical HTML host. Its
selectors and domain must be adapted to the real provider; it is not a live source.

```yaml
id: example-hoster
service_types: [arachnea-stream-hoster]
title: Example hoster
description:
  en: "Extracts HTML5 media from the example host."
http:
  mode: direct
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{url}"
        actions:
          - type: regex_find_all
            pattern: '^https?://player\.example\.org/embed/'
            format: "{service_id}"

  - name: resolve_stream
    scraper_type: html
    base_url: "{url}"
    query_url: "{url}"
    row_selector: html
    request_headers:
      - name: Referer
        actions:
          - type: format_text
            argument: "{url}"
    entries:
      - name: streams > url
        type: string[]
        selector: "video source[src]"
        actions:
          - type: get_attribut
            argument: src
          - type: resolve_url
      - name: streams > type
        type: string
        select: first
        actions:
          - type: format_text
            argument: mp4
      - name: title
        type: string
        select: first
        selector: title
        actions:
          - type: get_text
      - name: streams > stream_headers > Referer
        type: string
        select: first
        actions:
          - type: format_text
            argument: "{url}"
    post_process:
      - type: zip_fields
        source: "streams"
        values_field: url
```

## 6. Add content recognition without another embed fetch

Add this query to the preceding file's `queries` list:

```yaml
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'data-player-engine="example-hoster"'
            format: "{service_id}"
```

Also add `input_html: "{html}"` to the HTML `resolve_stream` query and this
collection default before `queries`:

```yaml
constants:
  - name: html
    value: ""
```

In direct mode, no `html` input is provided; the empty default keeps the normal
GET available. Without that default, the missing `{html}` template is an error.
During HTML fallback, the supplied nonempty body overrides the default and
replaces the GET. To recognize HTML with selectors instead, use an HTML query
with `base_url: "{url}"`, `query_url: "{url}"`, `input_html: "{html}"`, a precise
`row_selector` and a `resolver` field built with `format_text`.

## 7. Author checklist

1. Confirm the target is an embed page, not a catalogue or a manifest.
2. Register the hoster and check activation and priority.
3. Use specific recognition; exercise a nonmatching URL/document as well.
4. For content recognition, reuse HTML explicitly and handle final redirected URLs.
5. Extract a single result row, including all candidate media URLs in `streams`.
6. Keep embed request headers and media request headers separate. Validate access
   to the manifest, its segments, subtitles and sprite resources where applicable.
7. Check a removed video produces a meaningful error without hiding ordinary
   optional-field absence behind a terminal error.
8. Validate YAML loading, extracted JSON and actual playback independently.
   A syntax/schema pass cannot establish that an upstream host still works.

## 8. Multi-step resolution

A resolver can combine YAML sub-queries and sandboxed `exec_js` actions when
extraction requires several requests or transformations. For example, a fictional
host may return an intermediate document containing a temporary media URL.
Resolve that URL against the correct response origin and emit only normalized
playback fields.

Bound request counts and script execution using the common specification's
limits. Validate intermediate responses and expiry values before using them;
missing data or an exhausted budget must not produce an apparently usable stream.
Keep temporary tokens and computation fields out of public results and logs.
Only use runtime capabilities documented for the selected HTTP/JavaScript engine.
Keep request authentication, media headers and auxiliary-resource proxying in
their respective scopes, as described in sections 3–4.
