import type { ResolvedVideoMediaSource } from '@/services/players'
import type { VideoJsPlayerState } from '@/types/media'
import type { SubtitleTranslationFile } from '@/types/translation'
import type {
  VideoJsPlayer,
  VideoJsRemoteTextTrackHandle,
  VideoJsSourceInput,
  VideoJsMediaRendererProps,
  VideoJsTextTrackHandle,
  VideoJsTextTrackListHandle,
} from './types'
import type { QualityController } from './qualityController'
import type { StoryboardController } from './storyboardController'
import type { TimelineHeatmapController } from './timelineHeatmap'
import type { PlayerUiState } from './playerUiState'
import { buildDashKeySystemOptions, isDashSource } from './dash'
import { resolveSpriteThumbnailOptions } from './storyboard'
import { addRemoteSubtitleTracks, clearRemoteSubtitleTracks } from './subtitles'
import {
  applyPersistedPlayerState,
  markAppliedTextTrack,
  prepareTrackPreferenceRestore,
  restorePersistedTrackPreferences,
  restoreTextTrackSettings,
} from './state'
import { applyTextTrackSelection } from './trackPreferences'
import type { VideoJsTrackSelectionConfig } from './trackPreferences'
import { disableControlBarMenuHoverBehavior } from './quality'
import { installSeekOnClick } from './controls'
import { VARIANT_SWITCHING_CLASS } from './constants'

interface SourceControllerOptions {
  props: VideoJsMediaRendererProps
  getPlayer: () => VideoJsPlayer | null
  configurePlayer: (player: VideoJsPlayer) => void
  quality: Pick<QualityController, 'retain' | 'sync' | 'install' | 'reset' | 'captureState'>
  storyboard: Pick<StoryboardController, 'configure' | 'syncInterval' | 'reset'>
  heatmap: Pick<TimelineHeatmapController, 'configure' | 'reset'>
  ui: Pick<PlayerUiState, 'startSource' | 'metadataLoaded' | 'complete'>
  getTrackSelectionConfig?: () => VideoJsTrackSelectionConfig | null | undefined
  onTrackPreferencesApplied?: (player: VideoJsPlayer) => void
}

interface SourceTransition {
  playerState: VideoJsPlayerState | null
  switchTime?: number | null
  switchAutoplay?: boolean
}

/**
 * Owns source transitions, stale-load rejection, temporary listeners and remote tracks.
 * @param options Source props and the narrow collaborating controller interfaces.
 * @returns Source application and cleanup operations for one renderer instance.
 */
export function createSourceController(options: SourceControllerOptions) {
  const {
    props,
    getPlayer,
    configurePlayer,
    quality,
    storyboard,
    heatmap,
    ui,
    getTrackSelectionConfig,
    onTrackPreferencesApplied,
  } = options
  let loadId = 0
  let currentSpriteThumbnailOptions: Record<string, unknown> = {}
  let pendingSourceRestoreCleanup: (() => void) | null = null
  let pendingTrackRestoreCleanup: (() => void) | null = null
  let remoteSubtitleTracks: VideoJsRemoteTextTrackHandle[] = []
  let trackOwner: VideoJsPlayer | null = null
  let translatedSubtitle: AppliedTranslatedSubtitle | null = null
  let isApplyingTranslatedSubtitle = false

  /** Removes transient listeners from the preceding source transition. */
  function clearSourceListeners() {
    pendingSourceRestoreCleanup?.()
    pendingSourceRestoreCleanup = null
  }

  /** Invalidates pending loads and releases all source-owned resources. */
  function reset() {
    ++loadId
    currentSpriteThumbnailOptions = {}
    clearSourceListeners()
    pendingTrackRestoreCleanup?.()
    pendingTrackRestoreCleanup = null
    quality.reset()
    removeTranslatedSubtitle(false)
    if (trackOwner) {
      clearRemoteSubtitleTracks(trackOwner, remoteSubtitleTracks)
    }
    remoteSubtitleTracks = []
    trackOwner = null
    storyboard.reset()
    heatmap.reset()
  }

  /**
   * Applies one downloaded translation as a renderer-owned remote WebVTT track.
   *
   * The active video source is never reapplied, so the current playback position
   * is preserved. The previously selected human track is restored when the
   * translated track is cleared.
   *
   * @param file Complete WebVTT document and display metadata.
   * @param origin Origin to preserve when player state is captured.
   * @returns True when the active player accepted the track.
   */
  function applyTranslatedSubtitle(
    file: SubtitleTranslationFile,
    origin: 'manual' | 'profile' = 'profile',
  ): boolean {
    const player = getPlayer()
    if (!player) {
      return false
    }

    const previousTrack = translatedSubtitle?.previousTrack ??
      findShowingDisplayTextTrack(player)
    removeTranslatedSubtitle(false)

    const objectUrl = URL.createObjectURL(file.blob)
    isApplyingTranslatedSubtitle = true
    let addedTrack: VideoJsRemoteTextTrackHandle | undefined
    try {
      addedTrack = player.addRemoteTextTrack?.(
        {
          kind: 'subtitles',
          src: objectUrl,
          label: file.label,
          srclang: file.lang,
        },
        true,
      ) as VideoJsRemoteTextTrackHandle | undefined
    } finally {
      isApplyingTranslatedSubtitle = false
    }
    const track = addedTrack

    if (!track) {
      URL.revokeObjectURL(objectUrl)
      return false
    }

    track.track.autoTranslate = true
    remoteSubtitleTracks.push(track)
    translatedSubtitle = {
      owner: player,
      track,
      objectUrl,
      previousTrack,
    }
    trackOwner = player
    applyTextTrackSelection(player, track.track)
    markAppliedTextTrack(player, track.track, origin)
    return true
  }

  /** Removes the translated track and restores the subtitle choice it replaced. */
  function clearTranslatedSubtitle(): void {
    removeTranslatedSubtitle(true)
  }

  /** Removes the translated track without restoring the replaced subtitle choice. */
  function discardTranslatedSubtitle(): void {
    removeTranslatedSubtitle(false)
  }

  /**
   * Removes the translated track, releasing its Blob URL exactly once.
   *
   * @param restoreSelection Whether the replaced human track should be selected again.
   */
  function removeTranslatedSubtitle(restoreSelection: boolean): void {
    const applied = translatedSubtitle
    if (!applied) {
      return
    }

    translatedSubtitle = null
    applied.owner.removeRemoteTextTrack?.(applied.track)
    remoteSubtitleTracks = remoteSubtitleTracks.filter((track) => track !== applied.track)
    URL.revokeObjectURL(applied.objectUrl)

    if (
      restoreSelection &&
      applied.previousTrack &&
      hasTextTrack(applied.owner, applied.previousTrack)
    ) {
      applyTextTrackSelection(applied.owner, applied.previousTrack)
    }
  }

  /**
   * Starts playback when requested by props or the source transition.
   * @param player Player receiving the play request.
   * @param autoplayOverride Whether the preceding source was playing.
   */
  function attemptAutoplay(player: VideoJsPlayer, autoplayOverride?: boolean) {
    if (!props.autoplay && !autoplayOverride) return
    const playPromise = player.play()
    if (playPromise) void playPromise.catch(() => {})
  }

  /**
   * Applies a media source while preserving playback and persisted UI preferences.
   * @param player Current Video.js instance.
   * @param source Resolved media source.
   * @param transition Captured state, optional position and playback intent.
   */
  async function applySource(player: VideoJsPlayer, source: ResolvedVideoMediaSource, transition: SourceTransition) {
    restoreTextTrackSettings(player, transition.playerState?.textTrackSettings ?? null)
    if (getTrackSelectionConfig?.()) prepareTrackPreferenceRestore(player, transition.playerState)
    reset()
    heatmap.configure(source.timelineHeatmap)
    const operationId = loadId
    const isCurrent = () => operationId === loadId && getPlayer() === player
    const { playerState, switchTime, switchAutoplay } = transition
    quality.retain(playerState)
    player.error(null)
    ui.startSource(switchAutoplay)

    const resolved = await resolveSpriteThumbnailOptions(source)
    if (!isCurrent()) return
    const trackSelectionConfig = getTrackSelectionConfig?.() ?? undefined
    storyboard.configure(resolved, source)
    const spriteThumbnailOptions = resolved.options
    currentSpriteThumbnailOptions = spriteThumbnailOptions
    trackOwner = player

    let playbackRestored = false
    let playerStateRestored = false

    const restorePlaybackTime = () => {
      if (playbackRestored) {
        return
      }

      const effectiveInitialPlaybackTime = switchTime ?? props.initialPlaybackTime

      if (
        typeof effectiveInitialPlaybackTime !== 'number' ||
        !Number.isFinite(effectiveInitialPlaybackTime) ||
        effectiveInitialPlaybackTime <= 0
      ) {
        return
      }

      const duration = player.duration()
      const safePlaybackTime =
        typeof duration === 'number' && Number.isFinite(duration) && duration > 0
          ? Math.min(effectiveInitialPlaybackTime, Math.max(duration - 2, 0))
          : effectiveInitialPlaybackTime

      if (safePlaybackTime <= 0) {
        return
      }

      const ranges = player.seekable()
      const restoredTime = !Number.isFinite(duration) && ranges && ranges.length > 0
        ? Math.max(ranges.start(0), Math.min(safePlaybackTime, ranges.end(ranges.length - 1)))
        : safePlaybackTime
      player.currentTime(restoredTime)
      playbackRestored = true
    }

    const restorePlayerUiState = () => {
      if (playerStateRestored) {
        return
      }

      const restoredState = playerState && props.volume !== undefined
        ? { ...playerState, volume: props.volume, muted: props.muted ?? false }
        : playerState
      applyPersistedPlayerState(player, restoredState, getTrackSelectionConfig?.() ?? undefined)
      playerStateRestored = true
      onTrackPreferencesApplied?.(player)
    }

    const handleLoadedMetadata = () => {
      if (!isCurrent()) {
        return
      }
      ui.metadataLoaded()
      storyboard.syncInterval(player, source)
      disableControlBarMenuHoverBehavior(player)
      installSeekOnClick(player, {
        controls: props.controls ?? false,
      })
      restorePlaybackTime()
      restorePlayerUiState()
      quality.sync(player, source)

      if (player.readyState() >= 3) {
        ui.complete()
        attemptAutoplay(player, switchAutoplay)
      }
    }

    const handleCanPlay = () => {
      if (!isCurrent()) {
        return
      }
      ui.metadataLoaded()
      storyboard.syncInterval(player, source)
      restorePlaybackTime()
      restorePlayerUiState()
      quality.sync(player, source, true)
      ui.complete()
      attemptAutoplay(player, switchAutoplay)
    }

    const handlePlaying = () => {
      if (!isCurrent()) {
        return
      }
      ui.complete()
      clearSourceListeners()
    }

    configurePlayer(player)
    player.on('loadedmetadata', handleLoadedMetadata)
    player.on('canplay', handleCanPlay)
    player.on('playing', handlePlaying)
    pendingSourceRestoreCleanup = () => {
      player.off('loadedmetadata', handleLoadedMetadata)
      player.off('canplay', handleCanPlay)
      player.off('playing', handlePlaying)
    }
    if (trackSelectionConfig) prepareTrackPreferenceRestore(player, playerState)
    player.src(buildPlayerSource(source, spriteThumbnailOptions))
    addRemoteSubtitleTracks(player, source, remoteSubtitleTracks)
    restorePersistedTrackPreferences(player, playerState, trackSelectionConfig)
    onTrackPreferencesApplied?.(player)

    const audioTracks = player.audioTracks?.()
    const textTracks = player.textTracks?.()
    let reapplyTimer: number | null = null
    const scheduleReapply = () => {
      if (getTrackSelectionConfig?.()) prepareTrackPreferenceRestore(player, playerState)
      if (reapplyTimer !== null) {
        window.clearTimeout(reapplyTimer)
      }
      reapplyTimer = window.setTimeout(() => {
        reapplyTimer = null
        if (!isCurrent()) {
          return
        }
        const nextConfig = getTrackSelectionConfig?.() ?? undefined
        restorePersistedTrackPreferences(player, playerState, nextConfig)
        onTrackPreferencesApplied?.(player)
      }, 150)
    }
    const handleAddTrack = (event: Event) => {
      const eventTrack = (event as Event & { track?: VideoJsTextTrackHandle }).track
      if (isApplyingTranslatedSubtitle || eventTrack?.autoTranslate === true) {
        return
      }
      scheduleReapply()
    }
    audioTracks?.addEventListener?.('addtrack', handleAddTrack)
    textTracks?.addEventListener?.('addtrack', handleAddTrack)
    pendingTrackRestoreCleanup = () => {
      if (reapplyTimer !== null) {
        window.clearTimeout(reapplyTimer)
      }
      audioTracks?.removeEventListener?.('addtrack', handleAddTrack)
      textTracks?.removeEventListener?.('addtrack', handleAddTrack)
    }

    quality.install(player, source)
  }

  /**
   * Replaces a variant of the same video without running player initialization.
   * Shared storyboard and remote tracks remain mounted; only source-owned quality hooks change.
   * @param player Current Video.js instance.
   * @param source Alternative source sharing the current content and timeline.
   * @param resumePlayback Playback intent retained before a failed source stopped playing.
   */
  function replaceVariantSource(player: VideoJsPlayer, source: ResolvedVideoMediaSource, resumePlayback = false): void {
    heatmap.configure(source.timelineHeatmap)
    const operationId = ++loadId
    clearSourceListeners()
    pendingTrackRestoreCleanup?.()
    pendingTrackRestoreCleanup = null
    const isCurrent = () => operationId === loadId && getPlayer() === player
    const position = player.currentTime() ?? 0
    const shouldResume = resumePlayback || !player.paused()
    const state = quality.captureState(player)
    quality.reset()
    quality.retain(state)
    player.error(null)
    let positionRestored = false
    let playbackRequested = false
    player.addClass(VARIANT_SWITCHING_CLASS)

    /** Keeps initial playback overlays suppressed until the replacement is actually playing. */
    const finishSwitch = () => {
      if (isCurrent()) player.removeClass(VARIANT_SWITCHING_CLASS)
    }
    /** Releases suppression after a paused video's replacement frame and seek are ready. */
    const finishPausedSwitch = () => {
      if (!shouldResume && player.readyState() >= 2 && !player.seeking()) finishSwitch()
    }

    /** Restores the shared timeline and track choices after the source becomes usable. */
    const restore = () => {
      if (!isCurrent()) return
      if (!positionRestored && position > 0) {
        const duration = player.duration()
        const ranges = player.seekable()
        const time = typeof duration === 'number' && Number.isFinite(duration) && duration > 0
          ? Math.min(position, Math.max(duration - 2, 0))
          : ranges && ranges.length > 0
            ? Math.max(ranges.start(0), Math.min(position, ranges.end(ranges.length - 1)))
            : position
        player.currentTime(time)
        positionRestored = true
      }
      player.playbackRate(state.playbackRate)
      restorePersistedTrackPreferences(player, state, getTrackSelectionConfig?.() ?? undefined)
      storyboard.syncInterval(player, source)
      quality.sync(player, source)
      if (player.readyState() >= 3) {
        ui.complete()
        if (shouldResume && !playbackRequested) {
          playbackRequested = true
          const playPromise = player.play()
          if (playPromise) void playPromise.catch(finishSwitch)
        }
      }
      finishPausedSwitch()
    }
    player.on('loadedmetadata', restore)
    player.on('canplay', restore)
    player.on('playing', finishSwitch)
    player.on('error', finishSwitch)
    player.on(['loadeddata', 'seeked'], finishPausedSwitch)
    pendingSourceRestoreCleanup = () => {
      player.off('loadedmetadata', restore)
      player.off('canplay', restore)
      player.off('playing', finishSwitch)
      player.off('error', finishSwitch)
      player.off(['loadeddata', 'seeked'], finishPausedSwitch)
      player.removeClass(VARIANT_SWITCHING_CLASS)
    }
    player.src(buildPlayerSource(source, currentSpriteThumbnailOptions))
    quality.install(player, source)
  }

  return {
    applySource,
    replaceVariantSource,
    reset,
    applyTranslatedSubtitle,
    clearTranslatedSubtitle,
    discardTranslatedSubtitle,
    getDownloadableTranslation: () => translatedSubtitle ? {
      link: translatedSubtitle.objectUrl,
      lang: translatedSubtitle.track.track.language,
      label: translatedSubtitle.track.track.label,
    } : null,
  }
}

/** One translated track owned by the source controller. */
interface AppliedTranslatedSubtitle {
  /** Player that received the remote track. */
  owner: VideoJsPlayer
  /** Remote text track handle returned by Video.js. */
  track: VideoJsRemoteTextTrackHandle
  /** Temporary Blob URL that must be revoked with the track. */
  objectUrl: string
  /** Human track selected before the translated track was applied. */
  previousTrack: VideoJsTextTrackHandle | null
}

/**
 * Finds the displayable track currently shown by the player.
 *
 * @param player Active Video.js player.
 * @returns Showing subtitle or caption track, or `null` when subtitles are disabled.
 */
function findShowingDisplayTextTrack(
  player: VideoJsPlayer,
): VideoJsTextTrackHandle | null {
  const tracks = (player.textTracks?.() as unknown as VideoJsTextTrackListHandle | undefined) ?? null
  if (!tracks) {
    return null
  }

  for (let index = 0; index < tracks.length; index += 1) {
    const track = tracks[index]
    if (
      track &&
      (track.kind === 'subtitles' || track.kind === 'captions') &&
      track.mode === 'showing'
    ) {
      return track
    }
  }

  return null
}

/**
 * Checks whether a track is still exposed by the player.
 *
 * @param player Active Video.js player.
 * @param expected Track captured before the translated track was applied.
 * @returns True when the same track handle is still present.
 */
function hasTextTrack(
  player: VideoJsPlayer,
  expected: VideoJsTextTrackHandle,
): boolean {
  const tracks = (player.textTracks?.() as unknown as VideoJsTextTrackListHandle | undefined) ?? null
  if (!tracks) {
    return false
  }

  for (let index = 0; index < tracks.length; index += 1) {
    if (tracks[index] === expected) {
      return true
    }
  }

  return false
}

/**
 * Builds the Video.js source descriptor expected by the source handlers.
 *
 * DASH sources carry their Widevine license URL through `keySystemOptions`, which
 * the DASH source handler forwards to dash.js. HLS and progressive sources keep the
 * Video.js native/EME path.
 *
 * @param source Resolved source selected for playback.
 * @param spriteThumbnailOptions Resolved storyboard configuration for the sprite plugin.
 * @returns Video.js source configuration.
 */
function buildPlayerSource(
  source: ResolvedVideoMediaSource,
  spriteThumbnailOptions: Record<string, unknown>,
): VideoJsSourceInput {
  const sourceInput: VideoJsSourceInput = {
    src: source.src,
    spriteThumbnails: spriteThumbnailOptions,
  }

  if (source.mimeType) {
    sourceInput.type = source.mimeType
  }

  if (isDashSource(source)) {
    const keySystemOptions = buildDashKeySystemOptions(source)

    if (keySystemOptions) {
      sourceInput.keySystemOptions = keySystemOptions
    }
  }

  return sourceInput
}
