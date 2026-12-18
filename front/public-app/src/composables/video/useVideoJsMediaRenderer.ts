import videojs from 'video.js'
import 'video.js/dist/video-js.css'
import '@videojs/themes/dist/city/index.css'
import 'videojs-contrib-quality-menu/dist/videojs-contrib-quality-menu.css'
import 'videojs-contrib-eme'
import 'videojs-contrib-quality-menu'
import 'videojs-hotkeys'
import 'videojs-sprite-thumbnails'
import { onBeforeUnmount, shallowRef, watch } from 'vue'

import { formatLanguageLabel, isKnownLanguageCode } from '@/services/languages'
import type { ResolvedVideoMediaSource } from '@/services/players'
import { useStorage } from '@/services/storage'
import { t } from '@/i18n'
import type { VideoJsTextTrackSettings } from '@/types/media'
import { markImageUrlFailed } from '@/composables/media/useFailedImageUrls'
import {
  PLAYBACK_RATES,
  REMAINING_TIME_CLASS,
} from './video-js-media-renderer/constants'
import {
  installAdaptiveControlBarMenuPositioning, installExclusiveControlBarMenus, installPlaybackRateBadge,
  installTimerToggle, syncPrevNextVideoControls, syncCinemaControl,
} from './video-js-media-renderer/controls'
import { installStableFullscreenBridge } from './video-js-media-renderer/fullscreen'
import {
  installAutoSkipChapters, installChapterOverlay, installChapterSegments,
  installSkipChapterButton, SKIP_CHAPTER_BUTTON_TYPES, type SkipChapterType,
} from './video-js-media-renderer/chapters'
import { installChapterMenuButton } from './video-js-media-renderer/chapterMenu'
import { installDownloadMenu } from './video-js-media-renderer/downloadMenu'
import { installOverflowMenu } from './video-js-media-renderer/overflowMenu'
import { installServerMenu } from './video-js-media-renderer/serverMenu'
import { installDashPeriodChapters, isDashSource } from './video-js-media-renderer/dash'
import {
  isDurationAvailable, isLiveStream, syncDurationAvailabilityState, updateLiveProgressBar,
} from './video-js-media-renderer/live'
import { installPictureInPictureStyles } from './video-js-media-renderer/pictureInPicture'
import { disableControlBarMenuHoverBehavior } from './video-js-media-renderer/quality'
import {
  getPlaybackEventSourceUrl,
  resetManualTrackPreferences,
  restorePersistedTrackPreferences,
  restoreTextTrackSettings,
} from './video-js-media-renderer/state'
import type { UseVideoJsMediaRendererOptions, VideoJsPlayer } from './video-js-media-renderer/types'
import { installSubtitlePageTranslation, syncSubtitleTrackActiveState } from './video-js-media-renderer/subtitles'
import { syncVideoElementAttributes, installPosterImageErrorHandler } from './video-js-media-renderer/playerAttributes'
import { syncEpisodeAutoplayControl } from './video-js-media-renderer/autoplayMenu'
import { createQualityController } from './video-js-media-renderer/qualityController'
import { createStoryboardController } from './video-js-media-renderer/storyboardController'
import { createTimelineHeatmapController } from './video-js-media-renderer/timelineHeatmap'
import { createSourceController } from './video-js-media-renderer/sourceController'
import { createVariantController } from './video-js-media-renderer/variantController'
import { installVariantMenus } from './video-js-media-renderer/variantMenus'
import { installVariantFailureHandling } from './video-js-media-renderer/variantFailures'
import { createPlayerUiState } from './video-js-media-renderer/playerUiState'
import { createPlayerStatus } from './video-js-media-renderer/playerStatus'
import type { VideoJsTrackSelectionConfig } from './video-js-media-renderer/trackPreferences'
import { useSubtitleTranslationController } from './useSubtitleTranslationController'
import { installAudioMenuFlags, installSubtitleTranslationMenu } from './video-js-media-renderer/subtitleTranslationMenu'

export type {
  VideoJsMediaDimensions,
  VideoJsMediaRendererEmits,
  VideoJsMediaRendererProps,
} from '@/composables/video/video-js-media-renderer/types'

export type { VideoJsSourceInput } from '@/composables/video/video-js-media-renderer/types'

/**
 * Builds the localized translation status message for one target language.
 * @param language Translation target language code, or null.
 * @returns Localized message, or null when no target is known.
 */
function translationStatusText(language: string | null): string | null {
  if (!language) return null
  const label = isKnownLanguageCode(language) ? formatLanguageLabel(language) : language.toLocaleUpperCase()
  return t('player.subtitleTranslation.loading', { language: label })
}

/**
 * Manages the lifecycle and UI integration of one Video.js renderer instance.
 *
 * @param options Component props, emits, and template refs required to control the player.
 * @returns Reactive view state consumed by the renderer component.
 */
export function useVideoJsMediaRenderer(options: UseVideoJsMediaRendererOptions) {
  const { props, emit, hostElement, videoElement } = options
  /** Current active Video.js player instance. */
  const activePlayer = shallowRef<VideoJsPlayer | null>(null)
  const variants = createVariantController(() => props.source, () => ({
    lang: props.initialPlayerState?.audioTrack?.language ?? null,
    quality: props.initialPlayerState?.quality ?? null,
  }))
  const activeSource = variants.source
  let resumeAfterVariantFailure = false
  let variantMenus: ReturnType<typeof installVariantMenus> | null = null
  const ui = createPlayerUiState(options)
  const storage = useStorage()
  const trackParameters = storage.getParameters()
  const subtitleSettingsOpen = shallowRef(false)
  const audioSettingsOpen = shallowRef(false)
  const subtitleAppearance = shallowRef<VideoJsTextTrackSettings | null>(props.initialPlayerState?.textTrackSettings ?? null)

  /** Applies a complete appearance value and persists it through the existing player state event. @param value Subtitle appearance, or null for defaults. */
  function updateSubtitleAppearance(value: VideoJsTextTrackSettings | null): void {
    const player = activePlayer.value
    if (!player) return
    subtitleAppearance.value = value
    player.textTrackSettings?.setDefaults?.()
    restoreTextTrackSettings(player, value ?? {})
    emitCurrentPlayerState(player)
  }

  watch(() => storage.getVideoPlayerPreferences().textTrackSettings, (value, previous) => {
    if (!props.initialPlayerState || JSON.stringify(value) === JSON.stringify(previous)) return
    subtitleAppearance.value = value
    const player = activePlayer.value
    if (player) {
      player.textTrackSettings?.setDefaults?.()
      restoreTextTrackSettings(player, value ?? {})
    }
  }, { deep: true })

  watch(trackParameters['videoPlayer.allowBrowserSubtitleTranslation'], (allowed) => {
    if (activePlayer.value) installSubtitlePageTranslation(activePlayer.value, allowed)
  })

  /** Builds the track selection configuration from current storage parameters. */
  function buildTrackSelectionConfig(): VideoJsTrackSelectionConfig {
    return {
      profiles: trackParameters['videoPlayer.trackProfiles'].value,
      subtitleLanguagePriority: trackParameters['videoPlayer.subtitleLanguagePriority'].value,
      allowAudioDescription: trackParameters['videoPlayer.allowAudioDescription'].value,
    }
  }

  /** Returns current profiles only for players with persisted user controls. */
  function getTrackSelectionConfig(): VideoJsTrackSelectionConfig | undefined {
    return props.initialPlayerState ? buildTrackSelectionConfig() : undefined
  }

  const quality = createQualityController({
    getPlayer: () => activePlayer.value,
    getSourceUrl: () => activeSource.value.src,
    onStateChange: emitCurrentPlayerState,
    getTrackSelectionConfig,
  })
  const storyboard = createStoryboardController({
    getPlayer: () => activePlayer.value,
    getSource: () => activeSource.value,
    hasControls: () => props.controls ?? false,
  })
  const heatmap = createTimelineHeatmapController({
    hasControls: () => props.controls ?? false,
    getLabel: (metric) => t(`player.timelineHeatmap.${metric}`),
  })
  const playerStatus = createPlayerStatus()
  let refreshSubtitleTranslationMenu: (() => void) | null = null
  let refreshAudioMenu: (() => void) | null = null
  let refreshDownloadMenuLabel: (() => void) | undefined
  let refreshOverflowMenuLabel: (() => void) | null = null
  let refreshServerMenu: (() => void) | null = null
  let pendingSelectionPlayback: { time: number | null; wasPlaying: boolean } | null = null
  let disposeSubtitleTranslationMenu: (() => void) | null = null
  let evaluateSubtitleTranslation: ((player: VideoJsPlayer) => void) | null = null
  let ignoreNextPlayerStateEvent = false
  let ignoreNextPlayerStateEventTimer: number | null = null

  watch(
    () => [
      t('player.subtitles.off'), t('player.subtitles.settings'),
      t('player.subtitles.offset'), t('player.subtitles.offsetHint'),
      t('player.playbackRate.label'),
      t('player.controls.audioTrack'), t('player.controls.subtitles'),
      t('player.controls.fullscreen'), t('player.controls.exitFullscreen'),
      t('player.controls.mute'), t('player.controls.unmute'),
      t('player.controls.play'), t('player.controls.pause'),
      t('player.downloadMenu.label'), t('player.serverMenu.label'), t('player.serverMenu.name'),
      t('player.overflowMenu.label'), t('navigation.settings'),
      t('player.timelineHeatmap.replay'), t('player.timelineHeatmap.engagement'), t('player.timelineHeatmap.highlight'),
    ],
    ([
      off, settings, , , playbackRateLabel,
      audioTrack, subtitles, fullscreen, exitFullscreen, mute, unmute, play, pause,
    ]) => {
      videojs.addLanguage('arachnea', {
        'captions and subtitles off': off,
        'subtitles off': off,
        'captions off': off,
        'subtitles settings': settings,
        'captions settings': settings,
        'Playback Rate': playbackRateLabel,
        'Audio Track': audioTrack,
        'Subtitles': subtitles,
        'Fullscreen': fullscreen,
        'Exit Fullscreen': exitFullscreen,
        'Mute': mute,
        'Unmute': unmute,
        'Play': play,
        'Pause': pause,
      })
      refreshSubtitleTranslationMenu?.()
      refreshAudioMenu?.()
      refreshDownloadMenuLabel?.()
      refreshOverflowMenuLabel?.()
      refreshServerMenu?.()
      heatmap.refresh()
    },
    { immediate: true },
  )

  /** Ignores the state event caused by a programmatic translated-track removal. */
  function suppressNextPlayerStateEvent() {
    ignoreNextPlayerStateEvent = true
    if (ignoreNextPlayerStateEventTimer !== null) {
      window.clearTimeout(ignoreNextPlayerStateEventTimer)
    }
    ignoreNextPlayerStateEventTimer = window.setTimeout(() => {
      ignoreNextPlayerStateEvent = false
      ignoreNextPlayerStateEventTimer = null
    }, 0)
  }
  const sources = createSourceController({
    props, getPlayer: () => activePlayer.value,
    configurePlayer: syncExistingPlayerConfiguration, quality, storyboard, heatmap, ui,
    getTrackSelectionConfig,
    onTrackPreferencesApplied: (player) => evaluateSubtitleTranslation?.(player),
  })
  const subtitleTranslation = useSubtitleTranslationController({
    getPlayer: () => activePlayer.value,
    getSource: () => activeSource.value,
    getTrackSelectionConfig,
    getSubtitleLanguagePriority: () =>
      trackParameters['videoPlayer.subtitleLanguagePriority'].value,
    getTranslationByLanguage: () =>
      trackParameters['videoPlayer.subtitleTranslationByLanguage'].value,
    host: {
      apply: (file, options) => sources.applyTranslatedSubtitle(file, options?.origin),
      clear: () => sources.clearTranslatedSubtitle(),
      discard: () => {
        sources.discardTranslatedSubtitle()
        suppressNextPlayerStateEvent()
      },
    },
    onMenuInvalidated: () => refreshSubtitleTranslationMenu?.(),
  })
  evaluateSubtitleTranslation = subtitleTranslation.evaluateAuto

  watch(
    () => [subtitleTranslation.status.value, subtitleTranslation.targetLanguage.value] as const,
    ([status, language]) => {
      if (status !== 'preparing' && status !== 'downloading') {
        playerStatus.clear('translation')
        return
      }
      const text = translationStatusText(language)
      if (text) playerStatus.set('translation', text, true)
      else playerStatus.clear('translation')
    },
    { immediate: true },
  )

  watch(
    () => storage.trackPreferencesRevision,
    () => {
      const player = activePlayer.value
      const config = getTrackSelectionConfig()
      if (!player || !config) return
      subtitleTranslation.resetForPreferences()
      resetManualTrackPreferences(player)
      restorePersistedTrackPreferences(player, quality.captureState(player), config)
      void subtitleTranslation.evaluateAuto(player)
      emitCurrentPlayerState(player)
    },
  )

  /**
   * Persists player UI state using the quality controller's current preference.
   * @param player Player whose state is being saved.
   */
  function emitCurrentPlayerState(player: VideoJsPlayer) {
    if (ignoreNextPlayerStateEvent) {
      ignoreNextPlayerStateEvent = false
      return
    }

    const playerState = captureVariantState(player)
    subtitleTranslation.handlePlayerState(playerState)
    emit('update:player-state', playerState)
  }

  /**
   * Captures engine state while retaining manual file-variant preferences across episodes.
   * @param player Engine whose volume, tracks and timeline preferences are captured.
   */
  function captureVariantState(player: VideoJsPlayer) {
    const state = quality.captureState(player)
    const preference = variants.preferences()
    if (preference.quality && variants.variants.value.some((variant) => variant.quality === preference.quality)) state.quality = preference.quality
    if (preference.lang && variants.variants.value.some((variant) => variant.lang === preference.lang) && (player.audioTracks?.()?.length ?? 0) < 2) {
      state.audioTrack = { id: null, language: preference.lang, label: null, kind: 'audio', origin: 'manual' }
    }
    return state
  }

  /**
   * Emits one sanitized playback position and duration to the parent controller.
   *
   * @param value Playback position in seconds, or `null` when the stored progress should be cleared.
   * @param duration Total media duration in seconds, or `null` when unavailable.
   * @param immediate Whether pause/end should flush pending profile progress.
   */
  function emitPlaybackProgress(value: number | null, duration: number | null = null, immediate = false) {
    const sanitizedPlaybackTime =
      typeof value === 'number' && Number.isFinite(value) && value >= 0
        ? value
        : null
    const sanitizedDuration =
      typeof duration === 'number' && Number.isFinite(duration) && duration > 0
        ? duration
        : null

    emit('update:playback-progress', sanitizedPlaybackTime, sanitizedDuration, immediate)
  }
  /**
   * Notifies the parent controller that playback has effectively started.
   *
   * @param sourceUrl Active source URL reported by the player.
   */
  function emitPlaybackStarted(sourceUrl: string | null) {
    emit('playback-started', sourceUrl)
  }
  /**
   * Notifies the parent controller that playback reached the end of the current source.
   */
  function emitPlaybackEnded() {
    emit('playback-ended')
  }
  /**
   * Applies the reactive accessibility and autoplay attributes directly to the video element.
   *
   * @param player Player receiving the reactive configuration.
   */
  function syncExistingPlayerConfiguration(player: VideoJsPlayer) {
    const element = videoElement.value

    if (element) {
      syncVideoElementAttributes(element, props)
    }
    player.poster(props.poster ?? '')
    installPosterImageErrorHandler(player, props.poster ?? undefined, markImageUrlFailed)
    player.controls(props.controls ?? false)
    player.loop(props.loop ?? false)
    if (props.volume !== undefined) {
      player.volume(props.volume)
    }
    syncEpisodeAutoplayControl(player, props, emit, activePlayer)
    syncPrevNextVideoControls(player, {
      controls: props.controls ?? false,
      showPrevVideoControl: props.showVideoNavigationControls ?? false,
      showNextVideoControl: props.showVideoNavigationControls ?? false,
      previousVideoTitle: props.previousVideoTitle ?? null,
      nextVideoTitle: props.nextVideoTitle ?? null,
      hasPreviousVideo: props.hasPreviousVideo ?? false,
      hasNextVideo: props.hasNextVideo ?? false,
      suppressPreviousVideoTitle: Boolean(props.previousVideoItem),
      suppressNextVideoTitle: Boolean(props.nextVideoItem),
      onPrevVideo: () => {
        emit('navigate-video', -1)
      },
      onNextVideo: () => {
        emit('navigate-video', 1)
      },
      onPrevVideoPreviewChange: (isPreviewed) => {
        ui.previewNavigation(isPreviewed ? -1 : null)
      },
      onNextVideoPreviewChange: (isPreviewed) => {
        ui.previewNavigation(isPreviewed ? 1 : null)
      },
    })
  }
  /**
   * Captures the current timecode and playing state before a user-driven source change.
   */
  function captureSelectionPlayback(): void {
    const player = activePlayer.value
    if (!player) return

    const currentTime = player.currentTime()
    pendingSelectionPlayback = {
      time: typeof currentTime === 'number' && Number.isFinite(currentTime) && currentTime > 0
        ? currentTime
        : null,
      wasPlaying: typeof player.paused === 'function' && !player.paused(),
    }
  }

  /** Saves state, invalidates pending transitions and disposes the current player. */
  function destroyCurrentPlayer() {
    subtitleSettingsOpen.value = false
    audioSettingsOpen.value = false
    refreshAudioMenu = null
    const player = activePlayer.value
    if (player) emitCurrentPlayerState(player)
    variantMenus?.dispose()
    variantMenus = null
    disposeSubtitleTranslationMenu?.()
    disposeSubtitleTranslationMenu = null
    refreshSubtitleTranslationMenu = null
    refreshDownloadMenuLabel = undefined
    refreshOverflowMenuLabel = null
    refreshServerMenu = null
    pendingSelectionPlayback = null
    subtitleTranslation.resetForPlayer()
    sources.reset()
    player?.dispose()
    activePlayer.value = null
    storyboard.dispose()
    heatmap.dispose()
    ui.reset()
  }

  /**
   * Creates the player and attaches instance-scoped integrations once it is ready.
   * @param element Native video element managed by Video.js.
   * @param source Initial source used to install chapter controls.
   */
  function createPlayer(element: HTMLVideoElement, source: ResolvedVideoMediaSource) {
    syncVideoElementAttributes(element, props)
    ui.startSource()

    const player = videojs(element, {
      language: 'arachnea',
      autoplay: props.autoplay ?? false,
      controls: props.controls ?? false,
      loop: props.loop ?? false,
      muted: props.muted ?? false,
      preload: props.preload ?? 'metadata',
      responsive: true,
      fluid: false,
      bigPlayButton: props.showBigPlayButton ?? (props.controls ?? false),
      controlBar: props.controls ?? false,
      inactivityTimeout: props.controls ? 2000 : 0,
      enableDocumentPictureInPicture: props.controls ?? false,
      liveui: true,
      playbackRates: PLAYBACK_RATES,
      // HTML cues remain reachable by page translators, including external tracks.
      html5: {
        nativeCaptions: false,
        nativeTextTracks: false,
        preloadTextTracks: false,
      },
      notSupportedMessage: t('errors.videoNotSupported'),
    }) as VideoJsPlayer

    activePlayer.value = player
    restoreTextTrackSettings(player, props.initialPlayerState?.textTrackSettings ?? null)
    installSubtitlePageTranslation(player, trackParameters['videoPlayer.allowBrowserSubtitleTranslation'].value)
    installStableFullscreenBridge(player, () => hostElement.value)
    installPictureInPictureStyles(player, () => hostElement.value)

    installVariantFailureHandling(player, variants, () => {
      emit('source-error')
      ui.complete()
    }, (resume) => { resumeAfterVariantFailure = resume })

    player.ready(() => {
      if (activePlayer.value !== player) {
        return
      }
      const playerElement = player.el()

      // Initialize plugins after player is fully ready
      if (typeof player.eme === 'function') {
        player.eme()
      }
      if (typeof player.qualityLevels === 'function') {
        player.qualityLevels()
      }
      if (props.controls && typeof player.qualityMenu === 'function') {
        player.qualityMenu({
          defaultResolution: 'none',
          useResolutionLabels: true,
        })
      }
      if (props.controls) {
        variantMenus = installVariantMenus(player, variants)
        variantMenus.refresh()
        refreshDownloadMenuLabel = installDownloadMenu(
          player,
          () => activeSource.value,
          () => props.downloadTitle ?? props.videoAriaLabel,
          sources.getDownloadableTranslation,
          () => props.downloadPlayerLabel,
          (message) => {
            if (message) playerStatus.set('download', message, true)
            else playerStatus.clear('download')
          },
        )?.refreshLabel
        refreshServerMenu = installServerMenu(
          player,
          () => props.serverPickerOptions ?? [],
          () => props.activePlayerId ?? null,
          (playerId) => {
            captureSelectionPlayback()
            emit('select-server', playerId)
          },
        )?.refresh ?? null
      }
      if (props.controls && typeof player.hotkeys === 'function') {
        player.hotkeys({
          enableModifiersForNumbers: false,
          enableVolumeScroll: false,
          seekStep: 5,
          volumeStep: 0.1,
        })
      }
      storyboard.attach(player)
      heatmap.attach(player)

      if (props.controls) {
        refreshAudioMenu = installAudioMenuFlags(player, () => {
          subtitleSettingsOpen.value = false
          audioSettingsOpen.value = true
        })
        void subtitleTranslation.ensureCatalog()
        const subtitleTranslationMenu = installSubtitleTranslationMenu(
          player,
          subtitleTranslation,
          () => {
            subtitleAppearance.value = captureVariantState(player).textTrackSettings
            audioSettingsOpen.value = false
            subtitleSettingsOpen.value = true
          },
        )
        if (subtitleTranslationMenu) {
          refreshSubtitleTranslationMenu = subtitleTranslationMenu.refresh
          disposeSubtitleTranslationMenu = subtitleTranslationMenu.dispose
        }
      }

      if (props.controls) {
        const baseChapters = source.chapters ?? []
        const isAutoskipEnabled = (chapterType: SkipChapterType): boolean => {
          if (!useStorage().getParameters()[`videoPlayer.autoskip.${chapterType}`].value) {
            return false
          }
          // Advertising is skipped unconditionally; other chapter types are
          // only skipped automatically while episode autoplay is enabled.
          return chapterType === 'ads' || (props.isEpisodeAutoplayEnabled ?? false)
        }
        const dashChaptersHandled = isDashSource(source) &&
          installDashPeriodChapters(player, baseChapters, { isAutoskipEnabled })

        if (!dashChaptersHandled && baseChapters.length > 0) {
          installChapterOverlay(player, baseChapters)
          installChapterSegments(player, baseChapters)
          installChapterMenuButton(player, baseChapters)
        }
        if (baseChapters.length > 0) {
          for (const chapterType of SKIP_CHAPTER_BUTTON_TYPES) {
            if (dashChaptersHandled && chapterType === 'ads') {
              continue
            }
            installSkipChapterButton(player, baseChapters, chapterType)
          }
          if (!dashChaptersHandled) {
            installAutoSkipChapters(player, { chapters: baseChapters, isAutoskipEnabled })
          }
        }
      }
      /** Last playback step that was saved to persist progress. */

      quality.attach(player)

      /**
       * Emits the current player state after UI updates have settled.
       */
      const emitPlayerStateAfterUiUpdate = () => {
        window.setTimeout(() => {
          if (activePlayer.value === player) emitCurrentPlayerState(player)
        }, 0)
      }
      /**
       * Handles change events on text track settings.
       * @param event - DOM change event.
       */
      const handleTextTrackSettingsChange = (event: Event) => {
        const target = event.target as HTMLElement | null

        if (!target?.closest('.vjs-text-track-settings')) {
          return
        }
        emitPlayerStateAfterUiUpdate()
      }
      /**
       * Handles click events on text track settings button.
       * @param event - DOM click event.
       */
      const handleTextTrackSettingsClick = (event: Event) => {
        const target = event.target as HTMLElement | null

        if (!target?.closest('.vjs-text-track-settings .vjs-default-button')) {
          return
        }
        emitPlayerStateAfterUiUpdate()
      }
      const audioTracks = player.audioTracks?.()
      const textTracks = player.textTracks?.()

      /**
       * Synchronizes the subtitle icon state and persists the new player state.
       */
      const handleTextTracksChange = () => {
        syncSubtitleTrackActiveState(player)
        emitPlayerStateAfterUiUpdate()
      }

      audioTracks?.addEventListener?.('change', emitPlayerStateAfterUiUpdate)
      textTracks?.addEventListener?.('change', handleTextTracksChange)
      playerElement?.addEventListener('change', handleTextTrackSettingsChange, true)
      playerElement?.addEventListener('click', handleTextTrackSettingsClick, true)

      installTimerToggle(player, {
        controls: props.controls ?? false,
        onStateChange: () => {
          emitCurrentPlayerState(player)
        },
      })
      syncDurationAvailabilityState(player)
      syncEpisodeAutoplayControl(player, props, emit, activePlayer)
      disableControlBarMenuHoverBehavior(player)
      installPlaybackRateBadge(player)
      installExclusiveControlBarMenus(player)
      installAdaptiveControlBarMenuPositioning(player)
      refreshOverflowMenuLabel = installOverflowMenu(player)

      /**
       * Handles duration change events on the player.
       */
      const handleDurationChange = () => {
        syncDurationAvailabilityState(player)

        if (!isDurationAvailable(player)) {
          player.el()?.classList.remove(REMAINING_TIME_CLASS)
        }
        if (!isLiveStream(player) || !player.liveTracker) {
          return
        }
        player.liveTracker.seekable = () => {
          const seekable = player.seekable()
          return seekable && seekable.length > 0 ? seekable : null
        }
        player.liveTracker.liveCurrentTime = () => {
          return player.currentTime() || 0
        }
        updateLiveProgressBar(player)
      }
      player.on('durationchange', handleDurationChange)
      handleDurationChange()

      player.on('timeupdate', () => {
        const currentTime = player.currentTime()

        if (typeof currentTime !== 'number' || !Number.isFinite(currentTime) || currentTime <= 0) {
          return
        }
        if (isLiveStream(player)) {
          updateLiveProgressBar(player)
        }
        emitPlaybackProgress(currentTime, player.duration() ?? null)
      })

      player.on('pause', () => {
        const currentTime = player.currentTime()
        emitPlaybackProgress(typeof currentTime === 'number' ? currentTime : null, player.duration() ?? null, true)
      })

      player.on('volumechange', () => {
        emitCurrentPlayerState(player)
      })

      player.on('progress', () => {
        if (isLiveStream(player)) {
          updateLiveProgressBar(player)
        }
      })

      player.on('seeked', () => {
        if (isLiveStream(player)) {
          updateLiveProgressBar(player)
        }
      })

      player.on('play', ui.hidePoster)
      player.on('playing', () => {
        ui.hidePoster()
        emitPlaybackStarted(getPlaybackEventSourceUrl(player, activeSource.value.src))
      })

      player.on('ended', () => {
        emitPlaybackProgress(player.currentTime() ?? player.duration() ?? null, player.duration() ?? null, true)
        emitPlaybackEnded()
      })

      player.on('dispose', () => {
        audioTracks?.removeEventListener?.('change', emitPlayerStateAfterUiUpdate)
        textTracks?.removeEventListener?.('change', handleTextTracksChange)
        playerElement?.removeEventListener('change', handleTextTrackSettingsChange, true)
        playerElement?.removeEventListener('click', handleTextTrackSettingsClick, true)
      })

      void sources
        .applySource(player, activeSource.value, { playerState: props.initialPlayerState ?? null })
        .finally(() => {
          if (activePlayer.value === player) {
            syncSubtitleTrackActiveState(player)
          }
        })
    })
  }
  watch(
    () => videoElement.value,
    (element) => {
      destroyCurrentPlayer()

      if (!element) {
        return
      }
      createPlayer(element, activeSource.value)
    },
    { immediate: true },
  )

  watch(
    () => activeSource.value,
    (nextSource, previousSource) => {
      if (
        !activePlayer.value ||
        !previousSource ||
        previousSource === nextSource
      ) {
        return
      }
      const player = activePlayer.value
      if (nextSource.sources && nextSource.sources === previousSource.sources) {
        sources.replaceVariantSource(player, nextSource, resumeAfterVariantFailure)
        resumeAfterVariantFailure = false
        return
      }
      const playerState = captureVariantState(player)
      subtitleTranslation.resetForSource()
      emit('update:player-state', playerState)

      const currentTime = player.currentTime()
      const selectionPlayback = pendingSelectionPlayback
      const preservePlayback = props.preservePlaybackOnSourceSwitch || Boolean(selectionPlayback)
      const pendingTime = preservePlayback
        ? selectionPlayback?.time ?? (typeof currentTime === 'number' && Number.isFinite(currentTime) && currentTime > 0
          ? currentTime
          : null)
        : null
      const pendingAutoplay = preservePlayback &&
        (resumeAfterVariantFailure || Boolean(selectionPlayback?.wasPlaying) ||
          (typeof player.paused === 'function' && !player.paused()))
      resumeAfterVariantFailure = false

      void sources.applySource(player, nextSource, {
        playerState, switchTime: pendingTime, switchAutoplay: pendingAutoplay,
      }).finally(() => {
        if (activePlayer.value === player && pendingSelectionPlayback === selectionPlayback) {
          pendingSelectionPlayback = null
        }
      })

      if (selectionPlayback) {
        const restoreSelectionPlayback = () => {
          if (activePlayer.value !== player) return
          const time = player.currentTime()
          if (
            selectionPlayback.time !== null &&
            (typeof time !== 'number' || time < selectionPlayback.time - 0.5)
          ) {
            try {
              player.currentTime(selectionPlayback.time)
            } catch {
              // The media element may reject a seek before its metadata is ready.
            }
          }
          if (selectionPlayback.wasPlaying && typeof player.paused === 'function' && player.paused()) {
            const playRequest = player.play()
            if (playRequest) void playRequest.catch(() => {})
          }
          if (typeof player.paused === 'function' && !player.paused()) {
            detachServerPlaybackRestore()
          }
        }
        const detachServerPlaybackRestore = () => {
          player.off('loadedmetadata', restoreSelectionPlayback)
          player.off('canplay', restoreSelectionPlayback)
          player.off('playing', restoreSelectionPlayback)
          player.off('dispose', detachServerPlaybackRestore)
        }
        player.on('loadedmetadata', restoreSelectionPlayback)
        player.on('canplay', restoreSelectionPlayback)
        player.on('playing', restoreSelectionPlayback)
        player.on('dispose', detachServerPlaybackRestore)
      }
    },
  )

  watch(
    [activePlayer, () => props.controls, () => props.showCinemaToggle, () => props.isCinemaMode,
      () => t('player.controls.cinema'), () => t('player.controls.exitCinema')],
    ([player]) => {
      if (!player) return
      syncCinemaControl(player, {
        controls: props.controls ?? false,
        showCinemaToggle: props.showCinemaToggle ?? false,
        isCinemaMode: props.isCinemaMode ?? false,
        onToggle: () => emit('update:is-cinema-mode', !props.isCinemaMode),
      })
    },
    { flush: 'post' },
  )

  watch(variants.revision, () => {
    variantMenus?.refresh()
    if (activePlayer.value) emitCurrentPlayerState(activePlayer.value)
  }, { flush: 'post' })

  watch(
    () => [props.serverPickerOptions, props.activePlayerId] as const,
    () => refreshServerMenu?.(),
    { flush: 'post' },
  )

  watch(
    [
      () => props.poster,
      () => props.overlayLogoUrl,
      () => props.muted,
      () => props.loop,
      () => props.controls,
      () => props.playsinline,
      () => props.preload,
      () => props.ariaHidden,
      () => props.videoAriaLabel,
      () => props.tabIndex,
    ],
    () => {
      if (!activePlayer.value) {
        return
      }
      syncExistingPlayerConfiguration(activePlayer.value)
    },
  )

  watch(
    () => props.volume,
    (volume) => {
      if (volume !== undefined) {
        activePlayer.value?.volume(volume)
      }
    },
  )

  watch(
    () => props.autoplay,
    (nextAutoplay) => {
      if (videoElement.value) {
        videoElement.value.autoplay = nextAutoplay ?? false
      }
      activePlayer.value?.autoplay(nextAutoplay ?? false)
    },
  )

  watch(
    () => props.isExternalLoading,
    ui.syncLoading,
  )

  watch(
    [
      () => props.showEpisodeAutoplayToggle,
      () => props.isEpisodeAutoplayEnabled,
    ],
    () => {
      if (!activePlayer.value) {
        return
      }
      syncEpisodeAutoplayControl(activePlayer.value, props, emit, activePlayer)
    },
  )

  watch(
    [
      () => props.showVideoNavigationControls,
      () => props.hasPreviousVideo,
      () => props.hasNextVideo,
      () => props.previousVideoTitle,
      () => props.nextVideoTitle,
      () => props.previousVideoItem,
      () => props.nextVideoItem,
    ],
    () => {
      if (!activePlayer.value) {
        return
      }
      syncPrevNextVideoControls(activePlayer.value, {
        controls: props.controls ?? false,
        showPrevVideoControl: props.showVideoNavigationControls ?? false,
        showNextVideoControl: props.showVideoNavigationControls ?? false,
        previousVideoTitle: props.previousVideoTitle ?? null,
        nextVideoTitle: props.nextVideoTitle ?? null,
        hasPreviousVideo: props.hasPreviousVideo ?? false,
        hasNextVideo: props.hasNextVideo ?? false,
        suppressPreviousVideoTitle: Boolean(props.previousVideoItem),
        suppressNextVideoTitle: Boolean(props.nextVideoItem),
        onPrevVideo: () => {
          emit('navigate-video', -1)
        },
        onNextVideo: () => {
          emit('navigate-video', 1)
        },
        onPrevVideoPreviewChange: (isPreviewed) => {
          ui.previewNavigation(isPreviewed ? -1 : null)
        },
        onNextVideoPreviewChange: (isPreviewed) => {
          ui.previewNavigation(isPreviewed ? 1 : null)
        },
      })
    },
  )

  onBeforeUnmount(() => {
    destroyCurrentPlayer()
  })

  /**
   * Applies a playback command without reloading the current source.
   * @param paused Whether to pause or resume playback.
   */
  function setPlaybackPaused(paused: boolean) {
    const player = activePlayer.value
    if (!player) return

    if (paused) {
      player.pause()
    } else {
      void player.play()?.catch(() => {})
    }
  }

  return {
    audioSettingsOpen,
    subtitleSettingsOpen,
    subtitleAppearance,
    updateSubtitleAppearance,
    setPlaybackPaused,
    captureSelectionPlayback,
    isPosterOverlayVisible: ui.isPosterOverlayVisible,
    shouldRenderPosterOverlay: ui.shouldRenderPosterOverlay,
    isVideoInitialLoading: ui.isVideoInitialLoading,
    storyboardPreviewSize: storyboard.storyboardPreviewSize,
    vttStoryboardGrid: storyboard.vttStoryboardGrid,
    previewedNavigationDirection: ui.previewedNavigationDirection,
    playerStatus: playerStatus.current,
    subtitleTranslationStatus: subtitleTranslation.status,
    subtitleTranslationFailure: subtitleTranslation.failure,
    subtitleTranslationLanguage: subtitleTranslation.targetLanguage,
    isSubtitleTranslationLoading: subtitleTranslation.isLoading,
    requestSubtitleTranslation: subtitleTranslation.requestManual,
    cancelSubtitleTranslation: subtitleTranslation.cancel,
    resetSubtitleTranslation: subtitleTranslation.resetForPlayer,
    dismissSubtitleTranslationFailure: subtitleTranslation.clearFailure,
  }
}
