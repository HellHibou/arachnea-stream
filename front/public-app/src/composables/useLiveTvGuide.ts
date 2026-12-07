import { computed, onActivated, onDeactivated, onMounted, onScopeDispose, shallowRef, toValue, watch } from 'vue'
import type { MaybeRefOrGetter } from 'vue'

import { t } from '@/i18n'
import { getProfileContext } from '@/services/profileContext'
import { isSessionContentAllowed } from '@/services/sessionEvents'
import { liveChannelMediaItem, listLiveChannels } from '@/services/rustify/live'
import type { LiveChannel, LiveGuideWindow } from '@/types/live'
import type { MediaItem } from '@/types/media'

/**
 * Builds a user-local calendar day, including 23/25-hour daylight-saving days.
 * @param now Current Unix seconds.
 */
export function localLiveGuideWindow(now: number): LiveGuideWindow {
  const start = new Date(now * 1000)
  start.setHours(0, 0, 0, 0)
  const end = new Date(start)
  end.setDate(end.getDate() + 1)
  return { start: start.getTime() / 1000, end: end.getTime() / 1000 }
}

/**
 * Owns guide loading, stable selection and foreground refresh independently of playback.
 * @param requestedWindow Reactive explicit window; null (default) follows the user-local current day.
 * @param active Reactive view activity; defaults to true, also gated by document visibility/KeepAlive.
 * @returns Guide state, compatibility media cards, retained selection and manual refresh.
 */
export function useLiveTvGuide(
  requestedWindow: MaybeRefOrGetter<LiveGuideWindow | null> = null,
  active: MaybeRefOrGetter<boolean> = true,
) {
  const channels = shallowRef<LiveChannel[]>([])
  const loadedWindow = shallowRef<LiveGuideWindow | null>(null)
  const now = shallowRef(Math.floor(Date.now() / 1000))
  const isLoading = shallowRef(false)
  const errorMessage = shallowRef<string | null>(null)
  const isStale = shallowRef(false)
  const contextVersion = shallowRef(0)
  const selectedLiveId = shallowRef<string | null>(null)
  const retainedSelection = shallowRef<MediaItem | null>(null)
  const visible = shallowRef(document.visibilityState !== 'hidden')
  const activated = shallowRef(true)
  const window = computed(() => toValue(requestedWindow) ?? localLiveGuideWindow(now.value))
  const isActive = computed(() => toValue(active) && visible.value && activated.value)
  const liveItems = computed(() => channels.value.map((channel) => liveChannelMediaItem(channel, now.value)))
  const selectedLiveItem = computed(() => liveItems.value.find((item) => item.id === selectedLiveId.value) ??
    (retainedSelection.value?.id === selectedLiveId.value ? retainedSelection.value : null))
  let requestId = 0
  let disposed = false
  let lastAttempt = 0
  let timer: ReturnType<typeof setInterval> | undefined

  /** Retains explicit off-list targets and channels missing from a subsequent response. @param item Selected channel or null. */
  function select(item: MediaItem | null): void {
    selectedLiveId.value = item?.id ?? null
    retainedSelection.value = item
  }

  /** Loads the selected window, discarding replies invalidated by a newer request or context. */
  async function refresh(): Promise<void> {
    if (disposed || !isActive.value || !isSessionContentAllowed() || !getProfileContext()) return
    const id = ++requestId
    const bounds = { ...window.value }
    lastAttempt = Date.now()
    isLoading.value = true
    errorMessage.value = null
    try {
      const result = await listLiveChannels(bounds)
      if (disposed || id !== requestId) return
      retainedSelection.value = selectedLiveItem.value
      loadedWindow.value = bounds
      channels.value = result
      isStale.value = false
      if (!result.length && !selectedLiveItem.value) errorMessage.value = t('live.none')
    } catch (error) {
      if (disposed || id !== requestId) return
      isStale.value = channels.value.length > 0
      errorMessage.value = error instanceof Error ? error.message : t('errors.live')
    } finally {
      if (!disposed && id === requestId) isLoading.value = false
    }
  }

  /** Invalidates private guide/selection data synchronously before another context can render. */
  function resetContext(): void {
    requestId++
    lastAttempt = 0
    channels.value = []
    loadedWindow.value = null
    select(null)
    isStale.value = false
    isLoading.value = false
    errorMessage.value = null
    contextVersion.value++
    void refresh()
  }

  /** Updates local presentation and refreshes today's guide at most every five minutes. */
  function tick(): void {
    now.value = Math.floor(Date.now() / 1000)
    const today = localLiveGuideWindow(now.value)
    if (isActive.value && !isLoading.value && window.value.start < today.end && window.value.end > today.start &&
      Date.now() - lastAttempt >= 300000) void refresh()
  }

  /** Synchronizes activity with the browser tab visibility. */
  function updateVisibility(): void {
    visible.value = document.visibilityState !== 'hidden'
    now.value = Math.floor(Date.now() / 1000)
  }

  watch(() => JSON.stringify([window.value.start, window.value.end]), () => {
    requestId++
    isLoading.value = false
    isStale.value = channels.value.length > 0
    lastAttempt = 0
    void refresh()
  }, { immediate: true, flush: 'sync' })
  watch(isActive, (value) => {
    if (timer !== undefined) clearInterval(timer)
    timer = undefined
    if (value) {
      timer = setInterval(tick, 30000)
      tick()
      if ((lastAttempt === 0 || isStale.value) && !isLoading.value) void refresh()
    }
  }, { immediate: true })
  onMounted(() => {
    document.addEventListener('visibilitychange', updateVisibility)
    globalThis.window.addEventListener('arachnea-session-context', resetContext)
    globalThis.window.addEventListener('arachnea-profile-context', resetContext)
  })
  onActivated(() => { activated.value = true })
  onDeactivated(() => { activated.value = false })
  onScopeDispose(() => {
    disposed = true
    requestId++
    if (timer !== undefined) clearInterval(timer)
    document.removeEventListener('visibilitychange', updateVisibility)
    globalThis.window.removeEventListener('arachnea-session-context', resetContext)
    globalThis.window.removeEventListener('arachnea-profile-context', resetContext)
  })

  return { channels, window, loadedWindow, now, liveItems, selectedLiveId, selectedLiveItem, isLoading, errorMessage,
    isStale, contextVersion, select, refresh }
}
