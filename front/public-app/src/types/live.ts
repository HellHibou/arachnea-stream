import type { LiveSelectionTarget, MediaItem } from './media'

/** A bounded request window, expressed as Unix seconds: [start, end[. */
export interface LiveGuideWindow {
  start: number
  end: number
}

/** Program presentation follows the existing media title and artwork conventions. */
export interface LiveProgram extends Pick<MediaItem,
  'title' | 'alternativeTitleLabel' | 'overview' | 'imagePosterUrl' | 'imagePortraitUrl' |
  'imageLandscapeUrl' | 'imageUrl' | 'themeLabels' | 'audioLabel' | 'durationLabel'> {
  id: string
  key: string | null
  title: string
  start: number
  /** Unknown ends remain absent and cannot establish that a program is current. */
  end?: number
}

/** Channel identity and presentation remain independent of its optional guide. */
export interface LiveChannel extends MediaItem {
  source: string
  entryUrl: string
  live: LiveSelectionTarget
  logoUrl: string | null
  programs: LiveProgram[]
}
