import { computed, onScopeDispose, shallowRef, watch, type Ref } from 'vue'
import { t } from '@/i18n'
import {
  resolveBackendStreamMediaSource,
  resolveIframeMediaSource,
  resolvePlayerMediaSource,
  type ResolvedPlayerMediaSource,
} from '@/services/players'
import { getStream } from '@/services/rustify'
import { isMediaSourceAllowedBySecurity } from '@/services/videoSourceAllowlist'
import type { EntryPlayer } from '@/types/entry'
import type { UseEntryVideoPlayerOptions } from './entryPlayerTypes'

interface EntryPlayerTrailerOptions extends Pick<UseEntryVideoPlayerOptions, 'details' | 'securityMode' | 'useTrailerAsBackground'> {
  activeVideoMode: Readonly<Ref<'media' | 'trailer'>>
}

/**
 * Shares lazy native trailer resolution between the main player and its background.
 * @param options Reactive entry/security preferences and current surface mode.
 * @returns Trailer sources, lifecycle operations and playback failure handling.
 */
export function createEntryPlayerTrailer(options: EntryPlayerTrailerOptions) {
  let generation = 0
  let pending: Promise<void> | null = null
  let didRenewAfterError = false
  const resolvedSource = shallowRef<ResolvedPlayerMediaSource | null>(null)
  const failed = shallowRef(false)
  const embeddedSourceFailed = shallowRef(false)
  const isLoading = shallowRef(false)
  const errorMessage = computed(() => failed.value && !trailerMediaSource.value ? t('entry.videoUnavailable') : null)
  const trailerUrl = computed(() => options.details.value?.trailerUrl ?? null)
  const trailerResolver = computed(() => options.details.value?.trailerResolver ?? null)
  const isNeeded = computed(() => options.activeVideoMode.value === 'trailer' || options.useTrailerAsBackground.value)
  const fallbackSource = computed(() => resolveIframeMediaSource(
    trailerResolver.value?.targetId ?? trailerUrl.value,
  ))
  const directSource = computed(() => trailerResolver.value ? null : resolvePlayerMediaSource(trailerUrl.value))
  const trailerMediaSource = computed<ResolvedPlayerMediaSource | null>(() => {
    if (resolvedSource.value) return resolvedSource.value
    if (!failed.value) return directSource.value
    return !embeddedSourceFailed.value && fallbackSource.value
      ? { ...fallbackSource.value, requiresConfirmation: true }
      : null
  })
  const hasTrailer = computed(() => Boolean(trailerResolver.value || directSource.value))
  const isTrailerBlocked = computed(() =>
    options.securityMode.value === 'safe' &&
    trailerMediaSource.value?.renderer === 'iframe' &&
    !isMediaSourceAllowedBySecurity(trailerMediaSource.value, options.securityMode.value),
  )

  /** Invalidates in-flight results and clears state for the next entry or target. */
  function resetForEntryLoad() {
    generation += 1
    pending = null
    didRenewAfterError = false
    resolvedSource.value = null
    failed.value = false
    embeddedSourceFailed.value = false
    isLoading.value = false
  }

  /**
   * Resolves once for all active surfaces; obsolete responses cannot update the next entry.
   * @returns The shared pending operation, or an already completed promise.
   */
  function resolveTrailer(): Promise<void> {
    if (pending) return pending
    const resolver = trailerResolver.value
    if (!resolver) return Promise.resolve()
    isLoading.value = true
    const requestGeneration = generation
    const player: EntryPlayer = {
      id: `trailer:${resolver.kind}:${resolver.targetId}`,
      label: t('entry.trailer'), streams: [], imageTitleLink: null,
      storyboardVttUrl: null, storyboard: null, chapters: null, timelineHeatmap: null, subtitles: [],
      webLink: null, name: null, lang: null, langSubtitles: [], langSubtitlesSource: null,
      resolver,
    }
    pending = (async () => {
      try {
        const stream = await getStream(player)
        if (requestGeneration !== generation || !isNeeded.value) return
        const source = !stream ? null : 'embedLink' in stream
          ? resolveIframeMediaSource(stream.embedLink)
          : resolveBackendStreamMediaSource(stream)
        resolvedSource.value = source?.renderer === 'iframe'
          ? { ...source, requiresConfirmation: true }
          : source
        failed.value = !source
      } catch {
        if (requestGeneration === generation) failed.value = true
      } finally {
        if (requestGeneration === generation) {
          pending = null
          isLoading.value = false
        }
      }
    })()
    return pending
  }

  /**
   * Renews a failed native stream once before proposing the generic confirmed fallback.
   */
  function handleSourceError() {
    if (pending) return
    embeddedSourceFailed.value = trailerMediaSource.value?.renderer === 'iframe'
    const canRenew = trailerResolver.value &&
      resolvedSource.value?.renderer === 'video' && !didRenewAfterError
    resolvedSource.value = null
    failed.value = !canRenew
    if (canRenew) {
      didRenewAfterError = true
      void resolveTrailer()
    }
  }

  /** Retries a failed trailer after a new explicit request without duplicating pending work. */
  function retry() {
    if (!failed.value || pending) return
    failed.value = false
    embeddedSourceFailed.value = false
    didRenewAfterError = false
    void resolveTrailer()
  }

  /** Installs entry invalidation and demand observers before primary stream resolution. */
  function observe() {
    watch(
      [() => options.details.value, () => JSON.stringify(trailerResolver.value)],
      resetForEntryLoad,
      { flush: 'sync' },
    )
    watch(
      [trailerResolver, () => options.details.value, () => options.activeVideoMode.value, () => options.useTrailerAsBackground.value],
      ([resolver, , mode, background], previous) => {
        if (!isNeeded.value) {
          resolvedSource.value = null
          didRenewAfterError = false
          return
        }
        if (!resolver) return
        if (pending) return
        const reopened = previous && (
          (mode === 'trailer' && previous[2] !== 'trailer') || (background && !previous[3])
        )
        if (failed.value && reopened) {
          embeddedSourceFailed.value = false
          failed.value = false
          didRenewAfterError = false
        }
        if (!resolvedSource.value && !failed.value) void resolveTrailer()
      },
      { immediate: true },
    )
  }

  onScopeDispose(resetForEntryLoad)
  return {
    trailerUrl, trailerMediaSource, hasTrailer, isTrailerBlocked, isLoading, errorMessage,
    resetForEntryLoad, observe, handleSourceError, retry,
  }
}
