<script setup lang="ts">
import { computed, nextTick, onMounted, useId, useTemplateRef, watch } from 'vue'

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
const gridRef = useTemplateRef<HTMLElement>('gridRef')
const quarterSeconds = 15 * 60
const quarterWidth = 240
const selectedDate = computed(() => formatLiveGuideDate(props.window.start))
const displayWindow = computed(() => props.loadedWindow ?? props.window)
const differentDate = computed(() => props.loadedWindow !== null && props.loadedWindow.start !== props.window.start)
const displayDateLabel = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  dateStyle: 'full',
}).format(displayWindow.value.start * 1000))

const timelineStyle = computed(() => ({
  '--live-timeline-width': `${(displayWindow.value.end - displayWindow.value.start) / quarterSeconds * quarterWidth}px`,
  '--live-quarter-width': `${quarterWidth}px`,
}))
const timeFormatter = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset',
}))
const timeTicks = computed(() => {
  const ticks = []
  for (let timestamp = displayWindow.value.start; timestamp < displayWindow.value.end; timestamp += quarterSeconds) {
    ticks.push({
      timestamp,
      iso: new Date(timestamp * 1000).toISOString(),
      label: timeFormatter.value.format(timestamp * 1000),
    })
  }
  return ticks
})
const nowPosition = computed(() => {
  const { start, end } = displayWindow.value
  if (props.now < start || props.now >= end) return null
  return (props.now - start) / quarterSeconds * quarterWidth
})

/** Reveals the current timestamp on the shared grid without changing page focus. */
function scrollToNow(): void {
  gridRef.value?.scrollTo({ left: Math.max(0, (nowPosition.value ?? 0) - quarterWidth) })
}

onMounted(scrollToNow)
watch(() => displayWindow.value.start, scrollToNow, { flush: 'post' })

/** Forwards only complete, valid native date values. @param event Native date change event. */
function selectDate(event: Event): void {
  const input = event.target as HTMLInputElement
  if (parseLiveGuideDate(input.value) === null) {
    input.value = selectedDate.value
    return
  }
  emit('select-date', input.value)
}

/** Requests an adjacent local calendar day, including daylight-saving changes. @param offset Day offset. */
function shiftDate(offset: number): void {
  const date = new Date(props.window.start * 1000)
  date.setDate(date.getDate() + offset)
  const value = formatLiveGuideDate(date.getTime() / 1000)
  if (parseLiveGuideDate(value) !== null) emit('select-date', value)
}

/** Requests today and reveals the current timestamp on desktop and mobile. */
function returnToNow(): void {
  emit('now')
  void nextTick(scrollToNow)
}
</script>

<template>
  <section class="live-tv-guide" :aria-label="t('live.guideTitle')">
    <header class="live-tv-guide__header">
      <div>
        <h2 class="live-tv-guide__title">{{ t('live.guideTitle') }}</h2>
      </div>
      <div class="live-tv-guide__controls">

        <div class="live-tv-guide__date-navigation">
          <button class="live-tv-guide__button live-tv-guide__day-button" type="button" :aria-label="t('live.previousDay')" :title="t('live.previousDay')" @click="shiftDate(-1)">&lt;</button>
          <label class="live-tv-guide__date-field" :for="dateId">
            <span>{{ t('live.guideDate') }}</span>
            <input :id="dateId" class="live-tv-guide__date" type="date" :value="selectedDate" @change="selectDate" />
          </label>
          <button class="live-tv-guide__button live-tv-guide__day-button" type="button" :aria-label="t('live.nextDay')" :title="t('live.nextDay')" @click="shiftDate(1)">&gt;</button>
        </div>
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

    <div ref="gridRef" class="live-tv-guide__grid" tabindex="0" :aria-label="t('live.guideTitle')" :style="timelineStyle">
      <div class="live-tv-guide__channels">
        <div class="live-tv-guide__axis">
          <span class="live-tv-guide__axis-label">{{ displayDateLabel }}</span>
          <div class="live-tv-guide__ticks">
            <time v-for="tick in timeTicks" :key="tick.timestamp" class="live-tv-guide__tick" :datetime="tick.iso">{{ tick.label }}</time>
          </div>
        </div>
        <span v-if="nowPosition !== null" class="live-tv-guide__now-line" :style="{ left: `calc(var(--live-channel-width) + ${nowPosition}px)` }" aria-hidden="true" />
        <LiveTvChannelRow
          v-for="channel in props.channels"
          :key="channel.id"
          :channel="channel"
          :thumbnail-image-fit="props.thumbnailImageFit"
          :window="displayWindow"
          :now="props.now"
          :selected="channel.id === props.selectedId"
          @select-live="emit('select-live', $event)"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.live-tv-guide {
  box-sizing: border-box;
  width: 100%;
  max-width: 100%;
  display: flex;
  flex-direction: column;
  gap: 18px;
  min-width: 0;
  max-height: calc(100dvh - var(--app-toolbar-height, 64px) - 32px);
}

.live-tv-guide__header {
  flex-shrink: 0;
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

.live-tv-guide__controls {
  min-width: 0;
  max-width: 100%;
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 10px;
}

.live-tv-guide__date-navigation {
  display: flex;
  align-items: flex-end;
  gap: 4px;
  min-width: 0;
}

.live-tv-guide__date {
  width: 140px;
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

.live-tv-guide__day-button {
  flex: 0 0 36px;
  width: 36px;
  padding-inline: 0;
}

.live-tv-guide__button:hover:not(:disabled) {
  border-color: var(--color-primary);
}

.live-tv-guide__button:disabled {
  opacity: 0.65;
  cursor: wait;
}

.live-tv-guide__status {
  flex-shrink: 0;
  color: var(--text-secondary);
  line-height: 1.6;
}

.live-tv-guide__status:empty {
  display: none;
}

.live-tv-guide__grid {
  --live-channel-width: 180px;
  --live-grid-border: rgba(255, 255, 255, 0.5);

  box-sizing: border-box;
  width: 100%;
  max-width: 100%;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--live-grid-border);
  scroll-padding-left: var(--live-channel-width);
  scroll-padding-top: 64px;
  overscroll-behavior: contain;
  scrollbar-width: thin;
  scrollbar-color: var(--live-grid-border) transparent;
}

.live-tv-guide__grid:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.live-tv-guide__channels {
  position: relative;
  width: calc(var(--live-channel-width) + var(--live-timeline-width));
}

.live-tv-guide__axis {
  position: sticky;
  top: 0;
  z-index: 4;
  display: grid;
  grid-template-columns: var(--live-channel-width) var(--live-timeline-width);
  border-bottom: 1px solid var(--live-grid-border);
  background: var(--bg-surface);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
  color: var(--text-secondary);
  font-size: 0.75rem;
  font-weight: 700;
  text-align: center;
}

.live-tv-guide__axis-label {
  position: sticky;
  left: 0;
  z-index: 3;
  box-sizing: border-box;
  padding: 8px;
  border-right: 1px solid var(--live-grid-border);
  background: var(--bg-surface-strong);
  backdrop-filter: var(--backdrop-filter-strong);
  -webkit-backdrop-filter: var(--backdrop-filter-strong);
}

.live-tv-guide__ticks {
  display: flex;
  overflow: hidden;
}

.live-tv-guide__tick {
  flex: 0 0 var(--live-quarter-width);
  box-sizing: border-box;
  padding: 8px 4px;
  border-left: 1px solid var(--live-grid-border);
  white-space: nowrap;
}

.live-tv-guide__now-line {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 2;
  width: 2px;
  background: var(--color-primary);
  pointer-events: none;
}

@media (max-width: 720px) {
  .live-tv-guide__grid {
    --live-channel-width: 130px;
  }

  .live-tv-guide__header,
  .live-tv-guide__controls {
    width: 100%;
  }
}
</style>
