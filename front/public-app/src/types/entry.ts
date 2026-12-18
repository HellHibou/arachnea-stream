import type { Collection, MediaItem } from '@/types/media'

/**
 * Normalized playable item consumed by the featured media detail components.
 */
export interface EntryPlayableItem {
  /** The unique identifier for the playable item. */
  id: string
  /** The link to fetch additional details for this item. */
  link: string | null
  /** The collection of available players for this item. */
  players: Collection<EntryPlayer>
  /** The name of the season this item belongs to. */
  seasonName: string | null
  /** The title of the playable item. */
  title: string | null
  /** The alternative title label for the item. */
  alternativeTitleLabel?: string | null
  /** The description of the playable item. */
  description: string | null
  /** The display label for the release date. */
  releaseDateLabel: string | null
  /** The display label for the expiration date. */
  expireLabel: string | null
  /** The display label for the duration. */
  durationLabel: string | null
  /** Normalized paid-access indicator, or null when no paid offer applies. */
  price: string | null
  /** The URL for the preview of this item. */
  previewUrl: string | null
}

/**
 * Backward-compatible alias kept for program-specific episode flows.
 */
export type EntryEpisode = EntryPlayableItem

/**
 * Descriptor for a player that requires backend resolution to obtain a playable stream.
 *
 * `resolver` is a globally unique identifier for the resolution strategy (e.g. `stream-resolver`,
 * `m6play-video`, `tf1-video`). `target` is the value expected by that resolver (a URL, a media
 * identifier, etc.).
 */
export interface EntryPlayerResolver {
  /** The kind of resolver to use. */
  kind: string
  /** The target identifier to resolve. */
  targetId: string
  /** Optional source owning a fixed YAML `resolve_stream` query. */
  source?: string
  /** Ordered ISO country hints used to route the resolver request through geo proxies. */
  proxyCountries?: string[]
  /**
   * When enabled, absolute URLs inside proxied HLS manifests are rewritten to the
   * proxy path with the current proxy options, so child playlists and segments
   * keep the same routing (country, headers).
   */
  proxyRewriteManifestUrls?: boolean
}

/**
 * Resolver descriptor for an entry trailer that is resolved on demand.
 */
export type EntryTrailerResolver = EntryPlayerResolver

/**
 * Sprite thumbnail metadata exposed by one backend player.
 */
export interface EntryPlayerStoryboard {
  /** The URL to the sprite thumbnail image. */
  url: string
  /** The width of each thumbnail in the sprite, inferred from the image when omitted. */
  width?: number
  /** The height of each thumbnail in the sprite, inferred from the image when omitted. */
  height?: number
  /** The number of columns in the sprite image. */
  columns: number
  /** The number of thumbnail rows in each sprite image. */
  rows: number
  /** Index used for the first sprite image in a sequential URL template. */
  firstPageIndex: number
  /** Zero-padding width applied to the substituted index, or `0` when unpadded. */
  indexPadding: number
  /** The time interval between thumbnails in seconds, or `null` when derived from video duration. */
  interval: number | null
}

/**
 * A single chapter entry within a resolved player stream.
 */
export interface EntryPlayerChapter {
  /** Start time of the chapter in seconds. */
  start: number
  /** End time of the chapter in seconds. */
  end: number
  /** Display title of the chapter. */
  title: string
  /** Type discriminator for the chapter (e.g. "chapter"). */
  type: string
}

/**
 * A subtitle track returned by a resolved player stream.
 */
export interface ResolvedPlayerSubtitle {
  /** Optional language code for the subtitle track. */
  lang?: string
  /** Optional display label for the subtitle track. */
  label?: string
  /** Browser-consumable WebVTT URL. */
  link: string
  /** Whether the track was generated or translated automatically. */
  autoTranslate?: boolean
}

/** One independently loadable video variant. Sources deliberately have no identifier. */
export interface EntryStreamSource {
  /** Video or manifest URL. */
  url: string
  /** Canonical format, independent of the URL extension. */
  type: 'mp4' | 'hls' | 'dash' | 'webm' | 'ogg'
  /** Optional quality, such as HD, SD or 1080p. */
  quality: string | null
  /** Optional language of this variant. */
  lang: string | null
  /** DRM license endpoint for this variant only. */
  licenseUrl: string | null
  /** Headers required by this variant's license endpoint. */
  licenseHeaders: Record<string, string>
}

/** Seekable muted storyboard video sharing the content's timestamps in seconds. */
export interface EntryPlayerVideoStoryboard {
  /** URL of the preview video, independent from playback alternatives. */
  url: string
  /** Optional frame width in pixels; omitted dimensions are inferred from the file. */
  width?: number
  /** Optional frame height in pixels. */
  height?: number
}

/** Meaning of a provider-independent relative timeline intensity signal. */
export type TimelineHeatmapMetric = 'replay' | 'engagement' | 'highlight'

/** One half-open interval on the content timeline, measured in seconds. */
export interface TimelineHeatmapSegment {
  /** Inclusive finite start time, greater than or equal to zero. */
  start: number
  /** Exclusive finite end time, strictly greater than start. */
  end: number
  /** Finite relative intensity in the inclusive range zero to one. */
  value: number
}

/** Validated shared curve; intervals are ordered, nonempty and do not overlap. */
export interface TimelineHeatmap {
  /** Semantic meaning of this signal, independent of its provider. */
  metric: TimelineHeatmapMetric
  /** Intervals preserving the source's gaps, scores and temporal bounds. */
  segments: TimelineHeatmapSegment[]
}

/** Video alternatives and metadata sharing one content timeline. */
export interface EntryResolvedPlayerStream {
  /** Optional suggested filename for downloads of this content. */
  fileName?: string | null
  /** Optional title supplied by the player or stream resolver. */
  title?: string | null
  /** Ordered technical alternatives; empty for a deferred player. */
  streams: EntryStreamSource[]
  /** Optional title image returned by a resolver. */
  imageTitleLink: string | null
  /** Optional storyboard WebVTT URL shared by all variants. */
  storyboardVttUrl: string | null
  /** Sprite preview metadata shared by all variants. */
  storyboard: EntryPlayerStoryboard | null
  /** Optional video preview, used when image storyboards are unavailable. */
  storyboardVideo?: EntryPlayerVideoStoryboard | null
  /** Chapters shared by all variants. */
  chapters: EntryPlayerChapter[] | null
  /** Optional relative intensity curve shared by all variants, or null when unavailable. */
  timelineHeatmap: TimelineHeatmap | null
  /** External subtitles shared by all variants. */
  subtitles: ResolvedPlayerSubtitle[]
}

/**
 * Fallback iframe response returned by `get_stream` when no YAML resolver matched the URL.
 *
 * The frontend renders this as an embed player, not as a video element.
 */
export interface EntryEmbedFallback {
  /** The iframe embed URL to render. */
  embedLink: string
}

/**
 * Union type returned by the `get_stream` backend command.
 *
 * - A structured video stream supplies variants selected inside the native player.
 * - When `embedLink` is present (exclusive), the frontend renders an iframe.
 * - The two branches are mutually exclusive.
 */
export type GetStreamResponse = EntryResolvedPlayerStream | EntryEmbedFallback

/**
 * Normalized embedded player entry consumed by the featured media detail component.
 */
export interface EntryPlayer extends EntryResolvedPlayerStream {
  /** Whether the backend supplied an embed link instead of native stream variants. */
  isEmbed?: boolean
  /** The unique identifier for the player. */
  id: string
  /** The display label for the player. */
  label: string
  /** The public web URL opened externally when the direct link is not suitable. */
  webLink: string | null
  /** The name of the player. */
  name: string | null
  /** The audio language code for this player (`original` for the original version). */
  lang: string | null
  /** Languages available as subtitles burned into this player's video, if any. */
  langSubtitles: string[]
  /** Provenance tag for the embedded subtitles (`embedded` when burned into the video). */
  langSubtitlesSource: string | null
  /** The resolver configuration for this player. */
  resolver: EntryPlayerResolver | null

}

/**
 * Normalized paged season payload consumed by the entry details component.
 */
export interface EntryEpisodePage {
  /** The current page number. */
  currentPage: number
  /** Whether there are more pages available. */
  haveMore: boolean
  /** The episodes on the current page. */
  episodes: EntryEpisode[]
  /** Optional provider URL to request for the next page. */
  nextUrl?: string | null
}

/**
 * Normalized season entry consumed by the featured media detail component.
 *
 * A season can provide episodes eagerly (embedded in `episodes[]`) or lazily
 * (via `link` for dynamic loading through `get_season`). When both are present,
 * the frontend prefers the embedded episodes.
 */
export interface EntrySeason {
  /** The unique identifier for the season. */
  id: string
  /** The display label for the season. */
  label: string | null
  /** The link to fetch season details dynamically. */
  link: string | null
  /** The list of episodes in this season. */
  episodes: EntryEpisode[]
}

/**
 * Normalized paged recommendations section consumed by the entry details component.
 *
 * A source provides either immediate cards (`items`) or a deferred `link`
 * resolved through `get_recommendations`. `null` means the source exposed no
 * usable recommendations section.
 */
export interface EntryRecommendations {
  /** Stable provider identifier for a recommendation subsection. */
  key?: string
  /** Provider title displayed above the cards. */
  label?: string
  /** Independently loaded recommendation subsections. */
  subsections?: EntryRecommendations[]
  /** Recommendation cards already available. */
  items: MediaItem[]
  /** Deferred recommendations link resolved through `get_recommendations`. */
  link: string | null
  /** Current page number for deferred loading. */
  currentPage: number
  /** Whether a next page is available through `get_recommendations`. */
  haveMore: boolean
}

/**
 * Channel identity shared by entry and category responses.
 */
export interface ChannelAttribution {
  /** Display name of the channel. */
  name: string
  /** Optional standalone logo URL for the channel. */
  logo: string | null
}

/** Channel attribution and navigation parameters exposed for an entry. */
export interface EntryChannel extends ChannelAttribution {
  /** Category request parameters forwarded to `get_category` on navigation. */
  request: Record<string, string>
}

/**
 * Normalized detailed media entry returned by the backend `get_entry` query.
 */
export interface EntryDetails {
  /** The source identifier for the entry. */
  source: string
  /** The internal API URL to fetch entry details. */
  entryUrl: string | null
  /** The primary title of the entry. */
  title: string | null
  /** Optional channel attribution with its category destination. */
  channel: EntryChannel | null
  /** The alternative title label for the entry. */
  alternativeTitleLabel: string | null
  /** The URL to the trailer for this entry. */
  trailerUrl: string | null
  /** Optional resolver used to retrieve an ephemeral trailer stream on demand. */
  trailerResolver: EntryTrailerResolver | null
  /** The collection of available players for this entry. */
  players: Collection<EntryPlayer>
  /** The description of the entry. */
  description: string | null
  /** The URL for the poster image. */
  imagePosterUrl: string | null
  /** The URL for the portrait-oriented thumbnail. */
  imagePortraitUrl: string | null
  /** The URL for the landscape-oriented thumbnail. */
  imageLandscapeUrl: string | null
  /** Generic image URL used when no oriented image is available. */
  imageUrl: string | null
  /** The URL for the logo image. */
  logo: string | null
  /** The URL for the hero banner image. */
  heroImageUrl: string | null
  /** The display label for the year. */
  yearLabel: string | null
  /** The display label for the release date. */
  releaseDateLabel: string | null
  /** The display label for the expiration date. */
  expireLabel: string | null
  /** The display label for the duration. */
  durationLabel: string | null
  /** The display label for the season count. */
  seasonCountLabel: string | null
  /** The display label for the audio language. */
  audioLanguageLabel: string | null
  /** The display label for the subtitle language. */
  subtitleLanguageLabel: string | null
  /** The content advisor rating label. */
  contentAdvisorLabel: string | null
  /** Labels for the themes associated with this entry. */
  themeLabels: string[]
  /** Labels for the genres associated with this entry. */
  genreLabels: string[]
  /** Labels for the cast members. */
  castingLabels: string[]
  /** Labels for the directors. */
  directorLabels: string[]
  /** The list of seasons for this entry. */
  seasons: EntrySeason[]
  /** Optional editorial recommendations section, or null when the source exposes none. */
  recommendations: EntryRecommendations | null
  /** The score or rating for this entry. */
  score: number | null
  /** Normalized paid-access indicator, or null when no paid offer applies. */
  price: string | null
}
