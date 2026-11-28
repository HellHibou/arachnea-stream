<script setup lang="ts">
import { computed, onUnmounted, watch } from 'vue'
import Background from './Background.vue'
import EntryDetailsHeroContent from './entry-details/EntryDetailsHeroContent.vue'
import EntryDetailsMetadata from './entry-details/EntryDetailsMetadata.vue'
import EntryDetailsPosterPanel from './entry-details/EntryDetailsPosterPanel.vue'
import ScrollToTopButton from '@/components/ScrollToTopButton.vue'
import { useScrollToTop } from '@/composables/useScrollToTop'
import { useServiceMetadata } from '@/composables/useServiceMetadata'
import { APP_TITLE } from '@/constants'
import { useI18n } from '@/i18n'

import type { EntryChannel, EntryPlayer } from '@/types/entry'
import type { EntryPlayerLanguageOption } from '@/composables/entry-details/entryVideoPlayer'
import type { ResolvedPlayerMediaSource } from '@/services/players'
import type { MediaItem, ThumbnailImageFit } from '@/types/media'

/**
  * Props accepted by the shared entry details shell.
  */
  interface Props {
    /** Error message to display when loading fails. */
    errorMessage: string | null
    /** Whether the component is currently loading content. */
    isLoading: boolean
    /** Whether the component has content to display. */
    hasContent: boolean
    /** Title to display during loading state. */
    loadingTitle?: string
    /** Description to display during loading state. */
    loadingDescription?: string
    /** URL of the background video to display. */
    backgroundVideoUrl: string | null
    /** Fully resolved background video source, including optional DRM configuration. */
    backgroundVideoSource?: ResolvedPlayerMediaSource | null
    /** URL of the hero background image to display. */
    heroBackgroundUrl: string | null
    /** URL of the portrait-oriented hero background image. */
    heroBackgroundPortraitUrl: string | null
    /** URL of the landscape-oriented hero background image. */
    heroBackgroundLandscapeUrl: string | null
    /** Whether the background should have animation effects. */
    isBackgroundAnimated?: boolean
    /** How the background image should fit its container. */
    backgroundImageFit?: ThumbnailImageFit
    /** Whether to use catalog banners as the background source. */
    useCatalogBannersAsBackground?: boolean
    /** Mode used to render embedded iframe players. */
    securityMode?: 'unsafe' | 'confirmation' | 'safe'
    /** Primary title to display for the entry. */
    displayTitle: string
    /** URL of the poster frame image to display. */
    posterFrameImageUrl: string | null
    /** Whether the poster frame should use contain sizing. */
    posterFrameUsesContain: boolean
    /** Whether to show the trailer action button. */
    showTrailerAction: boolean
    /** Label for the trailer action button. */
    trailerActionLabel: string
    /** URL to the entry detail page. */
    entryUrl: string | null
    /** Source identifier for the entry. */
    source: string | null
    /** Optional channel attribution linking to the channel category. */
    channel?: EntryChannel | null
    /** Alternative title label to display. */
    alternativeTitleLabel: string | null
    /** Currently selected playable title. */
    selectedPlayableTitle: string | null
    /** Whether to show adjacent navigation controls. */
    showAdjacentNavigation?: boolean
    /** Whether there is a previous playable item. */
    hasPreviousPlayable?: boolean
    /** Whether there is a next playable item. */
    hasNextPlayable?: boolean
    /** Title of the previous playable item. */
    previousPlayableTitle?: string | null
    /** Title of the next playable item. */
    nextPlayableTitle?: string | null
    /** Media item of the previous playable episode. */
    previousPlayableItem?: MediaItem | null
    /** Media item of the next playable episode. */
    nextPlayableItem?: MediaItem | null
    /** Whether to show the bookmark action button. */
    showBookmarkAction?: boolean
    /** Whether the entry is currently bookmarked. */
    isBookmarked?: boolean
    /** Whether to show the trailer player. */
    showTrailerPlayer: boolean
    /** Whether to show the main media player. */
    showMediaPlayer: boolean
    /** Trailer media source for the player. */
    trailerMediaSource: ResolvedPlayerMediaSource | null
    /** Main media source for the player. */
    mediaSource: ResolvedPlayerMediaSource | null
    /** URL to open the media in a new tab. */
    mediaOpenUrl: string | null
    /** Whether the media player is currently loading. */
    isMediaPlayerLoading: boolean
    /** Error message from the media player. */
    mediaPlayerErrorMessage: string | null
    /** Whether to show player controls. */
    showPlayerControls: boolean
    /** Whether to show the language selector. */
    showLanguageSelector: boolean
    /** Whether to show the player selector. */
    showPlayerSelector: boolean
    /** Available language options for the player. */
    availableLanguages: EntryPlayerLanguageOption[]
    /** Currently active language key. */
    activeLanguageKey: string | null
    /** Filtered list of available players. */
    filteredPlayers: EntryPlayer[]
    /** Currently active player ID. */
    activePlayerId: string | null
    /** URL of the media poster image. */
    mediaPosterUrl: string | null
    /** URL of the trailer poster image. */
    trailerPosterUrl: string | null
    /** URL of the media overlay logo. */
    mediaOverlayLogoUrl: string | null
    /** Description text to display for the entry. */
    displayDescription: string
    /** Initial playback time in seconds. */
    initialPlaybackTime: number | null
    /** Whether media should autoplay. */
    mediaAutoplay: boolean
    /** Whether to prefer persisted media surface. */
    preferPersistedMediaSurface: boolean
    /** Whether to show autoplay toggle control. */
    showAutoplayToggle?: boolean
    /** Whether autoplay is currently enabled. */
    isAutoplayEnabled?: boolean
    /** Whether to display content in full width mode. */
    isFullWidthContent?: boolean
    /** Whether the player offers the cinema page layout. @default false */
    allowCinemaMode?: boolean
    /** Whether the episode column is visible in cinema mode. @default true */
    showEpisodeList?: boolean
    /** List of metadata badges to display. */
    metadataBadges: string[]
    /** List of topic chips to display. */
    topicChips: string[]
    /** Genre text to display. */
    genreText: string | null
    /** Year label to display. */
    yearLabel: string | null
    /** Release date label to display. */
    displayReleaseDateLabel: string | null
    /** Expiration date label to display. */
    displayExpireLabel: string | null
    /** Content advisor label to display. */
    contentAdvisorLabel: string | null
    /** Audio language label to display. */
    audioLanguageLabel: string | null
    /** Subtitle language label to display. */
    subtitleLanguageLabel: string | null
    /** Duration label to display. */
    displayDurationLabel: string | null
    /** Casting text to display. */
    castingText: string | null
    /** Director text to display. */
    directorText: string | null
    /** Score to display for the entry. */
    score: number | null
    /** Normalized paid-access indicator for the entry. */
    price?: string | null
 }

/** Component props with applied defaults. */
const props = withDefaults(defineProps<Props>(), {
   isBackgroundAnimated: false,
   backgroundImageFit: 'contain',
   showAdjacentNavigation: false,
   hasPreviousPlayable: false,
   hasNextPlayable: false,
   previousPlayableTitle: null,
   nextPlayableTitle: null,
   previousPlayableItem: null,
   nextPlayableItem: null,
   showBookmarkAction: true,
   isBookmarked: false,
   showAutoplayToggle: false,
   isAutoplayEnabled: false,
   isFullWidthContent: false,
   allowCinemaMode: false,
   showEpisodeList: true,
   heroBackgroundPortraitUrl: null,
   heroBackgroundLandscapeUrl: null,
   useCatalogBannersAsBackground: true,
    securityMode: 'safe',
    price: null,
  })
/** Internationalization utilities. */
const { t } = useI18n()
/** Cinema layout synchronized with the parent episode controller; defaults to false. */
const isCinemaMode = defineModel<boolean>('isCinemaMode', { default: false })

/** Service metadata utilities. */
const { getService } = useServiceMetadata()

/** Metadata for the entry source, used as the service label of the player previews. */
const sourceMetadata = computed(() => getService(props.source))
/** Display title for the backend service attached to the entry. */
const serviceTitle = computed(() =>
  sourceMetadata.value?.title?.trim() || props.source?.trim() || null,
)

/** Resolved loading title with fallback to translated default. */
const loadingTitle = computed(() => props.loadingTitle ?? t('entry.loadingTitle'))
/** Resolved loading description with fallback to translated default. */
const loadingDescription = computed(() => props.loadingDescription ?? t('entry.loadingMessage'))

/**
 * Builds the browser tab title from the entry title, the selected playable title
 * when available, and the application title.
 */
const pageTitle = computed(() => {
  let parts = props.displayTitle

  const selectedPlayableTitle = props.selectedPlayableTitle?.trim()
  if (selectedPlayableTitle && selectedPlayableTitle !== props.displayTitle) {
    parts += ' - ' + selectedPlayableTitle;
  }

  parts += ' - ' + APP_TITLE;
  return parts;
})

/** Updates the browser tab title whenever the page title changes. */
watch(pageTitle, (title) => {
  document.title = title
}, { immediate: true })

/** Restores the default application title when the component is unmounted. */
onUnmounted(() => {
  document.title = APP_TITLE
})

/** Whether the autoplay toggle should be shown based on props. */
const resolvedShowAutoplayToggle = computed(() =>
  props.showAutoplayToggle && (props.hasPreviousPlayable || props.hasNextPlayable)
)

/** Scroll-to-top button state and handler. */
const { showScrollToTop, scrollToTop } = useScrollToTop({
  target: 'title-section',
  shouldShow: () => {
    const playerSection = document.getElementById('player-section')

    if (!playerSection) {
      return window.scrollY > 400
    }

    return playerSection.getBoundingClientRect().bottom < 0 && window.scrollY > 200
  },
})

const emit = defineEmits<{
  /** Emitted when navigating to adjacent playable entries. */
  'step-playable': [offset: -1 | 1]
  /** Emitted when navigating to adjacent playable entries from the player control bar. */
  'step-playable-autoplay': [offset: -1 | 1]
  /** Emitted when the bookmark toggle is clicked. */
  'toggle-bookmark': []
  /** Emitted when the trailer toggle is clicked. */
  'toggle-trailer': []
  /** Emitted when the active language key changes. */
  'update:active-language-key': [value: string | null]
  /** Emitted to remember the current language selection. */
  'remember-current-language': []
  /** Emitted when the active player ID changes. */
  'update:active-player-id': [value: string | null]
  /** Emitted to remember the current player selection. */
  'remember-current-player': []
  /** Emitted when playback progress updates. */
  'update:playback-progress': [value: number | null, duration: number | null, immediate?: boolean]
  /** Emitted when autoplay enabled state changes. */
  'update:is-autoplay-enabled': [value: boolean]
  /** Emitted when media playback starts. */
  'playback-started': [sourceUrl: string | null]
  /** Emitted when media playback ends. */
  'playback-ended': []
  /** Emitted when the active Video.js source fails. */
  'source-error': []
}>()
</script>

<template>
    <section class="entry-details">
      <Background
        :video-url="props.backgroundVideoUrl"
        :video-source="props.backgroundVideoSource"
        :image-url="null"
        :image-portrait-url="props.useCatalogBannersAsBackground ? props.heroBackgroundPortraitUrl : null"
        :image-landscape-url="props.useCatalogBannersAsBackground ? props.heroBackgroundLandscapeUrl : null"
        :is-animated="props.isBackgroundAnimated"
        :image-fit="props.backgroundImageFit"
      />

     <article
       class="entry-details__shell"
       :class="{ 'entry-details__shell--loading': props.isLoading }"
     >
       <div v-if="props.errorMessage" class="entry-details__state">
         <h2 class="entry-details__state-title">{{ t('catalog.loadingErrorTitle') }}</h2>
         <p class="entry-details__state-copy">
           {{ props.errorMessage }}
         </p>
       </div>

       <div v-else-if="props.isLoading && !props.hasContent" class="entry-details__state">
         <h2 class="entry-details__state-title">{{ loadingTitle }}</h2>
         <p class="entry-details__state-copy">
           {{ loadingDescription }}
         </p>
       </div>

       <div
         v-else-if="props.hasContent"
         class="entry-details__content"
         :class="{
           'entry-details__content--full-width': props.isFullWidthContent,
           'entry-details__content--cinema': isCinemaMode,
           'entry-details__content--cinema-no-episodes': isCinemaMode && !props.showEpisodeList,
         }"
       >
         <EntryDetailsPosterPanel
           v-if="!props.isFullWidthContent"
           :display-title="props.displayTitle"
           :poster-frame-image-url="props.posterFrameImageUrl"
           :poster-frame-uses-contain="props.posterFrameUsesContain"
           :show-trailer-action="props.showTrailerAction"
           :trailer-action-label="props.trailerActionLabel"
            :entry-url="props.entryUrl"
            :source="props.source"
            :channel="props.channel ?? null"
            :show-source-entry-action="props.securityMode !== 'safe'"

           @toggle-trailer="emit('toggle-trailer')"
         />

         <div
           v-if="!props.isFullWidthContent"
           class="entry-details__body"
         >
            <EntryDetailsHeroContent
              ref="playerSectionRef"
              :show-cinema-toggle="props.allowCinemaMode"
              :is-cinema-mode="isCinemaMode"
              @update:is-cinema-mode="isCinemaMode = $event"
              :display-title="props.displayTitle"
              :alternative-title-label="props.alternativeTitleLabel"
              :selected-playable-title="props.selectedPlayableTitle"
              :show-adjacent-navigation="props.showAdjacentNavigation"
               :has-previous-playable="props.hasPreviousPlayable"
               :has-next-playable="props.hasNextPlayable"
               :previous-playable-title="props.previousPlayableTitle"
               :next-playable-title="props.nextPlayableTitle"
               :previous-playable-item="props.previousPlayableItem"
               :next-playable-item="props.nextPlayableItem"
               :service-title="serviceTitle"
              :show-bookmark-action="props.showBookmarkAction"
              :is-bookmarked="props.isBookmarked"
              :show-trailer-player="props.showTrailerPlayer"
              :show-media-player="props.showMediaPlayer"
              :trailer-media-source="props.trailerMediaSource"
              :media-source="props.mediaSource"
              :media-open-url="props.mediaOpenUrl"
              :is-media-player-loading="props.isMediaPlayerLoading"
              :media-player-error-message="props.mediaPlayerErrorMessage"
              :show-player-controls="props.showPlayerControls"
              :show-language-selector="props.showLanguageSelector"
              :show-player-selector="props.showPlayerSelector"
              :available-languages="props.availableLanguages"
              :active-language-key="props.activeLanguageKey"
              :filtered-players="props.filteredPlayers"
              :active-player-id="props.activePlayerId"
              :media-poster-url="props.mediaPosterUrl"
              :trailer-poster-url="props.trailerPosterUrl"
              :media-overlay-logo-url="props.mediaOverlayLogoUrl"
              :security-mode="props.securityMode"
              :display-description="props.displayDescription"
              :initial-playback-time="props.initialPlaybackTime"
              :media-autoplay="props.mediaAutoplay"
              :prefer-persisted-media-surface="props.preferPersistedMediaSurface"
              :show-autoplay-toggle="resolvedShowAutoplayToggle"
              :is-autoplay-enabled="props.isAutoplayEnabled"
              @step-playable="emit('step-playable', $event)"
              @step-playable-autoplay="emit('step-playable-autoplay', $event)"
              @toggle-bookmark="emit('toggle-bookmark')"
              @update:active-language-key="emit('update:active-language-key', $event)"
              @remember-current-language="emit('remember-current-language')"
              @update:active-player-id="emit('update:active-player-id', $event)"
              @remember-current-player="emit('remember-current-player')"
              @update:playback-progress="(value: number | null, duration: number | null, immediate?: boolean) => emit('update:playback-progress', value, duration, immediate)"
              @update:is-autoplay-enabled="emit('update:is-autoplay-enabled', $event)"
              @playback-started="emit('playback-started', $event)"
              @playback-ended="emit('playback-ended')"
              @source-error="emit('source-error')"
           >
             <template #metadata>
               <EntryDetailsMetadata
                 :metadata-badges="props.metadataBadges"
                 :topic-chips="props.topicChips"
                 :genre-text="props.genreText"
                 :year-label="props.yearLabel"
                 :display-release-date-label="props.displayReleaseDateLabel"
                 :display-expire-label="props.displayExpireLabel"
                 :content-advisor-label="props.contentAdvisorLabel"
                 :audio-language-label="props.audioLanguageLabel"
                 :subtitle-language-label="props.subtitleLanguageLabel"
                 :display-duration-label="props.displayDurationLabel"
                 :casting-text="props.castingText"
                 :director-text="props.directorText"
                 :score="props.score"
                 :price="props.price"
               />
             </template>
           </EntryDetailsHeroContent>

           <div class="entry-details__catalog">
             <slot />
           </div>
         </div>

         <div
           v-else
           class="entry-details__list-only-content"
         >
           <slot />
         </div>
       </div>

        <!-- Slot rendered full width below the poster/body grid (e.g. recommendations rail). -->
        <div v-if="props.hasContent" class="entry-details__below">
          <slot name="below" />
        </div>
     </article>

     <ScrollToTopButton
       v-if="showScrollToTop"
       @click="scrollToTop"
     />
   </section>
 </template>

<style scoped>
.entry-details {
   position: relative;
   z-index: 1;
 }

.entry-details__shell {
   position: relative;
   z-index: 1;
   overflow: hidden;
   border-radius: 0;
   background: var(--bg-transparent);
   box-shadow: none;
   isolation: isolate;
 }

.entry-details__shell--loading {
   min-height: 320px;
 }

.entry-details__content,
.entry-details__state {
   position: relative;
   z-index: 1;
 }

.entry-details__content {
   display: grid;
   grid-template-columns: minmax(220px, 400px) minmax(0, 1fr);
   gap: 28px;
   padding: 28px;
 }

.entry-details__content--full-width {
   grid-template-columns: 1fr;
 }

.entry-details__list-only-content {
   display: grid;
   gap: 28px;
 }

.entry-details__state {
   display: grid;
   gap: 10px;
   min-height: 260px;
   padding: 28px;
   align-content: center;
   text-align: center;
 }

.entry-details__state-title {
   font-size: clamp(1.6rem, 1.42rem + 0.8vw, 2.2rem);
   font-weight: 800;
 }

.entry-details__state-copy {
   max-width: 580px;
   margin: 0 auto;
   color: var(--text-secondary);
 }

.entry-details__body {
   display: grid;
   gap: 18px;
   min-width: 0;
   align-content: start;
 }

.entry-details__catalog {
   min-width: 0;
 }

 /* Full-width area below the poster/body grid (recommendations rail). */
 .entry-details__below {
   position: relative;
   z-index: 1;
   padding: 0 28px 28px;
 }

@media (max-width: 1120px) {
   .entry-details__content {
     grid-template-columns: 1fr;
   }
 }

@media (max-width: 720px) {
   .entry-details__content,
   .entry-details__state {
     padding: 18px;
   }

   .entry-details__below {
     padding: 0 18px 18px;
   }
 }

.entry-details__content--cinema {
   gap: 8px;
   margin-top: 10px;
   padding: 4px;
   grid-template-columns: minmax(0, 1fr);
   grid-template-areas:
     'player'
     'episodes'
     'title'
     'poster'
     'description'
     'metadata';
   align-items: start;
 }

.entry-details__content--cinema .entry-details__body {
   display: contents;
 }

.entry-details__content--cinema .entry-details__poster-panel {
   grid-area: poster;
   width: 100%;
   max-width: 400px;
 }

.entry-details__content--cinema .entry-details-metadata {
   grid-area: metadata;
   min-width: 0;
 }

.entry-details__content--cinema .entry-details__catalog {
   grid-area: episodes;
 }

.entry-details__content--cinema-no-episodes {
   grid-template-areas:
     'player'
     'title'
     'poster'
     'description'
     'metadata';
 }

.entry-details__content--cinema-no-episodes .entry-details__catalog {
   display: none;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details-episodes) {
   gap: 4px;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details-episodes > .entry-details__season-single-eyebrow) {
   display: none;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__seasons) {
   display: flex;
   align-items: center;
   gap: 10px;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__season-single-eyebrow) {
   font-size: 0.65rem;
   line-height: 1.2;
   letter-spacing: 0.03em;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__seasons > .entry-details__season-single-eyebrow) {
   margin-inline-start: 5px;
   font-size: 1.05rem;
   white-space: nowrap;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__select-field) {
   flex: 1;
   min-width: 0;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__select) {
   width: min(100%, 220px);
   min-width: 0;
   min-height: 40px;
   padding: 6px 10px;
   font-size: 1rem;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.entry-details__episodes) {
   padding: 4px;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.media-card-collection),
.entry-details__content--cinema .entry-details__catalog :deep(.media-card__list-body) {
   gap: 4px;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.media-card--list) {
   gap: 8px;
   padding: 6px;
 }

.entry-details__content--cinema .entry-details__catalog :deep(.media-card__preview-title--list) {
    font-size: 1rem;
  }

@media (min-width: 1121px) {
   .entry-details__content--cinema {
     --cinema-stage-height: max(0px, calc(100dvh - var(--app-toolbar-height, 64px) - 34px));
     --cinema-episodes-width: 36%;
     --cinema-player-width: calc(100% - var(--cinema-episodes-width) - 12px);
     display: flow-root;
     padding-top: calc(var(--cinema-stage-height) + 12px);
   }

   .entry-details__content--cinema.entry-details__content--cinema-no-episodes {
     --cinema-episodes-width: 0px;
     --cinema-player-width: calc(100% - 8px);
   }

   .entry-details__content--cinema .entry-details__poster-panel {
     float: left;
     width: 400px;
     max-width: 100%;
     margin: 0 12px 8px 0;
   }

   .entry-details__content--cinema .entry-details-metadata {
     margin: 8px 0;
   }

   .entry-details__content--cinema :deep(.entry-details__description) {
     margin-left: 412px;
   }

   .entry-details__content--cinema .entry-details__catalog {
     position: absolute;
     top: 4px;
     right: 4px;
     width: var(--cinema-episodes-width);
     height: var(--cinema-stage-height);
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.entry-details-episodes) {
     display: flex;
     flex-direction: column;
     height: 100%;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.entry-details__seasons),
   .entry-details__content--cinema .entry-details__catalog :deep(.entry-details__season-single-eyebrow) {
     flex-shrink: 0;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.entry-details__episodes) {
     flex: 1;
     min-height: 0;
     max-height: none;
   }

   /* Float the episode thumbnail so long copy wraps underneath it instead of
      staying in the narrow column beside it. */
   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape) {
     display: block;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card__list-poster) {
     float: left;
     width: 144px;
     margin: 0 8px 4px 0;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card__list-copy),
   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card__list-body),
   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card-details) {
     display: block;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card__list-body > * + *) {
     margin-top: 4px;
   }

   .entry-details__content--cinema .entry-details__catalog :deep(.media-card--list.media-card--landscape .media-card-details > * + *) {
     margin-top: 8px;
   }
 }

</style>
