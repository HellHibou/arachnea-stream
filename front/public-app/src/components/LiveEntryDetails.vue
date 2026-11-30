<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch } from 'vue'

import EntryDetails from './EntryDetails.vue'
import EntryDetailsCatalogSection from './entry-details/EntryDetailsCatalogSection.vue'
import {
  getLivePlayers,
  liveTargetMediaItem,
  listLiveMediaItems,
  getStream,
} from '@/services/rustify'
import { formatLanguageDisplayLabel } from '@/services/rustify/primitives/formatting'
import {
  resolveBackendStreamMediaSource,
  resolveIframeMediaSource,
  type ResolvedPlayerMediaSource,
} from '@/services/players'
import { useI18n } from '@/i18n'
import type { EntryDetails as EntryDetailsModel, EntryPlayableItem, EntryPlayer } from '@/types/entry'
import type { EntryPlayerServerStatus } from '@/composables/entry-details/entryPlayerTypes'
import type { LiveSelectionTarget, MediaItem, ThumbnailImageFit } from '@/types/media'
import { MSG_LIVE_TV, MSG_LIVE, MSG_LIVE_PLAYING } from '@/i18n/index.ts';
import { resolveImageUrl } from '@/composables/media/useFailedImageUrls'
import { buildServerPickerOptions } from '@/composables/entry-details/entryPlayerSelection'

/**
  * Props accepted by the live details page.
  */
 interface Props {
   /** Explicit route target and optional catalog presentation. @default null */
   initialTarget?: LiveSelectionTarget | null
   /**
    * Initial live source restored from a direct route.
    * @default null
    */
   initialSource?: string | null
   /**
    * Initial live channel restored from a direct route.
    * @default null
    */
   initialChannel?: string | null
   /**
    * Indicates whether the full-page background should animate.
    * @default false
    */
   isBackgroundAnimated?: boolean
   /**
    * Controls whether the background image should be fully visible or cropped.
    * @default 'contain'
    */
   backgroundImageFit?: ThumbnailImageFit
   /**
    * Indicates whether the catalog background should be displayed.
    * @default true
    */
   useCatalogBannersAsBackground?: boolean
   /**
    * Poster fit mode applied to the live thumbnails.
    * @default 'contain'
    */
   thumbnailImageFit?: ThumbnailImageFit
 }

/**
 * Scrolls back to the player title once the DOM has applied the latest live selection.
 */
function scrollToTitleSection() {
  void nextTick(() => {
    const element = document.getElementById('title-section')
    if (!element) {
      return
    }

    window.scrollTo({ top: element.offsetTop, behavior: 'smooth' })
  })
}

/** Component props with applied defaults. */
const props = withDefaults(defineProps<Props>(), {
   initialTarget: null,
   initialSource: null,
   initialChannel: null,
   isBackgroundAnimated: false,
   backgroundImageFit: 'contain',
   useCatalogBannersAsBackground: true,
   thumbnailImageFit: 'contain',
  })

const emit = defineEmits<{
  /** Emitted when a live media item is selected. */
  'select-live': [item: MediaItem]
}>()

/** Internationalization utilities. */
const { t } = useI18n()

/** List of available live media items. */
const liveItems = ref<MediaItem[]>([])
/** Map of live item IDs to their available players. */
const livePlayersByItemId = shallowRef<Record<string, EntryPlayer[]>>({})
/** ID of the currently selected live item. */
const selectedLiveId = shallowRef<string | null>(null)
/** Explicitly requested target retained independently from the channel list. */
const requestedLiveItem = shallowRef<MediaItem | null>(null)
/** Whether live items are currently loading. */
const isLoading = shallowRef(false)
/** Error message from live items loading. */
const errorMessage = shallowRef<string | null>(null)
/** Whether a live selection is currently loading. */
const isLiveSelectionLoading = shallowRef(false)
/** Error message from live selection loading. */
const liveSelectionErrorMessage = shallowRef<string | null>(null)
/** Resolved media source for the selected live player. */
const resolvedLiveMediaSource = shallowRef<ResolvedPlayerMediaSource | null>(null)
/** Open URL for the selected live media. */
const resolvedLiveMediaOpenUrl = shallowRef<string | null>(null)
/** Whether live media resolution is currently loading. */
const isResolvedLiveMediaLoading = shallowRef(false)
/** Error message from live media resolution. */
const resolvedLiveMediaErrorMessage = shallowRef<string | null>(null)
/** Selected player ID for the current live. */
const activePlayerId = shallowRef<string | null>(null)
/** Last known opening result of each live server, keyed by player id. */
const liveServerStatuses = shallowRef<ReadonlyMap<string, EntryPlayerServerStatus>>(new Map())
/** Renderer confirmed by the resolver of each live server, keyed by player id. */
const liveServerRenderers = shallowRef<ReadonlyMap<string, 'video' | 'iframe'>>(new Map())
/** Identifiers of the live player list the recorded statuses belong to. */
let liveStatusPlayerIds: string[] = []

/**
 * Records the last opening result of one live server.
 *
 * @param playerId Identifier of the tested live server.
 * @param status Result of the attempt.
 */
function setLiveServerStatus(playerId: string, status: EntryPlayerServerStatus): void {
  liveServerStatuses.value = new Map([...liveServerStatuses.value, [playerId, status]])
}

/**
 * Returns the display status of one live server, using the renderer confirmed by its resolver.
 *
 * @param playerId Identifier of the live server.
 * @returns Warning for a confirmed embed, otherwise the recorded status or `untested`.
 */
function getLiveServerStatus(playerId: string): EntryPlayerServerStatus {
  const renderer = liveServerRenderers.value.get(playerId)
  if (renderer === 'iframe') return 'warning'

  const player = selectedLivePlayers.value.find((candidate) => candidate.id === playerId)
  if (!renderer && !player?.resolver && player?.isEmbed) return 'warning'

  return liveServerStatuses.value.get(playerId) ?? 'untested'
}

/** Counter to track the latest live list request ID. */
let latestListRequestId = 0
/** Counter to track the latest live selection request ID. */
let latestSelectionRequestId = 0
/** Counter to track the latest media resolution request ID. */
let latestMediaResolutionRequestId = 0

/**
 * Exposes the live item currently selected in the page.
 */
const selectedLiveItem = computed<MediaItem | null>(() => {
  if (!selectedLiveId.value) {
    return null
  }

  return liveItems.value.find((item) => item.id === selectedLiveId.value) ??
    (requestedLiveItem.value?.id === selectedLiveId.value ? requestedLiveItem.value : null)
})

/**
 * Exposes the players already loaded for the selected live item.
 */
const selectedLivePlayers = computed<EntryPlayer[]>(() => {
  const selectedItemId = selectedLiveItem.value?.id
  if (!selectedItemId) {
    return []
  }

  return livePlayersByItemId.value[selectedItemId] ?? []
})

// Server results describe one player list; switching the selected server must not discard them.
watch(selectedLivePlayers, (players) => {
  const ids = players.map((player) => player.id)
  if (
    ids.length === liveStatusPlayerIds.length &&
    ids.every((id, index) => id === liveStatusPlayerIds[index])
  ) {
    return
  }
  liveServerStatuses.value = new Map()
  liveServerRenderers.value = new Map()
  liveStatusPlayerIds = ids
}, { immediate: true })

/**
 * Exposes the selected live item as one playable item compatible with the shared player flow.
 */
const selectedPlayableItem = computed<EntryPlayableItem | null>(() => {
  const liveItem = selectedLiveItem.value
  if (!liveItem) {
    return null
  }

  return {
    id: liveItem.id,
    link: liveItem.webUrl ?? liveItem.entryUrl,
    players:  { entries: selectedLivePlayers.value, source: liveItem.source ?? '' },
    seasonName: null,
    title: liveItem.title?.trim() || null,
    description: liveItem.overview ?? MSG_LIVE_TV,
    releaseDateLabel: liveItem.releaseDateLabel,
    expireLabel: liveItem.expireLabel,
    durationLabel: liveItem.durationLabel,
    price: null,
    previewUrl: liveItem.imagePosterUrl ?? liveItem.imageLandscapeUrl ?? liveItem.imageUrl,
  }
})

/**
 * Exposes the synthetic details payload consumed by the shared details shell and player.
 */
const details = computed<EntryDetailsModel | null>(() => {
  const liveItem = selectedLiveItem.value
  if (!liveItem) {
    return null
  }

  return {
    source: liveItem.source ?? '',
    entryUrl: liveItem.webUrl ?? liveItem.entryUrl,
    title: liveItem.title?.trim() || MSG_LIVE,
    channel: null,
    alternativeTitleLabel: liveItem.alternativeTitleLabel?.trim() || null,
    trailerUrl: null,
    trailerResolver: null,
    players:  { entries: selectedLivePlayers.value, source: liveItem.source ?? '' },
    description: liveItem.overview ?? MSG_LIVE_PLAYING,
    imagePosterUrl: liveItem.imagePosterUrl,
    imagePortraitUrl: liveItem.imagePortraitUrl,
    imageLandscapeUrl: liveItem.imageLandscapeUrl,
    imageUrl: liveItem.imageUrl,
    logo: null,
    heroImageUrl: liveItem.imageLandscapeUrl ?? liveItem.imagePosterUrl ?? liveItem.imageUrl,
    yearLabel: null,
    releaseDateLabel: liveItem.releaseDateLabel,
    expireLabel: liveItem.expireLabel,
    durationLabel: liveItem.durationLabel,
    seasonCountLabel: null,
    audioLanguageLabel: liveItem.audioLabel ? formatLanguageDisplayLabel(liveItem.audioLabel) : null,
    subtitleLanguageLabel: null,
    contentAdvisorLabel: null,
    themeLabels: liveItem.themeLabels,
    genreLabels: [],
    castingLabels: [],
    directorLabels: [],
    seasons: [],
    episodes: [],
    recommendations: null,
    score: null,
    price: null,
  }
})

/**
 * Exposes the currently selected player from the available players.
 */
const selectedLivePlayer = computed<EntryPlayer | null>(() => {
  const players = selectedLivePlayers.value
  if (!players.length) {
    return null
  }

  return players.find((player) => player.id === activePlayerId.value) ?? players[0] ?? null
})

/**
 * Exposes the media loading state including the live player lookup.
 */
const combinedMediaPlayerLoading = computed(
  () => isLiveSelectionLoading.value || isResolvedLiveMediaLoading.value,
)

/**
 * Exposes the media player error message including live item lookup failures.
 */
const combinedMediaPlayerErrorMessage = computed(
  () => liveSelectionErrorMessage.value ?? resolvedLiveMediaErrorMessage.value,
)

/**
 * Keeps the shared player surface visible while the selected live is being loaded.
 */
const shouldShowMediaPlayer = computed(
  () => selectedLivePlayers.value.length > 0 || Boolean(resolvedLiveMediaSource.value) || combinedMediaPlayerLoading.value || Boolean(combinedMediaPlayerErrorMessage.value),
)

/**
 * Exposes the poster used by the shared player shell.
 */
const mediaPosterUrl = computed(() =>
  resolveImageUrl([
    selectedLiveItem.value?.imagePosterUrl,
    selectedLiveItem.value?.imageLandscapeUrl,
    selectedLiveItem.value?.imageUrl,
  ]),
)

/**
 * Exposes the background image reused by the shared details shell.
 */
const heroBackgroundUrl = computed(() =>
  selectedLiveItem.value?.imagePortraitUrl ?? selectedLiveItem.value?.imagePosterUrl ?? selectedLiveItem.value?.imageUrl ?? null,
)

/**
 * Exposes the portrait-oriented background image for portrait viewport.
 */
const heroBackgroundPortraitUrl = computed(() =>
  selectedLiveItem.value?.imagePortraitUrl ?? selectedLiveItem.value?.imagePosterUrl ?? selectedLiveItem.value?.imageUrl ?? null,
)

/**
 * Exposes the landscape-oriented background image for landscape viewport.
 */
const heroBackgroundLandscapeUrl = computed(() =>
  selectedLiveItem.value?.imageLandscapeUrl ?? selectedLiveItem.value?.imageUrl ?? null,
)

/** Server rows offered by the in-player server picker for live players. */
const liveServerPickerOptions = computed(() =>
  buildServerPickerOptions(selectedLivePlayers.value, getLiveServerStatus),
)

/**
 * Resolves the currently selected live player into one media source consumable by the shared shell.
 *
 * @param player Embedded player selected for the current live.
 */
async function resolveSelectedLiveMedia(player: EntryPlayer | null) {
  const requestId = ++latestMediaResolutionRequestId

  resolvedLiveMediaSource.value = null
  resolvedLiveMediaOpenUrl.value = player?.streams[0]?.url ?? player?.webLink ?? null
  resolvedLiveMediaErrorMessage.value = null

  if (!selectedLiveItem.value?.source || !player) {
    return
  }

  isResolvedLiveMediaLoading.value = true

  try {
    const nextMediaSource = player.resolver
      ? await getStream(player).then((resolvedStream) =>
          !resolvedStream
            ? null
            : 'embedLink' in resolvedStream
              ? resolveIframeMediaSource(resolvedStream.embedLink)
              : resolveBackendStreamMediaSource(resolvedStream),
        )
      : resolveBackendStreamMediaSource(player)

    if (requestId !== latestMediaResolutionRequestId) {
      return
    }

    if (!nextMediaSource) {
      setLiveServerStatus(player.id, 'error')
      resolvedLiveMediaErrorMessage.value = t('entry.videoUnavailable')
      return
    }

    liveServerRenderers.value = new Map([...liveServerRenderers.value, [player.id, nextMediaSource.renderer]])
    setLiveServerStatus(player.id, 'ok')
    resolvedLiveMediaSource.value = nextMediaSource
  } catch (error) {
    if (requestId !== latestMediaResolutionRequestId) {
      return
    }

    setLiveServerStatus(player.id, 'error')
    resolvedLiveMediaErrorMessage.value =
      error instanceof Error ? error.message : t('errors.livePlayer')
  } finally {
    if (requestId === latestMediaResolutionRequestId) {
      isResolvedLiveMediaLoading.value = false
    }
  }
}

/** Displays the final failure after the renderer exhausts the selected player's variants. */
function handleLiveMediaSourceError() {
  if (selectedLivePlayer.value) {
    setLiveServerStatus(selectedLivePlayer.value.id, 'error')
  }
  resolvedLiveMediaErrorMessage.value = t('entry.videoUnavailable')
}

/**
 * Loads the live list from the backend without selecting any live item.
 */
async function loadLiveItems() {
  const requestId = ++latestListRequestId

  isLoading.value = true
  errorMessage.value = null

  try {
    const nextLiveItems = await listLiveMediaItems()

    if (requestId !== latestListRequestId) {
      return
    }

    liveItems.value = nextLiveItems

    if (nextLiveItems.length === 0 && !requestedLiveItem.value) {
      errorMessage.value = t('live.none')
    }

    const requested = requestedLiveItem.value
    const matching = requested && nextLiveItems.find((item) =>
      item.source === requested.source && item.entryUrl === requested.entryUrl)
    if (matching && requested) {
      requestedLiveItem.value = {
        ...matching,
        id: requested.id,
        title: props.initialTarget?.title ?? matching.title,
        imageUrl: props.initialTarget?.imageUrl ?? matching.imageUrl,
        overview: props.initialTarget?.description ?? matching.overview,
      }
    }
  } catch (error) {
    if (requestId !== latestListRequestId) {
      return
    }

    liveItems.value = []
    if (!requestedLiveItem.value) {
      selectedLiveId.value = null
      errorMessage.value = error instanceof Error ? error.message : t('errors.live')
    }
  } finally {
    if (requestId === latestListRequestId) {
      isLoading.value = false
    }
  }
}

/**
 * Loads the selected live players when needed.
 *
 * @param liveItem Live item selected from the bottom list.
 */
async function selectLiveItem(liveItem: MediaItem, options: { shouldEmit?: boolean } = {}) {
   if (!liveItem.source || !liveItem.entryUrl) {
     return
   }

   const requestId = ++latestSelectionRequestId
   selectedLiveId.value = liveItem.id
   if (options.shouldEmit ?? true) {
     emit('select-live', liveItem)
   }

   liveSelectionErrorMessage.value = null

   const cachedPlayers = livePlayersByItemId.value[liveItem.id]
   if (cachedPlayers && cachedPlayers.length > 0) {
     isLiveSelectionLoading.value = false
     selectedLiveId.value = liveItem.id
     const cachedPlayer = cachedPlayers.find((player) => player.id === activePlayerId.value) ?? cachedPlayers[0] ?? null
     if (cachedPlayer) {
       activePlayerId.value = cachedPlayer.id
       await resolveSelectedLiveMedia(cachedPlayer)
     }
     scrollToTitleSection()
     return
   }

   isLiveSelectionLoading.value = true

   try {
     const players = await getLivePlayers(liveItem.source, liveItem.entryUrl)

     if (requestId !== latestSelectionRequestId) {
       return
     }

     if (players.length === 0) {
       liveSelectionErrorMessage.value = t('live.noPlayer')
       return
     }

     livePlayersByItemId.value = {
       ...livePlayersByItemId.value,
       [liveItem.id]: players,
     }

     selectedLiveId.value = liveItem.id

     const initialPlayer = players.find((player) => player.id === activePlayerId.value) ?? players[0] ?? null
     if (initialPlayer) {
       activePlayerId.value = initialPlayer.id
       await resolveSelectedLiveMedia(initialPlayer)
     }

     scrollToTitleSection()
   } catch (error) {
     if (requestId !== latestSelectionRequestId) {
       return
     }

     liveSelectionErrorMessage.value =
       error instanceof Error ? error.message : t('errors.livePlayer')
   } finally {
     if (requestId === latestSelectionRequestId) {
       isLiveSelectionLoading.value = false
     }
   }
  }

/**
 * Handles the selected player update from the UI.
 */
function handleActivePlayerIdUpdate(value: string | null) {
  if (value === null || value === activePlayerId.value) {
    return
  }

  activePlayerId.value = value

  // Resolve the newly selected player immediately
  const player = selectedLivePlayers.value.find((p) => p.id === value) ?? null
  if (player) {
    void resolveSelectedLiveMedia(player)
  }
}

/** Restores explicit routes without waiting for, or requiring membership in, list_lives. */
watch(() => JSON.stringify([props.initialSource, props.initialChannel]), () => {
  const source = props.initialSource?.trim()
  const channel = props.initialChannel?.trim()
  if (source && channel && selectedLiveItem.value?.source === source &&
      selectedLiveItem.value.entryUrl === channel) return

  latestSelectionRequestId++
  latestMediaResolutionRequestId++
  selectedLiveId.value = null
  requestedLiveItem.value = null
  activePlayerId.value = null
  isLiveSelectionLoading.value = false
  isResolvedLiveMediaLoading.value = false
  resolvedLiveMediaSource.value = null
  resolvedLiveMediaOpenUrl.value = null
  liveSelectionErrorMessage.value = null
  resolvedLiveMediaErrorMessage.value = null

  if (!source || !channel) return
  errorMessage.value = null
  const item = liveItems.value.find((item) => item.source === source && item.entryUrl === channel) ??
    liveTargetMediaItem({ ...props.initialTarget, source, channel })
  requestedLiveItem.value = item
  void selectLiveItem(item, { shouldEmit: false })
}, { immediate: true })

onBeforeUnmount(() => {
  latestListRequestId++
  latestSelectionRequestId++
  latestMediaResolutionRequestId++
})

void loadLiveItems()
</script>

<template>
<EntryDetails
     :error-message="errorMessage"
     :is-loading="isLoading && !selectedLiveItem"
     :has-content="liveItems.length > 0 || Boolean(selectedLiveItem)"
     :loading-description="t('live.loadingMessage')"
     :background-video-url="null"
     :hero-background-url="heroBackgroundUrl"
     :hero-background-portrait-url="heroBackgroundPortraitUrl"
     :hero-background-landscape-url="heroBackgroundLandscapeUrl"
     :is-background-animated="props.isBackgroundAnimated"
     :background-image-fit="props.backgroundImageFit"
     :use-catalog-banners-as-background="props.useCatalogBannersAsBackground"
     :display-title="details?.title ?? t('live.title')"
    :poster-frame-image-url="mediaPosterUrl"
    :poster-frame-uses-contain="false"
    :show-trailer-action="false"
    :trailer-action-label="''"
    :entry-url="details?.entryUrl ?? null"
    :source="selectedLiveItem?.source ?? null"
    :alternative-title-label="details?.alternativeTitleLabel ?? null"
    :selected-playable-title="selectedPlayableItem?.title?.trim() ?? null"
    :show-bookmark-action="false"
    :show-trailer-player="false"
    :show-media-player="shouldShowMediaPlayer"
    :trailer-media-source="null"
    :media-source="resolvedLiveMediaSource"
    :media-open-url="resolvedLiveMediaOpenUrl"
    :is-media-player-loading="combinedMediaPlayerLoading"
    :media-player-error-message="combinedMediaPlayerErrorMessage"
    :show-player-controls="liveServerPickerOptions.length > 1"
    :server-picker-options="liveServerPickerOptions"
    :active-player-id="activePlayerId"
    :media-poster-url="mediaPosterUrl"
    :trailer-poster-url="null"
    :media-overlay-logo-url="null"
    :display-description="details?.description ?? t('live.prompt')"
    :is-full-width-content="!selectedLiveItem"
    :initial-playback-time="null"
    :media-autoplay="true"
    @source-error="handleLiveMediaSourceError"
    :prefer-persisted-media-surface="false"
    :show-autoplay-toggle="false"
    :is-autoplay-enabled="false"
    :metadata-badges="[t('live.direct')]"
    :topic-chips="details?.themeLabels ?? []"
    :genre-text="null"
    :year-label="null"
    :display-release-date-label="details?.releaseDateLabel ?? null"
    :display-expire-label="details?.expireLabel ?? null"
    :content-advisor-label="null"
    :audio-language-label="details?.audioLanguageLabel ?? null"
    :subtitle-language-label="null"
     :display-duration-label="details?.durationLabel ?? null"
     :casting-text="null"
     :director-text="null"
     :score="null"
    @select-server="handleActivePlayerIdUpdate"
  >
    <EntryDetailsCatalogSection
      :group-items="[]"
      selected-group-label=""
      :show-item-section="liveItems.length > 0"
      :group-error-message="null"
      :is-group-loading="false"
      :show-group-prompt="false"
      :show-empty-group-state="false"
      :displayed-items="liveItems"
      :displayed-item-label="t('live.streams')"
      :show-load-more-items="false"
      :is-loading-more-items="false"
      :item-section-label="t('live.streams')"
      :state-eyebrow="t('live.streams')"
      :thumbnail-image-fit="props.thumbnailImageFit"
      @select-item="selectLiveItem"
    />
  </EntryDetails>
</template>
