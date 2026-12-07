<script setup lang="ts">
import { computed, shallowRef, useId } from 'vue'

import LiveTvChannelRow from './LiveTvChannelRow.vue'
import { useI18n } from '@/i18n'
import { formatLiveGuideDate, parseLiveGuideDate } from '@/services/liveGuideDates'
import type { LiveChannel, LiveGuideWindow } from '@/types/live'
import type { LiveSelectionTarget, ThumbnailImageFit } from '@/types/media'

/** Date controls, loading feedback and channel rows; the parent owns requests/playback. */
interface Props {
  /** Channels returned by the most recent successful request. */
  channels: LiveChannel[]
  /** Program thumbnail fitting inherited from the live view. @default 'cover' */
  thumbnailImageFit?: ThumbnailImageFit
  /** Requested user-local day. */
  window: LiveGuideWindow
  /** Window associated with retained data, or null before the first successful load. */
  loadedWindow: LiveGuideWindow | null
  /** Current Unix seconds, updated locally without requesting the guide. */
  now: number
  /** Stable selected channel identity, including off-list selections. */
  selectedId: string | null
  /** Whether the selected date is loading or refreshing. */
  isLoading: boolean
  /** Error from listing/refreshing, or null. */
  errorMessage: string | null
  /** Whether displayed channels come from a previous successful request. */
  isStale: boolean
}

const props = withDefaults(defineProps<Props>(), { thumbnailImageFit: 'cover' })
const emit = defineEmits<{
  /** Validated user-local calendar date in YYYY-MM-DD format. */
  'select-date': [date: string]
  /** Return to the automatically advancing current local day. */
  now: []
  /** Retry listing the selected day. */
  refresh: []
  /** Channel-owned target; programs never supply a playback identifier. */
  'select-live': [target: LiveSelectionTarget]
}>()
const { t, resolvedLanguage } = useI18n()
const dateId = useId()
const helpId = useId()
const nowRequest = shallowRef(0)
const selectedDate = computed(() => formatLiveGuideDate(props.window.start))
const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone
const displayWindow = computed(() => props.loadedWindow ?? props.window)
const differentDate = computed(() => props.loadedWindow !== null && props.loadedWindow.start !== props.window.start)
const displayDateLabel = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  dateStyle: 'full',
}).format(displayWindow.value.start * 1000))

/** Forwards only complete, valid native date values. @param event Native date change event. */
function selectDate(event: Event): void {
  const input = event.target as HTMLInputElement
  if (parseLiveGuideDate(input.value) === null) {
    input.value = selectedDate.value
    return
  }
  emit('select-date', input.value)
}

/** Requests today and reveals current cards in each desktop channel rail. */
function returnToNow(): void {
  nowRequest.value++
  emit('now')
}
</script>

<template>
  <section class="live-tv-guide" :aria-label="t('live.guideTitle')">
    <header class="live-tv-guide__header">
      <div>
        <h2 class="live-tv-guide__title">{{ t('live.guideTitle') }}</h2>
        <p class="live-tv-guide__help" :id="helpId">{{ t('live.guideActionHelp') }}</p>
        <p class="live-tv-guide__help">{{ t('live.localTimeZone', { timeZone }) }}</p>
      </div>
      <div class="live-tv-guide__controls">
        <label class="live-tv-guide__date-field" :for="dateId">
          <span>{{ t('live.guideDate') }}</span>
          <input :id="dateId" class="live-tv-guide__date" type="date" :value="selectedDate" :aria-describedby="helpId" @change="selectDate" />
        </label>
        <button class="live-tv-guide__button" type="button" @click="returnToNow">{{ t('live.now') }}</button>
        <button class="live-tv-guide__button" type="button" :disabled="props.isLoading" @click="emit('refresh')">{{ t('live.refreshGuide') }}</button>
      </div>
    </header>

    <div class="live-tv-guide__status" role="status" aria-live="polite" aria-atomic="true">
      <p v-if="props.isLoading">{{ t('live.loadingGuide') }}</p>
      <p v-if="props.errorMessage">{{ props.errorMessage }}</p>
      <p v-if="props.isStale">{{ t('live.staleGuide') }}</p>
      <p v-if="differentDate">{{ t('live.retainedGuideDate', { date: displayDateLabel }) }}</p>
      <p v-if="!props.isLoading && !props.errorMessage && !props.channels.length">{{ t('live.none') }}</p>
    </div>

    <div class="live-tv-guide__channels">
      <LiveTvChannelRow
        v-for="channel in props.channels"
        :key="channel.id"
        :channel="channel"
        :thumbnail-image-fit="props.thumbnailImageFit"
        :window="displayWindow"
        :now="props.now"
        :selected="channel.id === props.selectedId"
        :now-request="nowRequest"
        @select-live="emit('select-live', $event)"
      />
    </div>
  </section>
</template>

<style scoped>
.live-tv-guide {
  display: grid;
  gap: 18px;
  min-width: 0;
}

.live-tv-guide__header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 18px;
}

.live-tv-guide__title {
  margin: 0 0 8px;
  color: var(--text-primary);
  font-size: clamp(1.2rem, 1.08rem + 0.4vw, 1.5rem);
}

.live-tv-guide__help {
  max-width: 65ch;
  margin: 4px 0 0;
  color: var(--text-secondary);
  line-height: 1.6;
  font-size: 0.9rem;
}

.live-tv-guide__controls {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 10px;
}

.live-tv-guide__date-field {
  display: grid;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 0.85rem;
}

.live-tv-guide__date,
.live-tv-guide__button {
  min-width: 0;
  min-height: 44px;
  padding: 8px 12px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
}

.live-tv-guide__button {
  font-size: 0.9rem;
  font-weight: 700;
  cursor: pointer;
}

.live-tv-guide__date:focus-visible,
.live-tv-guide__button:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.live-tv-guide__button:hover:not(:disabled) {
  border-color: var(--color-primary);
}

.live-tv-guide__button:disabled {
  opacity: 0.65;
  cursor: wait;
}

.live-tv-guide__status {
  color: var(--text-secondary);
  line-height: 1.6;
}

.live-tv-guide__status:empty {
  display: none;
}

.live-tv-guide__channels {
  display: grid;
  gap: 16px;
  min-width: 0;
}

@media (max-width: 720px) {
  .live-tv-guide__header,
  .live-tv-guide__controls {
    width: 100%;
  }
}
</style>
