import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  shallowRef,
  toRef,
  toValue,
  watch,
  type MaybeRefOrGetter,
} from 'vue'

import { loadHomeSectionPage, getStream } from '@/services/rustify'
import {
  BOOKMARKS_SECTION_PREFERENCE_KEY,
  type EntryBookmarkRecord,
} from '@/services/entryBookmarks'
import { useStorage, type HomePreferences } from '@/services/storage'
import {
  type ResolvedPlayerMediaSource,
  resolveBackendStreamMediaSource,
  resolveBackgroundMediaSource,
  resolveIframeMediaSource,
} from '@/services/players'
import type {
  HomeBanner,
  HomeCatalogData,
  HomeCategory,
  HomeSection,
} from '@/types/home'
import type { EntryPlayer } from '@/types/entry'
import type {
  BackgroundMediaCandidate,
  MediaCardCollectionMode,
  CatalogItem,
  MediaItem,
  ThumbnailImageFit,
  ThumbnailOrientation,
} from '@/types/media'
import { homeCatalogData } from '@/composables/home/homeCatalogData'
import { useCustomHomeCatalog } from '@/composables/home/useCustomHomeCatalog'
import type { CustomHomeDefinition } from '@/types/customHome'
import { t } from '@/i18n'

/** Maximum number of background media candidates exposed to the background layer. */
const BACKGROUND_MEDIA_ITEMS_LIMIT = 10

/** Maximum number of banner trailer videos exposed to the background layer. */
const BACKGROUND_MEDIA_VIDEO_ITEMS_LIMIT = 5

/**
 * Returns the first available thumbnail image URL for one media item.
 * Prefers landscape images for the full-page background, then falls back to the generic and poster URLs.
 *
 * @param item Media item rendered in a catalog section.
 * @returns Trimmed image URL, or null when no image is available.
 */
function toBackgroundThumbnailImageUrl(item: CatalogItem): string | null {
  return item.imageLandscapeUrl?.trim() || item.imageUrl?.trim() || item.imagePosterUrl?.trim() || null
}

interface UseHomeCatalogOptions {
  /**
   * Active catalog mode.
   */
  mode: MaybeRefOrGetter<'home' | 'category' | 'custom'>
  customDefinition?: MaybeRefOrGetter<CustomHomeDefinition | null>
  /**
   * Selected aggregated category when the catalog runs in category mode.
   */
  category: MaybeRefOrGetter<HomeCategory | null>
  /** Exact source id when displaying an isolated source home. */
  sourceId?: MaybeRefOrGetter<string | null>
  /**
   * Callback invoked when background media items change.
   * Receives the ordered background image candidates whenever the current catalog changes.
   *
   * @param mediaItems - Array of background media candidates from banners and section thumbnails.
   */
  onBackgroundMediaItemsChange?: (mediaItems: BackgroundMediaCandidate[]) => void
}

/**
 * Maps one bookmark record to the media card shape rendered by the bookmarks section.
 *
 * @param record Bookmark record persisted in IndexedDB.
 * @returns Media item compatible with the existing card collection.
 */
function toBookmarkMediaItem(record: EntryBookmarkRecord): MediaItem {
  const seasonEpisodeLabel = [
    record.seasonLabel,
    record.episodeNumber !== null ? `E${record.episodeNumber}` : null,
  ]
    .filter((part) => Boolean(part))
    .join(' · ') || null

  return {
    id: record.key,
    title: record.title,
    alternativeTitleLabel: record.alternativeTitleLabel,
    imagePosterUrl: record.imagePosterUrl,
    imagePortraitUrl: null,
    imageLandscapeUrl: record.imageLandscapeUrl,
    imageUrl: record.imageUrl,
    source: record.source,
    entryUrl: record.entry,
    webUrl: null,
    mediaTypeLabel: record.mediaTypeLabel,
    mediaTypeValues: [],
    themeLabels: [],
    audioLabel: null,
    durationLabel: null,
    rating: null,
    overview: record.description,
    episodeLabel: seasonEpisodeLabel,
    releaseDateLabel: null,
    expireLabel: null,
    price: null,
    metaLine: record.isFullyWatched ? t('bookmarks.watchedBadge') : null,
  }
}

/**
 * Coordinates home catalog data, deferred section loading, and per-section preferences.
 *
 * @param options Reactive catalog mode, category, and optional background URL callback.
 * @returns State and actions consumed by the home catalog view.
 */
export function useHomeCatalog(options: UseHomeCatalogOptions) {
  /** Reactive reference to the catalog mode. */
  const mode = toRef(options.mode)
  /** Reactive reference to the selected category. */
  const category = toRef(options.category)
  const sourceId = toRef(() => toValue(options.sourceId) ?? null)
  const customDefinition = toRef(() => toValue(options.customDefinition) ?? null)
  const custom = mode.value === 'custom' ? useCustomHomeCatalog(customDefinition) : null
  const preferencePrefix = computed(() => custom ? `custom:${encodeURIComponent(customDefinition.value?.id ?? '')}:` : sourceId.value === null ? '' : `source:${encodeURIComponent(sourceId.value)}:`)
  const bookmarkPreferenceKey = computed(() => `${preferencePrefix.value}${BOOKMARKS_SECTION_PREFERENCE_KEY}`)

  /** Returns the original key for compatible legacy style fallback. @param key Scoped preference key. */
  function legacyPreferenceKey(key: string): string {
    return preferencePrefix.value && key.startsWith(preferencePrefix.value) ? key.slice(preferencePrefix.value.length) : key
  }
  /** Storage service instance. */
  const storage = useStorage()
  /** Application parameters from storage. */
  const parameters = storage.getParameters()
  /** Home preferences from storage. */
  const homePreferences: HomePreferences = storage.getHomePreferences()
  /** Map of section preference keys to their rendered DOM elements. */
  const sectionElementRefs = new Map<string, HTMLElement>()
  /** Set of section keys currently loading data. */
  const loadingSectionKeys = shallowRef(new Set<string>())
  /** Record of section load errors keyed by preference key. */
  const sectionLoadErrors = shallowRef<Record<string, string>>({})
  /** Intersection observer for lazy loading sections. */
  let sectionObserver: IntersectionObserver | null = null

  const { catalog, isLoading, hasLoaded, errorMessage, loadDeferredBanners, loadCatalog, latestRequestId } = custom ?? homeCatalogData({
    mode: () => mode.value === 'category' ? 'category' : 'home',
    category,
    sources: () => sourceId.value === null ? undefined : [sourceId.value],
  })

  /**
   * Returns the collection mode override for one section.
   *
   * @param section - Section displayed in the current catalog.
   * @returns The collection mode for this section.
   */
  function getSectionCollectionMode(section: HomeSection): MediaCardCollectionMode {
    return homePreferences.sectionCollectionMode.value[section.preferenceKey]
      ?? section.customDisplayOptions?.collectionMode
      ?? homePreferences.sectionCollectionMode.value[legacyPreferenceKey(section.preferenceKey)] ?? 'single-row'
  }
  /** Whether section editing buttons should be shown, from user preferences. */
  const showSectionEditingButtons = computed(
    () => homePreferences.showSectionEditingButtons.value,
  )
  /** The current catalog data with fallback empty object. */
  const currentCatalog = computed<HomeCatalogData>(
    () => {
      const value = catalog.value ?? { banners: { entries: [], source: '' }, deferredBanners: [], categories: [], sections: [] }
      if (custom || !preferencePrefix.value) return value
      return { ...value, sections: value.sections.map((section) => ({ ...section, preferenceKey: `${preferencePrefix.value}${section.preferenceKey}` })) }
    },
  )
  /** Whether the catalog has any content (banners, categories, or sections). */
  const hasContent = computed(
    () =>
      currentCatalog.value.banners.entries.length > 0 ||
      currentCatalog.value.deferredBanners.length > 0 ||
      currentCatalog.value.categories.length > 0 ||
      currentCatalog.value.sections.length > 0 ||
      Boolean(custom?.categoryBlocks.value.length),
  )
  const bannerTrailers = computed(() => currentCatalog.value.banners.entries.filter(
    (banner) => banner.videoKind === 'trailer' && (banner.videoUrl || banner.player),
  ))
  /**
   * Resolved background video URLs by banner id for banners whose trailer
   * requires asynchronous player resolution through `get_stream`.
   */
  const bannerBackgroundVideoSources = shallowRef<Record<string, ResolvedPlayerMediaSource>>({})
  /** Banner ids whose background video resolution failed or returned nothing. */
  const failedBannerBackgroundVideoIds = new Set<string>()
  /** Request counter guarding against stale asynchronous banner resolutions. */
  let bannerVideoResolutionId = 0

  /**
   * Builds the minimal player descriptor required to resolve one banner stream.
   *
   * @param banner Banner containing an optional backend player resolver.
   * @returns Player descriptor, or null when the banner has no resolver.
   */
  function createBannerPlayer(banner: HomeBanner): EntryPlayer | null {
    if (!banner.player) {
      return null
    }

    return {
      id: `${banner.id}-background`,
      label: banner.title ?? banner.id,
      streams: [],
      imageTitleLink: null,
      storyboardVttUrl: null,
      storyboard: null,
      chapters: null,
      timelineHeatmap: null,
      subtitles: [],
      webLink: null,
      name: null,
      lang: null,
      langSubtitles: [],
      langSubtitlesSource: null,
      resolver: banner.player,
    }
  }

  /**
   * Resolves the complete playable source of one banner.
   *
   * Direct video URLs are used as-is while player-based banners call
   * `get_stream` on the backend, mirroring the hero banner behavior.
   *
   * @param banner Banner to resolve.
   * @returns Complete source usable by the decorative background renderer, or null.
   */
  async function resolveBannerBackgroundVideoSource(banner: HomeBanner): Promise<ResolvedPlayerMediaSource | null> {
    const directSource = resolveBackgroundMediaSource(banner.videoUrl)

    if (directSource) {
      return directSource
    }

    const player = createBannerPlayer(banner)

    if (!player) {
      return null
    }

    const response = await getStream(player)

    if (!response) {
      return null
    }

    const source =
      'embedLink' in response
        ? resolveIframeMediaSource(response.embedLink)
        : resolveBackendStreamMediaSource(response)

    return source
  }

  /**
   * Resolves pending banner trailers one by one until the background video
   * limit is reached or every candidate was attempted.
   *
   * Deferred `get_banners` arrivals re-trigger this loop through the watcher.
   */
  async function resolvePendingBannerBackgroundVideos(): Promise<void> {
    const requestId = ++bannerVideoResolutionId

    while (
      requestId === bannerVideoResolutionId &&
      parameters.useTrailerAsBackground.value
    ) {
      const knownIds = new Set([
        ...Object.keys(bannerBackgroundVideoSources.value),
        ...failedBannerBackgroundVideoIds,
      ])
      let availableCount = 0
      let pendingBanner: HomeBanner | null = null

      for (const banner of bannerTrailers.value) {
        if (banner.videoUrl || bannerBackgroundVideoSources.value[banner.id]) {
          availableCount += 1
          continue
        }

        if (!knownIds.has(banner.id)) {
          pendingBanner = banner
          break
        }
      }

      if (availableCount >= BACKGROUND_MEDIA_VIDEO_ITEMS_LIMIT || !pendingBanner) {
        return
      }

      const banner = pendingBanner

      try {
        const source = await resolveBannerBackgroundVideoSource(banner)

        if (requestId !== bannerVideoResolutionId) {
          return
        }

        if (source) {
          bannerBackgroundVideoSources.value = {
            ...bannerBackgroundVideoSources.value,
            [banner.id]: source,
          }
        } else {
          failedBannerBackgroundVideoIds.add(banner.id)
        }
      } catch {
        if (requestId === bannerVideoResolutionId) {
          failedBannerBackgroundVideoIds.add(banner.id)
        }
      }
    }
  }

  /** Restarts banner trailer resolution whenever banners or the parameter change. */
  watch(
    [
      () => parameters.useTrailerAsBackground.value,
      bannerTrailers,
    ],
    () => {
      void resolvePendingBannerBackgroundVideos()
    },
    { immediate: true },
  )

  /**
   * Collects banner trailer video candidates in display order.
   *
   * Player-resolved trailers come from {@link bannerBackgroundVideoSources}.
   * Each candidate keeps its paired banner image so the background layer can
   * fall back to it when the video is blocked by the security mode.
   *
   * @returns Array of banner video candidates, deduplicated by video URL and limited to
   * {@link BACKGROUND_MEDIA_VIDEO_ITEMS_LIMIT} entries.
   */
  function toBannerVideoBackgroundItems(): BackgroundMediaCandidate[] {
    const resolvedSources = bannerBackgroundVideoSources.value
    const items: BackgroundMediaCandidate[] = []
    const uniqueVideoUrls = new Set<string>()

    for (const banner of bannerTrailers.value) {
      const videoSource = resolvedSources[banner.id] ?? null
      const videoUrl = banner.videoUrl?.trim() || videoSource?.src || null

      if (!videoUrl || uniqueVideoUrls.has(videoUrl)) {
        continue
      }

      uniqueVideoUrls.add(videoUrl)
      items.push({ imageUrl: banner.imageUrl?.trim() || null, videoUrl, videoSource })

      if (items.length >= BACKGROUND_MEDIA_VIDEO_ITEMS_LIMIT) {
        break
      }
    }

    return items
  }

  /**
   * Background media candidates derived from banners and section thumbnail images.
   *
   * When trailer usage is enabled and at least one banner exposes a playable
   * trailer, the banner trailers (limited to five) replace the background images
   * entirely. Categories and custom homes use section thumbnails only when no
   * banner image is available. Other catalogs can combine both sources up to
   * {@link BACKGROUND_MEDIA_ITEMS_LIMIT} entries.
   * Deduplicates image URLs for the background media component.
   *
   * @returns Array of background media candidates from banners and section thumbnails.
   */
  const backgroundMediaItems = computed<BackgroundMediaCandidate[]>(() => {
    if (parameters.useTrailerAsBackground.value) {
      const bannerVideoItems = toBannerVideoBackgroundItems()

      if (bannerVideoItems.length > 0) {
        return bannerVideoItems
      }
    }

    if (!parameters.useCatalogBannersAsBackground.value) {
      return []
    }

    const items: BackgroundMediaCandidate[] = []
    const uniqueImageUrls = new Set<string>()

    currentCatalog.value.banners.entries.forEach((banner) => {
      const imageUrl = banner.imageUrl?.trim() || null

      if (!imageUrl) {
        return
      }

      if (uniqueImageUrls.has(imageUrl)) {
        return
      }

      uniqueImageUrls.add(imageUrl)
      items.push({ imageUrl, videoUrl: null })
    })

    if (items.length >= BACKGROUND_MEDIA_ITEMS_LIMIT ||
      ((mode.value === 'category' || mode.value === 'custom') && items.length > 0)) {
      return items.slice(0, BACKGROUND_MEDIA_ITEMS_LIMIT)
    }

    for (const section of currentCatalog.value.sections) {
      for (const mediaItem of [section.items, ...(section.subsections ?? []).map((subsection) => subsection.items)].flat()) {
        if (items.length >= BACKGROUND_MEDIA_ITEMS_LIMIT) {
          return items
        }

        const imageUrl = toBackgroundThumbnailImageUrl(mediaItem)

        if (!imageUrl || uniqueImageUrls.has(imageUrl)) {
          continue
        }

        uniqueImageUrls.add(imageUrl)
        items.push({ imageUrl, videoUrl: null })
      }
    }

    return items
  })
  /** Whether the current mode is 'home' (as opposed to 'category'). */
  const isHomeMode = computed(() => mode.value !== 'category')
  /**
   * Local bookmarks section built from the persisted bookmark records.
   *
   * Always considered pinned, hidden when empty or outside home mode. Items are
   * already sorted by last modification (most recent first) by the storage cache.
   */
  const bookmarksSection = computed<HomeSection | null>(() => {
    const records = storage.entryBookmarks.filter((record) => sourceId.value === null || record.source === sourceId.value)
    if (!isHomeMode.value || records.length === 0 || (custom && !customDefinition.value?.showBookmarks)) {
      return null
    }

    return {
      id: bookmarkPreferenceKey.value,
      label: t('home.bookmarksSection'),
      preferenceKey: bookmarkPreferenceKey.value,
      items: records.map(toBookmarkMediaItem),
      sourceOrder: [],
      sources: [],
      currentPage: 1,
      haveMore: false,
    }
  })
  /** Bookmarks precede provider rails; old pin preferences remain stored but no longer reorder catalogs. */
  const pinnedSections = computed<HomeSection[]>(() => bookmarksSection.value ? [bookmarksSection.value] : [])
  /** Provider order or the explicit custom definition order is preserved. */
  const otherSections = computed(() => currentCatalog.value.sections)

  watch(
    backgroundMediaItems,
    (mediaItems) => {
      options.onBackgroundMediaItemsChange?.(mediaItems)
    },
    { immediate: true },
  )

  /**
   * Returns the thumbnail orientation override for one section.
   *
   * @param section - Section displayed in the current catalog.
   * @returns The orientation override, or undefined if not set.
   */
  function getSectionThumbnailOrientation(section: HomeSection): ThumbnailOrientation | undefined {
    return homePreferences.sectionThumbnailOrientation.value[section.preferenceKey]
      ?? section.customDisplayOptions?.thumbnailOrientation
      ?? homePreferences.sectionThumbnailOrientation.value[legacyPreferenceKey(section.preferenceKey)]
  }

  /**
   * Returns the thumbnail image fit override for one section.
   *
   * @param section - Section displayed in the current catalog.
   * @returns The image fit override, or undefined if not set.
   */
  function getSectionThumbnailImageFit(section: HomeSection): ThumbnailImageFit | undefined {
    return homePreferences.sectionThumbnailImageFit.value[section.preferenceKey]
      ?? section.customDisplayOptions?.thumbnailImageFit
      ?? homePreferences.sectionThumbnailImageFit.value[legacyPreferenceKey(section.preferenceKey)]
  }

  /**
   * Registers a rendered section root for deferred section loading.
   *
   * @param section - Section represented by the rendered element.
   * @param element - Rendered section root or null when Vue unmounts it.
   */
  function setSectionElementRef(section: HomeSection, element: Element | null): void {
    const key = section.preferenceKey

    if (!(element instanceof HTMLElement)) {
      sectionElementRefs.delete(key)
      return
    }

    element.dataset.sectionKey = key
    sectionElementRefs.set(key, element)

    if (sectionObserver && shouldLoadInitialSection(section)) {
      sectionObserver.observe(element)
    }
  }

  /**
   * Returns whether one section is currently requesting backend entries.
   *
   * @param section - Section displayed in the current catalog.
   * @returns True if the section is currently loading.
   */
  function isSectionLoading(section: HomeSection): boolean {
    if (custom) return custom.isSectionLoading(section)
    return loadingSectionKeys.value.has(section.preferenceKey)
  }

  /**
   * Returns whether one section can request another page from the backend.
   *
   * @param section - Section displayed in the current catalog.
   * @returns True if the section has sources, has more items, and is not currently loading.
   */
  function canLoadMoreSection(section: HomeSection): boolean {
    if (custom) return section.haveMore && !isSectionLoading(section)
    return section.sources.length > 0 && section.haveMore && !isSectionLoading(section)
  }

  /**
   * Returns the last deferred loading error for one section.
   *
   * @param section - Section displayed in the current catalog.
   * @returns The error message or null if no error.
   */
  function getSectionLoadError(section: HomeSection): string | null {
    if (custom) return custom.getSectionLoadError(section)
    return sectionLoadErrors.value[section.preferenceKey] || null
  }

  /**
   * Requests the next backend page for one section.
   *
   * @param section - Section displayed in the current catalog.
   */
  function handleLoadMoreSection(section: HomeSection): void {
    if (!canLoadMoreSection(section)) {
      return
    }

    if (custom) { void custom.loadSection(section); return }
    void loadSectionPage(section, section.sources.filter((source) => source.haveMore))
  }

  /**
   * Updates the thumbnail orientation for a specific section.
   *
   * @param sectionPreferenceKey - The preference key of the section.
   * @param orientation - The new orientation value.
   */
  function updateSectionThumbnailOrientation(
    sectionPreferenceKey: string,
    orientation: ThumbnailOrientation | null,
  ): void {
    if (!orientation) {
      return
    }

    void storage.updateSectionThumbnailOrientation(sectionPreferenceKey, orientation)
  }

  /**
   * Updates the thumbnail image fit for a specific section.
   *
   * @param sectionPreferenceKey - The preference key of the section.
   * @param imageFit - The new image fit value.
   */
  function updateSectionThumbnailImageFit(
    sectionPreferenceKey: string,
    imageFit: ThumbnailImageFit | null,
  ): void {
    if (!imageFit) {
      return
    }

    void storage.updateSectionThumbnailImageFit(sectionPreferenceKey, imageFit)
  }

  /**
   * Returns whether one section still needs its first deferred backend page.
   *
   * @param section - Section displayed in the current catalog.
   * @returns True if at least one source has not supplied its initial page.
   */
  function shouldLoadInitialSection(section: HomeSection): boolean {
    if (custom) return Boolean(section.customNeedsInitial) && !isSectionLoading(section) && !getSectionLoadError(section)
    return section.sources.some((source) => !source.hasInitialItems)
  }

  /**
   * Loads the requested deferred page and replaces the section in the current catalog.
   *
   * @param section - Section displayed in the current catalog.
   * @param sources - Section sources to request from the backend.
   */
  async function loadSectionPage(section: HomeSection, sources: HomeSection['sources']): Promise<void> {
    if (sources.length === 0 || isSectionLoading(section)) {
      return
    }

    const key = section.preferenceKey
    const requestId = latestRequestId.value
    loadingSectionKeys.value = new Set([...loadingSectionKeys.value, key])
    sectionLoadErrors.value = { ...sectionLoadErrors.value, [key]: '' }

    try {
      const nextSection = await loadHomeSectionPage(section, sources)
      if (requestId !== latestRequestId.value) return
      replaceCatalogSection(nextSection)
    } catch (error) {
      if (requestId !== latestRequestId.value) return
      sectionLoadErrors.value = {
        ...sectionLoadErrors.value,
        [key]: error instanceof Error ? error.message : t('errors.loadingSectionFailed'),
      }
    } finally {
      if (requestId !== latestRequestId.value) return
      const nextLoadingKeys = new Set(loadingSectionKeys.value)
      nextLoadingKeys.delete(key)
      loadingSectionKeys.value = nextLoadingKeys
    }
  }

  /**
   * Replaces one section while preserving the rest of the current catalog payload.
   *
   * @param nextSection - Updated section returned by the backend normalizer.
   */
  function replaceCatalogSection(nextSection: HomeSection): void {
    if (!catalog.value) {
      return
    }

    const originalKey = legacyPreferenceKey(nextSection.preferenceKey)
    catalog.value = {
      ...catalog.value,
      sections: catalog.value.sections.map((section) =>
        section.preferenceKey === originalKey ? { ...nextSection, preferenceKey: originalKey } : section,
      ),
    }
  }

  /**
   * Starts observing currently rendered deferred sections.
   * Sets up intersection observer for lazy loading.
   */
  function observeDeferredSections(): void {
    if (!sectionObserver) {
      return
    }

    sectionObserver.disconnect()
    for (const [key, element] of sectionElementRefs) {
      const section = currentCatalog.value.sections.find((item) => item.preferenceKey === key)
      if (section && shouldLoadInitialSection(section)) {
        sectionObserver.observe(element)
      }
    }
  }

  onMounted(() => {
    sectionObserver = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (!entry.isIntersecting) {
            return
          }

          const key = (entry.target as HTMLElement).dataset.sectionKey
          const section = currentCatalog.value.sections.find((item) => item.preferenceKey === key)
          if (!section || !shouldLoadInitialSection(section)) {
            sectionObserver?.unobserve(entry.target)
            return
          }

          sectionObserver?.unobserve(entry.target)
          if (custom) void custom.loadSection(section, true)
          else void loadSectionPage(section, section.sources.filter((source) => !source.hasInitialItems))
        })
      },
      { rootMargin: '320px 0px' },
    )

    void nextTick(observeDeferredSections)
  })

  onBeforeUnmount(() => {
    latestRequestId.value++
    bannerVideoResolutionId++
    sectionObserver?.disconnect()
    sectionObserver = null
    sectionElementRefs.clear()
  })

  watch(latestRequestId, () => {
    loadingSectionKeys.value = new Set()
    sectionLoadErrors.value = {}
    sectionObserver?.disconnect()
  }, { flush: 'sync' })

  watch(
    () =>
      currentCatalog.value.sections
        .map((section) => [
          `${section.preferenceKey}:${section.items.length}:${section.sources.length}:${Boolean(section.customNeedsInitial)}`,
          ...(section.subsections ?? []).map((subsection) =>
            `${subsection.key}:${subsection.items.length}:${subsection.sources.length}`,
          ),
        ].join(':'))
        .join('|'),
    () => {
      void nextTick(observeDeferredSections)
    },
  )

  return {
    customIssues: custom?.issues ?? computed(() => []),
    categoryBlocks: custom?.categoryBlocks ?? computed(() => []),
    loadCategoryPage: custom?.loadCategoryPage,
    retryCustomIssue: custom?.retryIssue ?? (async () => { await loadCatalog() }),
    catalog,
    isLoading,
    hasLoaded,
    errorMessage,
    loadDeferredBanners,
    loadCatalog,
    bookmarkPreferenceKey,
    currentCatalog,
    hasContent,
    isHomeMode,
    bookmarksSection,
    pinnedSections,
    otherSections,
    showSectionEditingButtons,
    getSectionThumbnailOrientation,
    getSectionThumbnailImageFit,
    getSectionCollectionMode,
    setSectionElementRef,
    isSectionLoading,
    getSectionLoadError,
    handleLoadMoreSection,
    updateSectionThumbnailOrientation,
    updateSectionThumbnailImageFit,
  }
}
