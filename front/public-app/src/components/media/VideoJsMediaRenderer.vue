<script setup lang="ts">
import { useAttrs, useTemplateRef, computed, onBeforeUnmount, ref, watch } from 'vue'

import {
  useVideoJsMediaRenderer,
  type VideoJsMediaRendererEmits,
  type VideoJsMediaRendererProps,
} from '@/composables/video/useVideoJsMediaRenderer'
import { markImageUrlFailed, resolveImageUrl } from '@/composables/media/useFailedImageUrls'
import { useI18n } from '@/i18n'
import type { EntryPlayerServerLanguage } from '@/composables/entry-details/entryVideoPlayer'

import MediaCardDetailsContent from '@/components/media-card/MediaCardDetailsContent.vue'

defineOptions({
  inheritAttrs: false,
})

/** Component props with applied defaults. */
const props = withDefaults(defineProps<VideoJsMediaRendererProps & {
  /**
   * Controls visibility of the big play button overlay.
   * When undefined, defaults to the value of the `controls` prop.
   */
  showBigPlayButton?: boolean
  /**
   * Keeps the big play button hidden while the parent surface resolves a new source.
   */
  isExternalLoading?: boolean
}>(), {
  downloadTitle: null,
  downloadPlayerLabel: null,
  videoAriaLabel: null,
  poster: null,
  overlayLogoUrl: null,
  autoplay: false,
  muted: false,
  loop: false,
  controls: false,
  playsinline: false,
  preload: 'metadata',
  ariaHidden: false,
  tabIndex: null,
  initialPlaybackTime: null,
  preservePlaybackOnSourceSwitch: false,
  showEpisodeAutoplayToggle: false,
  isEpisodeAutoplayEnabled: false,
  initialPlayerState: null,
  isExternalLoading: false,
  previousVideoItem: null,
  nextVideoItem: null,
  serviceTitle: null,
  showCinemaToggle: false,
  isCinemaMode: false,
  serverPickerOptions: () => [],
  activePlayerId: null,
})

const emit = defineEmits<VideoJsMediaRendererEmits>()
/** Component attributes. */
const attrs = useAttrs()
/** Template reference to the host element. */
const hostElement = useTemplateRef<HTMLDivElement>('hostElement')
/** Template reference to the video element. */
const videoElement = useTemplateRef<HTMLVideoElement>('videoElement')

/** Video.js media renderer composable results. */
const {
  /** Whether the poster overlay is currently visible. */
  isPosterOverlayVisible,
  /** Whether the poster overlay should be rendered. */
  shouldRenderPosterOverlay,
  /** Whether the video is in initial loading state. */
  isVideoInitialLoading,
  /** Fixed storyboard preview size derived from the sprite cell dimensions. */
  storyboardPreviewSize,
  /** Direction of the prev/next control currently previewed, or null when none is. */
  previewedNavigationDirection,
  /** Shared transient player status message, or null when none is active. */
  playerStatus,
  /** Lifecycle state of the active translated subtitle request. */
  subtitleTranslationStatus,
  /** Last translated subtitle failure, or null. */
  subtitleTranslationFailure,
  /** Language of the active or applied translated subtitle. */
  subtitleTranslationLanguage,
  /** Whether a translated subtitle is being prepared or downloaded. */
  isSubtitleTranslationLoading,
  /** Requests one translated subtitle through the backend file transport. */
  requestSubtitleTranslation,
  /** Cancels the active translated subtitle request. */
  cancelSubtitleTranslation,
  /** Cancels the request and removes the translated track. */
  resetSubtitleTranslation,
  setPlaybackPaused,
  /** Captures timecode and playback intent before a user-driven source change. */
  captureSelectionPlayback,
  /** Dismisses the current translation failure without changing tracks. */
  dismissSubtitleTranslationFailure,
} = useVideoJsMediaRenderer({
  props,
  emit,
  hostElement,
  videoElement,
})

defineExpose({
  setPlaybackPaused,
  captureSelectionPlayback,
  requestSubtitleTranslation,
  cancelSubtitleTranslation,
  resetSubtitleTranslation,
  dismissSubtitleTranslationFailure,
  subtitleTranslationStatus,
  subtitleTranslationFailure,
  subtitleTranslationLanguage,
  isSubtitleTranslationLoading,
})

/** No language available for one paused server picker column. */
const NO_SERVER_LANGUAGE = '—'
/** Template reference of the paused server picker container. */
const pausedServerMenu = useTemplateRef<HTMLElement>('pausedServerMenu')
/** Whether the paused server list is expanded. */
const isPausedServerMenuOpen = ref(false)
/** Listeners owned by the paused server picker. */
const pausedServerListeners = new AbortController()

/** Whether the floating server picker should exist for the current entry. */
const shouldShowPausedServerPicker = computed(() =>
  (props.serverPickerOptions?.length ?? 0) > 1,
)

watch(shouldShowPausedServerPicker, (visible) => {
  if (!visible) isPausedServerMenuOpen.value = false
})

document.addEventListener('pointerdown', (event) => {
  if (!pausedServerMenu.value?.contains(event.target as Node)) {
    isPausedServerMenuOpen.value = false
  }
}, { signal: pausedServerListeners.signal })
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') isPausedServerMenuOpen.value = false
}, { signal: pausedServerListeners.signal })
onBeforeUnmount(() => pausedServerListeners.abort())

/**
 * Formats one compact flag/code language value of the paused server picker.
 * @param language Language metadata prepared by the selection controller.
 * @returns Flag with its two-letter code, or the code alone.
 */
function formatServerLanguageValue(language: EntryPlayerServerLanguage): string {
  return language.flag ? `${language.flag} ${language.code}` : language.code
}

/** @param playerId Identifier of the server selected from the paused overlay. */
function selectPausedServer(playerId: string) {
  isPausedServerMenuOpen.value = false
  emit('select-server', playerId)
}

/** Whether the big play button should be suppressed. */
const isBigPlayButtonSuppressed = computed(() =>
  isVideoInitialLoading.value || props.isExternalLoading,
)

/**
 * Adds a data attribute while loading states should suppress the big play button.
 */
const hostDataAttr = computed(() => {
  if (!isBigPlayButtonSuppressed.value) {
    return { 'data-vjs-initial-loading': undefined }
  }
  return { 'data-vjs-initial-loading': 'true' }
})

/**
 * Apply the data attribute to the root element by merging with attrs.
 */
const mergedAttrs = computed(() => ({
  ...attrs,
  ...hostDataAttr.value,
}))

/**
 * Keeps the storyboard preview size independent from the source sprite cell dimensions.
 *
 * The sprite thumbnail plugin uses `width` and `height` both to crop a cell from the
 * source image and to size its tooltip. The tooltip layout box is resized in the
 * renderer composable instead of CSS-scaled so Video.js measures the displayed size
 * when clamping the tooltip inside the player near the seek bar edges.
 *
 * `storyboardTooltipStyle` exposes the fixed preview size as CSS variables so the
 * layout box is correct synchronously, and counter-scales the time text so it keeps
 * its intended size whatever the source cell dimensions.
 */
const storyboardTooltipStyle = computed(() => {
  const previewSize = storyboardPreviewSize.value

  if (!previewSize) {
    return undefined
  }

  return {
    '--storyboard-preview-width': `${previewSize.displayWidth}px`,
    '--storyboard-preview-height': `${previewSize.displayHeight}px`,
    '--storyboard-preview-background-width': previewSize.columns > 0
      ? `${previewSize.displayWidth * previewSize.columns}px`
      : undefined,
    '--storyboard-preview-display-to-source-scale': String(previewSize.displayToSourceScale),
  }
})

/** Internationalization utilities. */
const { t } = useI18n()

/**
 * Media item previewed by the adjacent-navigation control currently hovered or focused.
 */
const previewedNavigationItem = computed(() => {
  if (previewedNavigationDirection.value === -1) {
    return props.previousVideoItem ?? null
  }

  if (previewedNavigationDirection.value === 1) {
    return props.nextVideoItem ?? null
  }

  return null
})

/** Label describing the navigation direction of the previewed adjacent item. */
const previewedNavigationLabel = computed(() => {
  if (!previewedNavigationItem.value) {
    return null
  }

  return t(
    previewedNavigationDirection.value === -1 ? 'entry.previousVideo' : 'entry.nextVideo',
  )
})

/** Title of the previewed adjacent item, or null when the backend does not provide one. */
const previewedNavigationTitle = computed(() =>
  previewedNavigationItem.value?.title?.trim() || null,
)

/** Poster of the previewed adjacent item, or null when no image can be resolved. */
const previewedNavigationImageUrl = computed(() => {
  const item = previewedNavigationItem.value

  if (!item) {
    return null
  }

  return resolveImageUrl([
    item.imageLandscapeUrl,
    item.imagePosterUrl,
    item.imagePortraitUrl,
    item.imageUrl,
  ])
})
</script>

<template>
  <div
    ref="hostElement"
    v-bind="mergedAttrs"
    class="videojs-media-host"
    :style="storyboardTooltipStyle"
  >
    <video
      ref="videoElement"
      class="video-js videojs-media-element vjs-big-play-centered vjs-theme-city arachnea-videojs-theme"
    />

    <div
      v-if="playerStatus"
      class="videojs-media-status"
      role="status"
      aria-live="polite"
      aria-atomic="true"
    >
      <span v-if="playerStatus.spinner" class="videojs-media-status__spinner" aria-hidden="true" />
      <span class="videojs-media-status__message">{{ playerStatus.text }}</span>
    </div>

    <div
      v-if="shouldRenderPosterOverlay && props.overlayLogoUrl"
      class="videojs-media-overlay"
      :class="{ 'videojs-media-overlay--visible': isPosterOverlayVisible }"
      aria-hidden="true"
    >
      <img
        class="videojs-media-overlay__logo"
        :src="props.overlayLogoUrl"
        alt=""
        @error="markImageUrlFailed(props.overlayLogoUrl)"
      >
    </div>

    <div
      v-if="previewedNavigationItem && previewedNavigationLabel"
      class="videojs-media-navigation-preview"
      role="tooltip"
    >
      <img
        v-if="previewedNavigationImageUrl"
        class="videojs-media-navigation-preview__image"
        :src="previewedNavigationImageUrl"
        alt=""
        @error="markImageUrlFailed(previewedNavigationImageUrl)"
      >

      <div class="videojs-media-navigation-preview__copy">
        <p class="videojs-media-navigation-preview__label">
          {{ previewedNavigationLabel }}
        </p>

        <h3
          v-if="previewedNavigationTitle"
          class="videojs-media-navigation-preview__title"
        >
          {{ previewedNavigationTitle }}
        </h3>

        <MediaCardDetailsContent
          :item="previewedNavigationItem"
          :service-title="props.serviceTitle"
          :hide-source="true"
        />
      </div>
    </div>

    <div
      v-if="shouldShowPausedServerPicker"
      ref="pausedServerMenu"
      class="videojs-media-paused-server"
    >
      <div class="videojs-media-paused-server__actions">
        <button
          type="button"
          class="videojs-media-paused-server__toggle"
          :title="t('player.serverMenu.label')"
          :aria-label="t('player.serverMenu.label')"
          :aria-expanded="isPausedServerMenuOpen"
          @click="isPausedServerMenuOpen = !isPausedServerMenuOpen"
        >
          <span class="mdi mdi-server" aria-hidden="true" />
        </button>

        <button
          v-if="props.showCinemaToggle"
          type="button"
          class="videojs-media-paused-server__toggle"
          :title="t(props.isCinemaMode ? 'player.controls.exitCinema' : 'player.controls.cinema')"
          :aria-label="t(props.isCinemaMode ? 'player.controls.exitCinema' : 'player.controls.cinema')"
          :aria-pressed="props.isCinemaMode"
          @click="emit('update:is-cinema-mode', !props.isCinemaMode)"
        >
          <span
            class="mdi"
            :class="props.isCinemaMode ? 'mdi-arrow-collapse-horizontal' : 'mdi-arrow-expand-horizontal'"
            aria-hidden="true"
          />
        </button>
      </div>

      <div
        v-if="isPausedServerMenuOpen"
        class="videojs-media-paused-server__menu"
        role="menu"
        :aria-label="t('player.serverMenu.label')"
      >
        <div class="videojs-media-paused-server__header" aria-hidden="true">
          <span>{{ t('player.serverMenu.name') }}</span>
          <span>🎧</span>
          <span>⌨</span>
        </div>

        <button
          v-for="option in props.serverPickerOptions"
          :key="option.id"
          type="button"
          class="videojs-media-paused-server__item"
          role="menuitemradio"
          :aria-checked="option.id === props.activePlayerId"
          @click="selectPausedServer(option.id)"
        >
          <span class="videojs-media-paused-server__name">{{ option.label }}</span>
          <span>{{ formatServerLanguageValue(option.audio) }}</span>
          <span>{{ option.subtitles.length ? option.subtitles.map(formatServerLanguageValue).join(' · ') : NO_SERVER_LANGUAGE }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./video-js/host.css"></style>
<style scoped src="./video-js/control-bar.css"></style>
<style scoped src="./video-js/menus.css"></style>
<style scoped src="./video-js/chapters.css"></style>
<style scoped src="./video-js/navigation-preview.css"></style>
<style scoped src="./video-js/pausedServer.css"></style>
<style src="./video-js/pausedServerVisibility.css"></style>
