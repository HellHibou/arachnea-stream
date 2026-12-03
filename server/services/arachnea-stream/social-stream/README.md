# Social stream sources

## Twitch

`twitch.yaml` discovers the public homepage through Twitch's `Shelves` operation.
It exposes Browse, Games, IRL, Music, Creative and Esports as navigation
categories. Homepage rails retain their provider IDs and localized titles,
including titles assembled from text, category and collection tokens. The
`language` setting supports French (default) and English.

The featured carousel is advertised through `banners.link` and fetched separately
by `get_banners`, using `FeaturedContentCarouselStreams`. Its live banners use the
existing scraper-query playback resolver. No carousel is synthesized on Browse
or the five directory category pages.

Directory category pages discover their own rails through
`BrowseVerticalDirectory`. Rails with an upstream listing URL expose a deferred
`get_section` link; recommendation rails without one keep the cards already
returned by Twitch. Browse exposes category and live-channel listings.
`/directory/collection/<slug>` links load the actual collection's streams.
Existing channel pages and category Live/Videos/Clips tabs remain supported.

Discovery uses the public web client ID and a fresh anonymous device ID per
request; it does not require a Twitch account or retain browser identifiers.
Website persisted-query hashes and the five directory IDs are provider-owned
and may need updating when Twitch changes its website operations.

Sections paginate locally in pages of 24 within the first 100 upstream results.
The global live-channel endpoint accepts at most 30 results, so its public
window is smaller. `have_more` describes remaining items in that window, not the
entire Twitch catalogue. Upstream cursor continuation returned
`IntegrityCheckFailed` during validation and is not advertised. Homepage
discovery requests at most 30 rails, and recommendation rails without a listing
URL contain only their supplied preview cards. Rankings can change between
requests; local pages are not a snapshot of the catalogue.

## Rumble

`rumble.yaml` is registered in `services.json`. Its `enabled` flag controls
production availability.

The home response composes four public feeds: today's videos, news videos,
sports videos and gaming videos. It fetches each feed once, rather than scraping
Rumble's personalized homepage. Both legacy HTML lists and embedded
`rum-videos-grid` JSON are supported. Category and channel links use
`get_category`; individual rails and their subsequent pages use `get_section`.
Search uses the public video search page.

Channel responses expose the channel name and logo, its cover as a banner, and
the pinned video as the banner player when present. Channel category tabs come
from its own menu, preserving the original labels and links (`All`, `Videos`,
`Shorts`, `Live` when published). Informational, playlist and repost tabs are not
advertised as video listings. Non-channel category pages expose their upstream
content tabs. Shorts use their embedded `rum-shorts` data for video metadata,
channel attribution and the player ID.
Standard video and live detail pages also extract the channel logo from the
author's CSS background image; Shorts use the embedded channel thumbnail.
Video descriptions include every paragraph of the expanded description,
preserving line breaks and omitting the expand/collapse buttons. Shorts use
their full embedded `processed_description`; Open Graph text remains the
fallback when no full description is available.

Standard video and live detail pages expose a deferred recommendations link from
their `video.autoplay` grid's numeric video ID. `get_recommendations` loads that
same public `service.php?api=7&name=video.autoplay` collection, returning video
cards with their channel attribution. It does not substitute a search or a
category listing, and `get_entry` makes no additional recommendation request.
Shorts expose the other videos already present in their embedded feed as inline
recommendations, excluding the current first item. Neither response advertises
additional pages: the observed recommendation component supplies a fixed batch
without continuation metadata.

Pagination reads the actual next-page button and returns its page number in
`source_params`. Category and section requests replace any existing `page`
parameter while retaining the original filters. A missing next-page button
ends pagination; the number of cards is not used to invent a continuation.

Video details derive the player ID from JSON-LD or the inline `Rumble("play", …)`
configuration. The public `embedJS` video endpoint supplies HLS master playlists
and available MP4/WebM alternatives, with HLS variants as a fallback when no
master is present. Timeline preview files, audio-only URLs and TAR archives are
not playback alternatives. The `u.timeline` video is exposed separately as
`storyboard_video`, with its declared `meta.w`/`meta.h` when available. The
standard player can infer missing dimensions from the file and uses it for
seek previews without assuming 320 × 180 pixels. Some recent videos expose only
HLS plus a video-only timeline MP4; that preview is not a full MP4 alternative. Full MP4 and WebM files
are exposed when the endpoint actually publishes them.

External captions use the `cc` object key as their language code, with the
automatic-caption `-auto` suffix removed (`en-auto` becomes `en`). The original
human-readable language name is preserved in `label`, and the WebVTT URL in
`link`. Automatic and manual captions therefore retain their actual language
instead of relying on the player's fallback for a missing `lang`.
Missing playable URLs remain a resolution failure; no iframe fallback is added.

Catalogue pages use the shared `auto` HTTP mode and Chrome user-agent profile.
The `resolve_stream` and `get_recommendations` JSON requests override them with `mode: direct` and an
explicit `Arachnea` User-Agent: browser User-Agent strings can receive a
Cloudflare 403 from public JSON endpoints. These requests never launch the
Cloudflare browser solver, and a remaining 403 is reported as an HTTP error.
Catalogue validation can still require the configured Cloudflare browser solver.
Captured HTML can verify extraction and pagination, but cannot establish current
provider availability or successful playback in a browser.
