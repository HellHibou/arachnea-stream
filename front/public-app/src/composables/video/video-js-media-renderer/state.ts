import { REMAINING_TIME_CLASS } from '@/composables/video/video-js-media-renderer/constants'
import { isDashGeneratedAudioTrackId } from '@/composables/video/video-js-media-renderer/dash'
import {
  getSelectedQualityLabel,
  normalizeQualityPreferenceLabel,
} from '@/composables/video/video-js-media-renderer/quality'
import {
  applyAudioTrackSelection,
  applyTextTrackSelection,
  createTrackPreference as createSelectedTrackPreference,
  findMatchingAudioTrack,
  findMatchingTextTrack,
  findPrioritySubtitleTrack,
  resolveTrackProfile,
  areTextTrackPreferencesEqual,
  areTrackPreferencesEqual,
  type VideoJsTrackSelectionConfig,
  type VideoJsTrackSelectionResult,
} from '@/composables/video/video-js-media-renderer/trackPreferences'
import type {
  VideoJsAudioTrackHandle,
  VideoJsAudioTrackListHandle,
  VideoJsCurrentSource,
  VideoJsPlayer,
  VideoJsTechHandle,
  VideoJsTextTrackHandle,
  VideoJsTextTrackListHandle,
  VideoJsTextTrackSettingsHandle,
} from '@/composables/video/video-js-media-renderer/types'
import { t } from '@/i18n'
import { normalizeLanguageCode } from '@/utils'
import type {
  VideoJsPlayerState,
  VideoJsTextTrackPreference,
  VideoJsTextTrackSettings,
  VideoJsTrackPreference,
} from '@/types/media'

/** Manual choices and the last programmatic selection for one player. */
interface TrackPreferenceContext {
  audioTrack: VideoJsTrackPreference | null
  textTrack: VideoJsTextTrackPreference | null
  applied: VideoJsTrackSelectionResult | null
  pending: boolean
}

/** Track preference history isolated by player instance. */
const trackPreferenceContexts = new WeakMap<VideoJsPlayer, TrackPreferenceContext>()

/**
 * Clears manual choices after an explicit change to the track selection settings.
 * @param player Player whose cached choices must be replaced by its profiles.
 */
export function resetManualTrackPreferences(player: VideoJsPlayer): void {
  trackPreferenceContexts.set(player, {
    audioTrack: null,
    textTrack: null,
    applied: null,
    pending: true,
  })
}

/**
 * Records a text track applied outside the normal profile restore flow.
 *
 * @param player Player owning the applied selection.
 * @param track Text track that was just shown.
 * @param origin Origin to preserve when the next state is captured.
 */
export function markAppliedTextTrack(
  player: VideoJsPlayer,
  track: VideoJsTextTrackHandle,
  origin: 'manual' | 'profile' = 'profile',
): void {
  const context = trackPreferenceContexts.get(player) ?? {
    audioTrack: null,
    textTrack: null,
    applied: null,
    pending: false,
  }
  context.applied = {
    audioTrack: context.applied?.audioTrack ?? null,
    textTrack: {
      ...createSelectedTrackPreference(track),
      mode: 'showing',
      origin,
    },
  }
  context.pending = false
  trackPreferenceContexts.set(player, context)
}

/**
 * Returns the origin of the last programmatically applied subtitle track.
 *
 * @param player Player whose applied subtitle is inspected.
 * @returns Applied origin, or `null` when no track was recorded.
 */
export function getAppliedTextTrackOrigin(
  player: VideoJsPlayer,
): 'manual' | 'profile' | null {
  return trackPreferenceContexts.get(player)?.applied?.textTrack?.origin ?? null
}

/**
 * Keeps engine track-list changes from being captured as manual choices.
 * @param player Player about to rebuild or extend its track lists.
 * @param state Initial preferences, used only when this player has no history.
 */
export function prepareTrackPreferenceRestore(player: VideoJsPlayer, state: VideoJsPlayerState | null): void {
  if (!state) return
  const context = trackPreferenceContexts.get(player)
  if (context) {
    context.pending = true
  } else {
    trackPreferenceContexts.set(player, {
      audioTrack: state.audioTrack?.origin !== 'profile' ? state.audioTrack : null,
      textTrack: state.textTrack.origin !== 'profile' ? state.textTrack : null,
      applied: null,
      pending: true,
    })
  }
}

/** Keys for text track settings that can be persisted. */
const TEXT_TRACK_SETTINGS_KEYS = [
  'backgroundColor',
  'backgroundOpacity',
  'color',
  'edgeStyle',
  'fontFamily',
  'fontPercent',
  'textOpacity',
  'windowColor',
  'windowOpacity',
] as const

/** Set of text track kinds that should be displayed. */
const DISPLAY_TEXT_TRACK_KINDS = new Set(['captions', 'subtitles'])

/** Default text track preference representing disabled state. */
const DISABLED_TEXT_TRACK_PREFERENCE: VideoJsTextTrackPreference = {
  id: null,
  language: null,
  label: null,
  kind: null,
  mode: 'disabled',
}

/**
 * Normalizes a track field value to a string or null.
 *
 * @param value - Value to normalize.
 * @returns Trimmed string or null if not a valid string.
 */
function normalizeTrackField(value: unknown): string | null {
  return typeof value === 'string' && value.trim() ? value.trim() : null
}

/**
 * Checks if a text track should be displayed.
 *
 * @param track - Text track to check.
 * @returns True when the track kind is in the displayable set.
 */
function isDisplayTextTrack(track: VideoJsTextTrackHandle): boolean {
  return Boolean(track.kind && DISPLAY_TEXT_TRACK_KINDS.has(track.kind))
}

/**
 * Gets the text track settings handle from the player.
 *
 * @param player - Video.js player instance.
 * @returns Text track settings handle or null.
 */
function getTextTrackSettings(player: VideoJsPlayer): VideoJsTextTrackSettingsHandle | null {
  const settings = player.textTrackSettings ??
    (player.getChild?.('textTrackSettings') as VideoJsTextTrackSettingsHandle | null | undefined)

  return settings ?? null
}

/**
 * Gets the audio track list handle from the player.
 *
 * @param player - Video.js player instance.
 * @returns Audio track list handle or null.
 */
function getAudioTracks(player: VideoJsPlayer): VideoJsAudioTrackListHandle | null {
  return (player.audioTracks?.() as unknown as VideoJsAudioTrackListHandle | undefined) ?? null
}

/**
 * Gets the text track list handle from the player.
 *
 * @param player - Video.js player instance.
 * @returns Text track list handle or null.
 */
function getTextTracks(player: VideoJsPlayer): VideoJsTextTrackListHandle | null {
  return (player.textTracks?.() as unknown as VideoJsTextTrackListHandle | undefined) ?? null
}

/**
 * Captures the currently selected audio track from the player.
 *
 * @param player - Video.js player instance.
 * @returns Audio track preference or null if none selected.
 */
function captureSelectedAudioTrack(player: VideoJsPlayer): VideoJsTrackPreference | null {
  const audioTracks = getAudioTracks(player)

  if (!audioTracks) {
    return null
  }

  for (let index = 0; index < audioTracks.length; index += 1) {
    const track = audioTracks[index]

    if (track?.enabled) {
      return createSelectedTrackPreference(track)
    }
  }

  return null
}

/**
 * Captures the currently selected text track from the player.
 *
 * @param player - Video.js player instance.
 * @returns Text track preference or disabled preference if none selected.
 */
function captureSelectedTextTrack(player: VideoJsPlayer): VideoJsTextTrackPreference {
  const textTracks = getTextTracks(player)

  if (!textTracks) {
    return DISABLED_TEXT_TRACK_PREFERENCE
  }

  for (let index = 0; index < textTracks.length; index += 1) {
    const track = textTracks[index]

    if (track?.mode === 'showing' && isDisplayTextTrack(track)) {
      return {
        ...createSelectedTrackPreference(track),
        mode: 'showing',
      }
    }
  }

  return DISABLED_TEXT_TRACK_PREFERENCE
}

/**
 * Captures the current text track settings from the player.
 *
 * @param player - Video.js player instance.
 * @returns Text track settings object or null if no settings available.
 */
function captureTextTrackSettings(player: VideoJsPlayer): VideoJsTextTrackSettings | null {
  const values = getTextTrackSettings(player)?.getValues?.()

  if (!values) {
    return null
  }

  const settings: VideoJsTextTrackSettings = {}

  TEXT_TRACK_SETTINGS_KEYS.forEach((key) => {
    const value = values[key]

    if (typeof value === 'string' && value.trim()) {
      settings[key] = value.trim()
    } else if (typeof value === 'number' && Number.isFinite(value)) {
      settings[key] = value
    }
  })

  return Object.keys(settings).length ? settings : null
}

/**
 * Calculates a match score between a track and a preference.
 * Higher scores indicate better matches. Identifiers generated by the DASH source
 * handler are ignored so that language, kind and label keep driving the match.
 *
 * @param track - Track to match.
 * @param preference - Preference to match against.
 * @returns Match score (0-100).
 */
function getTrackMatchScore(
  track: VideoJsAudioTrackHandle | VideoJsTextTrackHandle,
  preference: VideoJsTrackPreference,
): number {
  const id = normalizeTrackField(track.id)
  const language = normalizeLanguageCode(track.language)
  const label = normalizeTrackField(track.label)
  const kind = normalizeTrackField(track.kind)

  if (preference.id && id === preference.id && !isDashGeneratedAudioTrackId(preference.id)) {
    return 100
  }

  let score = 0

  if (language && language === normalizeLanguageCode(preference.language)) {
    score += 30
  }

  if (preference.kind && kind === preference.kind) {
    score += 20
  }

  if (preference.label && label === preference.label) {
    score += 10
  }

  return score
}

/**
 * Finds the best matching track for a given preference.
 *
 * @param tracks - Array-like collection of tracks.
 * @param preference - Preference to match.
 * @param filter - Optional filter function for tracks.
 * @returns Best matching track or null.
 */
function findBestMatchingTrack<T extends VideoJsAudioTrackHandle | VideoJsTextTrackHandle>(
  tracks: ArrayLike<T>,
  preference: VideoJsTrackPreference,
  filter: (track: T) => boolean = () => true,
): T | null {
  let matchingTrack: T | null = null
  let matchingScore = 0

  for (let index = 0; index < tracks.length; index += 1) {
    const track = tracks[index]

    if (!track || !filter(track)) {
      continue
    }

    const score = getTrackMatchScore(track, preference)

    if (score > matchingScore) {
      matchingTrack = track
      matchingScore = score
    }
  }

  return matchingTrack
}

/**
 * Restores the audio track selection based on preference.
 *
 * @param player - Video.js player instance.
 * @param preference - Audio track preference to restore.
 */
function restoreAudioTrack(player: VideoJsPlayer, preference: VideoJsTrackPreference | null) {
  if (!preference) {
    return
  }

  const audioTracks = getAudioTracks(player)

  if (!audioTracks) {
    return
  }

  const matchingTrack = findBestMatchingTrack(audioTracks, preference)

  if (!matchingTrack) {
    return
  }

  for (let index = 0; index < audioTracks.length; index += 1) {
    const track = audioTracks[index]

    if (track) {
      track.enabled = track === matchingTrack
    }
  }
}

/**
 * Restores the text track selection based on preference.
 *
 * @param player - Video.js player instance.
 * @param preference - Text track preference to restore.
 */
function restoreTextTrack(
  player: VideoJsPlayer,
  preference: VideoJsTextTrackPreference | null | undefined,
) {
  const textTracks = getTextTracks(player)

  if (!textTracks) {
    return
  }

  if (!preference || preference.mode === 'disabled') {
    for (let index = 0; index < textTracks.length; index += 1) {
      const track = textTracks[index]

      if (track && isDisplayTextTrack(track)) {
        track.mode = 'disabled'
      }
    }

    return
  }

  const matchingTrack = findBestMatchingTrack(textTracks, preference, isDisplayTextTrack)

  if (!matchingTrack) {
    return
  }

  for (let index = 0; index < textTracks.length; index += 1) {
    const track = textTracks[index]

    if (track && isDisplayTextTrack(track)) {
      track.mode = track === matchingTrack ? 'showing' : 'disabled'
    }
  }
}

/**
 * Restores the text track settings based on preference.
 *
 * @param player - Video.js player instance.
 * @param settings - Text track settings to restore.
 */
export function restoreTextTrackSettings(
  player: VideoJsPlayer,
  settings: VideoJsTextTrackSettings | null,
) {
  if (!settings) {
    return
  }

  const textTrackSettings = getTextTrackSettings(player)

  if (!textTrackSettings) {
    return
  }

  textTrackSettings.setValues?.(settings)
  textTrackSettings.updateDisplay?.()
}

/**
 * Captures the part of the player UI state that should survive a source switch.
 *
 * @param player Video.js player currently bound to the renderer.
 * @param preferredQualityLabel Explicit manual quality preference when already known.
 * @returns Snapshot of the reusable player state.
 */
export function capturePlayerState(
  player: VideoJsPlayer,
  preferredQuality: string | null,
): VideoJsPlayerState {
  const playerElement = player.el()
  const volume = player.volume()
  const muted = player.muted()
  const playbackRate = player.playbackRate()
  const isFullscreen = player.isFullscreen()
  const quality = normalizeQualityPreferenceLabel(
    getSelectedQualityLabel(player) ?? preferredQuality,
  )

  const audioTrack = annotateTrackOrigin(player, captureSelectedAudioTrack(player))
  const textTrack = annotateTextTrackOrigin(player, captureSelectedTextTrack(player))
  const context = trackPreferenceContexts.get(player)
  if (context) {
    if (audioTrack && audioTrack.origin === 'manual') {
      context.audioTrack = audioTrack
      if (context.applied) context.applied.audioTrack = audioTrack
    }
    if (textTrack.origin === 'manual') {
      context.textTrack = textTrack
      if (context.applied) context.applied.textTrack = textTrack
    }
  }

  return {
    volume: typeof volume === 'number' && Number.isFinite(volume) ? volume : 1,
    muted: Boolean(muted),
    playbackRate:
      typeof playbackRate === 'number' && Number.isFinite(playbackRate) && playbackRate > 0
        ? playbackRate
        : 1,
    quality,
    audioTrack,
    textTrack,
    textTrackSettings: captureTextTrackSettings(player),
    isFullscreen: Boolean(isFullscreen),
    showsRemainingTime: playerElement instanceof HTMLElement
      ? playerElement.classList.contains(REMAINING_TIME_CLASS)
      : false,
  }
}

/**
 * Annotates one captured audio track preference with its origin.
 *
 * When the captured track matches the last applied selection, its origin is
 * preserved; otherwise it is a new manual choice.
 *
 * @param player Player owning the applied selection.
 * @param preference Captured audio track preference.
 * @returns Preference with an `origin` field.
 */
function annotateTrackOrigin(
  player: VideoJsPlayer,
  preference: VideoJsTrackPreference | null,
): VideoJsTrackPreference | null {
  if (trackPreferenceContexts.get(player)?.pending) {
    return preference ? { ...preference, origin: 'profile' } : null
  }
  const lastApplied = trackPreferenceContexts.get(player)?.applied
  if (!preference || !lastApplied?.audioTrack) {
    return preference ? { ...preference, origin: 'manual' } : null
  }

  const matchesApplied = areTrackPreferencesEqual(
    preference,
    lastApplied.audioTrack,
  )

  return {
    ...preference,
    origin: matchesApplied ? lastApplied.audioTrack.origin : 'manual',
  }
}

/**
 * Annotates one captured text track preference with its origin.
 *
 * When the captured track matches the last applied selection, its origin is
 * preserved; otherwise it is a new manual choice.
 *
 * @param player Player owning the applied selection.
 * @param preference Captured text track preference.
 * @returns Preference with an `origin` field.
 */
function annotateTextTrackOrigin(
  player: VideoJsPlayer,
  preference: VideoJsTextTrackPreference,
): VideoJsTextTrackPreference {
  if (trackPreferenceContexts.get(player)?.pending) {
    return { ...preference, origin: 'profile' }
  }
  const lastApplied = trackPreferenceContexts.get(player)?.applied
  if (!lastApplied?.textTrack) {
    return { ...preference, origin: 'manual' }
  }

  const matchesApplied = areTextTrackPreferencesEqual(
    preference,
    lastApplied.textTrack,
  )

  return {
    ...preference,
    origin: matchesApplied ? lastApplied.textTrack.origin : 'manual',
  }
}

/**
 * Resolves the quality that should survive one source switch.
 *
 * @param preferredQuality Manual quality preference captured during the session.
 * @param playerState Persisted Video.js state snapshot captured before the switch.
 * @returns Preferred quality for the next source.
 */
export function resolveRetainedQuality(
  preferredQuality: string | null,
  playerState: VideoJsPlayerState | null,
): string | null {
  const normalizedPreferredQuality = normalizeQualityPreferenceLabel(preferredQuality)

  if (normalizedPreferredQuality) {
    return normalizedPreferredQuality
  }

  return normalizeQualityPreferenceLabel(playerState?.quality ?? null)
}

/**
 * Synchronizes the accessible labels applied to the clickable timer control.
 *
 * @param playerElement Root player element enhanced by Video.js.
 * @param currentTimeElement Native elapsed time control.
 * @param remainingTimeElement Native remaining time control.
 */
export function syncTimerToggleState(
  playerElement: HTMLElement,
  currentTimeElement: HTMLElement,
  remainingTimeElement: HTMLElement,
) {
  const nextActionLabel = playerElement.classList.contains(REMAINING_TIME_CLASS)
    ? t('player.showElapsedTime') : t('player.showRemainingTime')

  for (const timerElement of [currentTimeElement, remainingTimeElement]) {
    timerElement.setAttribute('role', 'button')
    timerElement.tabIndex = 0
    timerElement.setAttribute('title', nextActionLabel)
    timerElement.setAttribute('aria-label', nextActionLabel)
  }
}

/**
 * Synchronizes the remaining-time display mode from one stored player state.
 *
 * @param player Video.js player currently bound to the renderer.
 * @param showsRemainingTime Indicates whether the remaining timer should stay visible.
 */
export function restoreTimerDisplayState(player: VideoJsPlayer, showsRemainingTime: boolean) {
  const playerElement = player.el()

  if (!(playerElement instanceof HTMLElement)) {
    return
  }

  playerElement.classList.toggle(REMAINING_TIME_CLASS, showsRemainingTime)

  const currentTimeElement = playerElement.querySelector<HTMLElement>('.vjs-current-time')
  const remainingTimeElement = playerElement.querySelector<HTMLElement>('.vjs-remaining-time')

  if (currentTimeElement && remainingTimeElement) {
    syncTimerToggleState(playerElement, currentTimeElement, remainingTimeElement)
  }
}

/**
 * Applies playback and track state once a source is ready. Subtitle appearance
 * is restored separately before loading, so later user edits stay intact.
 *
 * @param player Video.js player currently bound to the renderer.
 * @param state Persisted player state that should be restored.
 * @param trackSelectionConfig Optional profiles used when no manual choice matches.
 */
export function applyPersistedPlayerState(
  player: VideoJsPlayer,
  state: VideoJsPlayerState | null,
  trackSelectionConfig?: VideoJsTrackSelectionConfig,
) {
  if (!state) {
    return
  }

  if (trackSelectionConfig) prepareTrackPreferenceRestore(player, state)

  if (Number.isFinite(state.volume)) {
    player.volume(Math.min(Math.max(state.volume, 0), 1))
  }

  player.muted(state.muted)

  if (Number.isFinite(state.playbackRate) && state.playbackRate > 0) {
    player.playbackRate(state.playbackRate)
  }

  restorePersistedTrackPreferences(player, state, trackSelectionConfig)

  restoreTimerDisplayState(player, state.showsRemainingTime)
}

/**
 * Reapplies only the persisted audio and subtitle choices after a streaming
 * engine has replaced its track lists.
 * HLS restoration waits for initial audio loading to finish so VHS can initialize its renditions.
 *
 * @param player Video.js player whose track lists were renewed.
 * @param state Persisted player state containing the track preferences.
 * @param trackSelectionConfig Optional track selection configuration. When
 *   provided, manual choices take precedence over ordered profiles. Manual
 *   choices captured during playback remain available across source changes.
 */
export function restorePersistedTrackPreferences(
  player: VideoJsPlayer,
  state: VideoJsPlayerState | null,
  trackSelectionConfig?: VideoJsTrackSelectionConfig,
) {
  if (!state) {
    return
  }

  const vhs = (player.tech(true) as VideoJsTechHandle | null)?.vhs
  if (vhs && typeof vhs.representations !== 'function') return

  if (!trackSelectionConfig) {
    if (state.audioTrack?.origin !== 'profile') restoreAudioTrack(player, state.audioTrack)
    if (state.textTrack.origin !== 'profile') restoreTextTrack(player, state.textTrack)
    return
  }

  let context = trackPreferenceContexts.get(player)
  if (!context) {
    context = {
      audioTrack: state.audioTrack?.origin !== 'profile' ? state.audioTrack : null,
      textTrack: state.textTrack.origin !== 'profile' ? state.textTrack : null,
      applied: null,
      pending: true,
    }
    trackPreferenceContexts.set(player, context)
  }

  const resolved = resolveTrackProfile(
    player, trackSelectionConfig.profiles, trackSelectionConfig.allowAudioDescription,
  )
  const manualAudio = findMatchingAudioTrack(player, context.audioTrack)
  const manualText = findMatchingTextTrack(player, context.textTrack)
  const manualDisabled = context.textTrack?.mode === 'disabled'
  const audioTrack = manualAudio ?? resolved.audioTrack
  const textTrack = manualDisabled ? null : manualText ?? (
    resolved.profile.subtitles === 'auto'
      ? findPrioritySubtitleTrack(player, trackSelectionConfig.subtitleLanguagePriority)
      : null
  )

  applyAudioTrackSelection(player, audioTrack)
  context.applied = {
    audioTrack: audioTrack ? {
      ...createSelectedTrackPreference(audioTrack),
      origin: manualAudio ? 'manual' : 'profile',
    } : null,
    textTrack: {
      ...applyTextTrackSelection(player, textTrack),
      origin: manualDisabled || manualText ? 'manual' : 'profile',
    },
  }
  context.pending = false
}

/**
 * Returns the source URL currently associated with a Video.js playback event.
 *
 * @param player Video.js player currently bound to the renderer.
 * @param fallbackSourceUrl Source URL used when Video.js does not report one.
 * @returns Source URL reported by Video.js, or the provided fallback.
 */
export function getPlaybackEventSourceUrl(
  player: VideoJsPlayer,
  fallbackSourceUrl: string,
): string | null {
  const currentSource = player.currentSource() as VideoJsCurrentSource | null
  const sourceUrl = currentSource?.src ?? fallbackSourceUrl

  return sourceUrl || null
}
