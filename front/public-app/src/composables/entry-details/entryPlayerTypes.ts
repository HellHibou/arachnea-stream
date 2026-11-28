import type { Ref } from 'vue'
import type { EntryDetails, EntryPlayableItem } from '@/types/entry'

/**
 * Options accepted by the entry video player controller.
 */
export interface UseEntryVideoPlayerOptions {
  /**
   * Loaded entry details driving the active player state.
   */
  details: Ref<EntryDetails | null>
  /**
   * Playable item currently selected in the built-in player.
   */
  selectedPlayableItem: Ref<EntryPlayableItem | null>
  /** Security mode used to gate embedded trailer sources. */
  securityMode: Ref<'unsafe' | 'confirmation' | 'safe'>
  /** Whether a trailer resolver should also resolve for the decorative background. */
  useTrailerAsBackground: Ref<boolean>
}

/**
 * Display-ready language option rendered in the embedded player selector.
 */
export interface EntryPlayerLanguageOption {
  /** The stable language key used for selection. */
  key: string
  /** The human-readable language label displayed in the UI. */
  label: string
}

/**
 * Display-ready subtitle option rendered in the embedded-subtitle selector.
 */
export interface EntryPlayerSubtitleOption {
  /** The stable subtitle key used for selection, or `none` for no embedded subtitles. */
  key: string
  /** The human-readable subtitle label displayed in the UI. */
  label: string
}

/** Flag and two-letter code displayed for one server language. */
export interface EntryPlayerServerLanguage {
  /** Flag emoji, or null when no known language is available. */
  flag: string | null
  /** Uppercase two-letter code, or an em dash when unknown. */
  code: string
}

/** Result of the last attempt to open one server in the in-player picker. */
export type EntryPlayerServerStatus = 'untested' | 'ok' | 'error' | 'warning'

/** One row of the server picker displayed in the player control bar. */
export interface EntryPlayerServerOption {
  /** Player identifier used to activate this server. */
  id: string
  /** Name displayed for this server. */
  label: string
  /** Audio language of this server. */
  audio: EntryPlayerServerLanguage
  /** Embedded-subtitle languages of this server, sorted by code. */
  subtitles: EntryPlayerServerLanguage[]
  /** Last known result of opening this server, or `untested` when never tried. */
  status: EntryPlayerServerStatus
}
