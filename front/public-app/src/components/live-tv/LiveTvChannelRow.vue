<script setup lang="ts">
import { computed, shallowRef, type ObjectDirective } from 'vue'

import MediaCardPreviewPanel from '@/components/media-card/MediaCardPreviewPanel.vue'
import { mediaCardPreview } from '@/composables/media-card/mediaCardPreview'
import type { MediaCardPreviewPointer } from '@/composables/media-card/useMediaCardPreviewPosition'
import { markImageUrlFailed, resolveImageUrl } from '@/composables/media/useFailedImageUrls'
import { useServiceMetadata } from '@/composables/useServiceMetadata'
import { useI18n } from '@/i18n'
import { formatLiveGuideDate } from '@/services/liveGuideDates'
import { currentLiveProgram } from '@/services/rustify/live'
import type { LiveChannel, LiveGuideWindow } from '@/types/live'
import type { LiveSelectionTarget, ThumbnailImageFit } from '@/types/media'

/** One channel with its guide; all actions open its current live stream. */
interface Props {
  /** Channel identity, artwork and optional programs. */
  channel: LiveChannel
  /** Fit mode for program images; logos always use contain. @default 'cover' */
  thumbnailImageFit?: ThumbnailImageFit
  /** Current Unix seconds, maintained by the guide loader. */
  now: number
  /** Window belonging to the displayed data, including retained stale results. */
  window: LiveGuideWindow
  /** Whether this channel is selected for playback. */
  selected: boolean
}

const props = withDefaults(defineProps<Props>(), { thumbnailImageFit: 'cover' })
const emit = defineEmits<{
  /** Channel target only, emitted by the header or current program. */
  'select-live': [target: LiveSelectionTarget]
}>()
const { t, resolvedLanguage } = useI18n()
const { getService } = useServiceMetadata()
const sourceTitle = computed(() => getService(props.channel.source)?.title?.trim() || null)
const channelTitle = computed(() => props.channel.title ?? sourceTitle.value ?? t('live.direct'))
const channelPointer = shallowRef<MediaCardPreviewPointer | null>(null)
const programPointer = shallowRef<MediaCardPreviewPointer | null>(null)
const isPreviewOpen = shallowRef(false)
const { cardRef, openPreview, closePreview, handleFocusOut } = mediaCardPreview({
  onOpen: () => { isPreviewOpen.value = true },
  onClose: () => { isPreviewOpen.value = false },
})
const logoUrl = computed(() => resolveImageUrl([props.channel.logoUrl]))
const currentProgramId = computed(() => currentLiveProgram(props.channel, props.now)?.id ?? null)
const timeFormatter = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset',
}))
const dateFormatter = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset',
}))

/**
 * Formats local boundaries, including dates outside the displayed day.
 * @param timestamp Unix seconds.
 * @param includeTimeZone Whether to append the UTC offset; defaults to false.
 */
function formatTime(timestamp: number, includeTimeZone = false): string {
  const formatter = formatLiveGuideDate(timestamp) === formatLiveGuideDate(props.window.start)
    ? timeFormatter.value : dateFormatter.value
  return formatter.formatToParts(timestamp * 1000)
    .filter((part) => includeTimeZone || part.type !== 'timeZoneName')
    .map((part) => part.value).join('').trim()
}

const timeObservers = new WeakMap<HTMLElement, ResizeObserver>()

/** Hides the complete time range when its text exceeds the available width. @param element Time range container. */
function updateTimeVisibility(element: HTMLElement): void {
  element.classList.toggle('live-tv-channel__times--overflow', element.scrollWidth > element.clientWidth)
}

const vFitTimes: ObjectDirective<HTMLElement> = {
  mounted(element) {
    const observer = new ResizeObserver(() => updateTimeVisibility(element))
    timeObservers.set(element, observer)
    observer.observe(element)
    updateTimeVisibility(element)
  },
  updated: updateTimeVisibility,
  unmounted(element) {
    timeObservers.get(element)?.disconnect()
    timeObservers.delete(element)
  },
}

/** Prioritizes complete text over artwork when the image causes clipping. @param element Program content container. */
function fitProgramText(element: HTMLElement): void {
  element.classList.remove('live-tv-channel__program-content--text-priority')
  const image = element.querySelector<HTMLElement>('.live-tv-channel__thumbnail')
  const copy = element.querySelector<HTMLElement>('.live-tv-channel__program-copy')
  if (!image || !copy || getComputedStyle(image).display === 'none') return
  const textClipped = [...copy.children].some((child) => {
    const block = child as HTMLElement
    return block.scrollWidth > block.clientWidth
      || (!block.classList.contains('live-tv-channel__times') && block.scrollHeight > block.clientHeight)
  })
  element.classList.toggle('live-tv-channel__program-content--text-priority', textClipped || copy.scrollHeight > element.clientHeight)
}

const contentCleanups = new WeakMap<HTMLElement, () => void>()

/**
 * Fits program text and keeps current content inside the visible portion of its cell.
 * @param element Program content container.
 * @param isCurrent Whether this container belongs to the current program.
 */
function observeProgramContent(element: HTMLElement, isCurrent: boolean): void {
  contentCleanups.get(element)?.()
  contentCleanups.delete(element)
  element.style.removeProperty('width')
  const grid = element.closest<HTMLElement>('.live-tv-guide__grid')
  const button = element.parentElement
  if (!grid || !button) return

  /** Fits the sticky content to the cell area visible beside the channel column. */
  function updateWidth(): void {
    if (!grid || !button) return
    if (isCurrent) {
      const gridBounds = grid.getBoundingClientRect()
      const cellBounds = button.getBoundingClientRect()
      const channelWidth = Number.parseFloat(getComputedStyle(grid).getPropertyValue('--live-channel-width'))
      const left = Math.max(cellBounds.left + button.clientLeft, gridBounds.left + grid.clientLeft + channelWidth)
      const right = Math.min(cellBounds.left + button.clientLeft + button.clientWidth, gridBounds.left + grid.clientLeft + grid.clientWidth)
      element.style.width = `${Math.max(0, right - left)}px`
    }
    fitProgramText(element)
  }

  const observer = new ResizeObserver(updateWidth)
  observer.observe(grid)
  observer.observe(button)
  if (isCurrent) grid.addEventListener('scroll', updateWidth, { passive: true })
  let disposed = false
  void document.fonts.ready.then(() => { if (!disposed) updateWidth() })
  contentCleanups.set(element, () => {
    disposed = true
    observer.disconnect()
    grid.removeEventListener('scroll', updateWidth)
  })
  updateWidth()
}

const vProgramContent: ObjectDirective<HTMLElement, boolean> = {
  mounted(element, binding) {
    observeProgramContent(element, binding.value)
  },
  updated(element, binding) {
    if (binding.value !== binding.oldValue) observeProgramContent(element, binding.value)
    else fitProgramText(element)
  },
  unmounted(element) {
    contentCleanups.get(element)?.()
    contentCleanups.delete(element)
  },
}

const programs = computed(() => props.channel.programs.map((program, index) => {
  const start = Math.max(program.start, props.window.start)
  // Unknown ends receive only a bounded visual slot, never an inferred broadcast end.
  const end = Math.min(
    program.end ?? Math.min(program.start + 15 * 60, props.channel.programs[index + 1]?.start ?? props.window.end),
    props.window.end,
  )
  const duration = props.window.end - props.window.start
  return {
    ...program,
    position: {
      left: `${(start - props.window.start) / duration * 100}%`,
      width: `${Math.max(0, end - start) / duration * 100}%`,
    },
    visible: end > start,
    imageUrl: resolveImageUrl([program.imageLandscapeUrl, program.imagePosterUrl, program.imagePortraitUrl, program.imageUrl]),
    startLabel: formatTime(program.start),
    startIso: new Date(program.start * 1000).toISOString(),
    endLabel: program.end === undefined ? null : formatTime(program.end, true),
    unknownEndLabel: `${t('live.unknownEnd')} ${timeFormatter.value.formatToParts(program.start * 1000).find((part) => part.type === 'timeZoneName')?.value ?? ''}`.trim(),
    endIso: program.end === undefined ? undefined : new Date(program.end * 1000).toISOString(),
    isCurrent: program.id === currentProgramId.value,
    actionLabel: t('live.openCurrentStream', { channel: channelTitle.value, program: program.title }),
  }
}).filter((program) => program.visible))

const previewProgramId = shallowRef<string | null>(null)
const isProgramPreviewOpen = shallowRef(false)
const previewProgram = computed(() => programs.value.find((program) => program.id === previewProgramId.value) ?? null)
const {
  cardRef: programAnchorRef,
  openPreview: openProgramPopup,
  closePreview: closeProgramPopup,
  handleFocusOut: handleProgramFocusOut,
} = mediaCardPreview({
  onOpen: () => { isProgramPreviewOpen.value = true },
  onClose: () => { isProgramPreviewOpen.value = false },
})

/** Tracks the mouse anchor for the channel popup. @param event Channel mouse event. */
function updateChannelPointer(event: MouseEvent): void {
  channelPointer.value = { x: event.clientX, y: event.clientY }
}

/** Hides the channel popup until the cursor stays still for one second. @param event Channel mouse movement. */
function handleChannelMouseMove(event: MouseEvent): void {
  if (channelPointer.value?.x === event.clientX && channelPointer.value.y === event.clientY) return
  closePreview()
  updateChannelPointer(event)
  openPreview()
}

/** Starts the channel popup delay at the cursor. @param event Channel mouse entry. */
function openChannelPreview(event: MouseEvent): void {
  updateChannelPointer(event)
  closeProgramPreview()
  openPreview()
}

/** Closes the channel popup and clears its mouse anchor for keyboard navigation. */
function closeChannelPreview(): void {
  closePreview()
  channelPointer.value = null
}

/** Tracks the mouse anchor for the program popup. @param event Program mouse event. */
function updateProgramPointer(event: MouseEvent): void {
  programPointer.value = { x: event.clientX, y: event.clientY }
}

/** Hides the program popup until the cursor stays still for one second. @param event Program mouse movement. */
function handleProgramMouseMove(event: MouseEvent): void {
  if (programPointer.value?.x === event.clientX && programPointer.value.y === event.clientY) return
  closeProgramPopup()
  updateProgramPointer(event)
  openProgramPopup()
}

/** Starts the shared preview delay for a program cell. @param id Program identity. @param event Cell hover or focus event. */
function openProgramPreview(id: string, event: MouseEvent | FocusEvent): void {
  closeChannelPreview()
  if (previewProgramId.value !== id) {
    closeProgramPopup()
    programPointer.value = null
  }
  if ('clientX' in event) updateProgramPointer(event)
  previewProgramId.value = id
  programAnchorRef.value = event.currentTarget as HTMLElement
  openProgramPopup()
}

/** Closes the program popup and cancels any pending opening. */
function closeProgramPreview(): void {
  closeProgramPopup()
  previewProgramId.value = null
  programPointer.value = null
}

/** Emits the channel target, never a program identifier. */
function selectChannel(): void {
  emit('select-live', props.channel.live)
}
</script>

<template>
  <article class="live-tv-channel" :class="{ 'live-tv-channel--selected': props.selected }">
    <button
      ref="cardRef"
      class="live-tv-channel__header"
      type="button"
      :aria-label="[t('live.watchChannel', { channel: channelTitle }), sourceTitle].filter(Boolean).join(' · ')"
      @mouseenter="openChannelPreview"
      @mousemove="handleChannelMouseMove"
      @mouseleave="closeChannelPreview"
      @focusin="openPreview"
      @focusout="handleFocusOut"
      @keydown.esc="closePreview"
      @click="selectChannel"
    >
      <span class="live-tv-channel__identity">
        <img v-if="logoUrl" class="live-tv-channel__logo" :src="logoUrl" alt="" loading="lazy" @error="markImageUrlFailed(logoUrl)" />
        <span v-else class="live-tv-channel__name">{{ channelTitle }}</span>
      </span>
      <span v-if="props.selected" class="live-tv-channel__selected">{{ t('live.selectedChannel') }}</span>
    </button>
    <MediaCardPreviewPanel
      :item="props.channel"
      :display-title="channelTitle"
      :is-preview-open="isPreviewOpen"
      thumbnail-orientation="landscape"
      :service-title="sourceTitle"
      :anchor-ref="cardRef"
      :pointer-position="channelPointer"
    >
      <p v-if="sourceTitle" class="live-tv-channel__preview-source">{{ t('media.source') }} : {{ sourceTitle }}</p>
    </MediaCardPreviewPanel>

    <ul
      v-if="programs.length"
      class="live-tv-channel__programs"
      :aria-label="t('live.channelPrograms', { channel: channelTitle })"
    >
      <li
        v-for="program in programs"
        :key="program.id"
        class="live-tv-channel__program"
        :style="program.position"
        @mouseenter="openProgramPreview(program.id, $event)"
        @mousemove="handleProgramMouseMove"
        @mouseleave="closeProgramPreview"
        @focusin="openProgramPreview(program.id, $event)"
        @focusout="handleProgramFocusOut"
        @keydown.esc="closeProgramPreview"
      >
        <button
          class="live-tv-channel__program-action"
          :class="{ 'live-tv-channel__program-action--current': program.isCurrent }"
          type="button"
          :disabled="!program.isCurrent"
          :aria-label="`${program.startLabel} · ${program.endLabel ?? program.unknownEndLabel} · ${program.isCurrent ? program.actionLabel : program.title}`"
          :aria-current="program.isCurrent ? 'true' : undefined"
          @click="program.isCurrent && selectChannel()"
        >
          <span v-program-content="program.isCurrent" class="live-tv-channel__program-content">
            <img v-if="program.imageUrl" class="live-tv-channel__thumbnail" :style="{ objectFit: props.thumbnailImageFit }" :src="program.imageUrl" alt="" loading="lazy" @error="markImageUrlFailed(program.imageUrl)" />
            <span class="live-tv-channel__program-copy">
              <span v-fit-times class="live-tv-channel__times">
                <time :datetime="program.startIso">{{ program.startLabel }}</time>
                <span aria-hidden="true"> – </span>
                <time v-if="program.endLabel" :datetime="program.endIso">{{ program.endLabel }}</time>
                <span v-else>{{ program.unknownEndLabel }}</span>
              </span>
              <span class="live-tv-channel__program-title">{{ program.title }}</span>
              <span v-if="program.alternativeTitleLabel" class="live-tv-channel__subtitle">{{ program.alternativeTitleLabel }}</span>
            </span>
          </span>
        </button>
      </li>
    </ul>
    <p v-else class="live-tv-channel__empty">{{ t('live.programUnavailable') }}</p>
    <MediaCardPreviewPanel
      v-if="previewProgram"
      :item="props.channel"
      :display-title="previewProgram.title"
      :show-title="false"
      :is-preview-open="isProgramPreviewOpen"
      thumbnail-orientation="landscape"
      :service-title="sourceTitle"
      :anchor-ref="programAnchorRef"
      :pointer-position="programPointer"
    >
      <div
        class="live-tv-channel__preview-details"
        :class="{ 'live-tv-channel__preview-details--with-image': previewProgram.imageUrl }"
      >
        <img
          v-if="previewProgram.imageUrl"
          class="live-tv-channel__preview-image"
          :src="previewProgram.imageUrl"
          alt=""
          @error="markImageUrlFailed(previewProgram.imageUrl)"
        />
        <div class="live-tv-channel__preview-copy">
          <h3 class="live-tv-channel__preview-title">{{ previewProgram.title }}</h3>
          <p class="live-tv-channel__preview-source">{{ previewProgram.startLabel }} – {{ previewProgram.endLabel ?? previewProgram.unknownEndLabel }}</p>
          <p v-if="previewProgram.alternativeTitleLabel">{{ previewProgram.alternativeTitleLabel }}</p>
          <p class="live-tv-channel__preview-source">{{ channelTitle }}<span v-if="sourceTitle"> · {{ sourceTitle }}</span></p>
          <p v-if="previewProgram.overview">{{ previewProgram.overview }}</p>
        </div>
      </div>
    </MediaCardPreviewPanel>
  </article>
</template>

<style scoped>
.live-tv-channel {
  display: grid;
  grid-template-columns: var(--live-channel-width) var(--live-timeline-width);
  min-width: 0;
  border-bottom: 1px solid var(--live-grid-border);
  background: var(--bg-surface);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
}

.live-tv-channel--selected {
  box-shadow: inset 0 0 0 1px var(--color-primary);
}

.live-tv-channel__header {
  position: sticky;
  left: 0;
  z-index: 3;
  box-sizing: border-box;
  min-height: 128px;
  padding: 8px;
  border: 0;
  border-radius: 0;
  color: var(--text-primary);
  font: inherit;
  text-align: left;
  cursor: pointer;
  border-right: 1px solid var(--live-grid-border);
  background: var(--bg-surface-strong);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-width: 0;
}

.live-tv-channel__identity {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  width: 100%;
  min-height: 64px;
  padding: 0;
  border: 0;
  background: var(--bg-surface);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
  color: var(--text-primary);
  text-align: left;
  cursor: pointer;
  font: inherit;
}

.live-tv-channel__logo {
  width: 100%;
  height: 64px;
  object-fit: contain;
}

.live-tv-channel__name,
.live-tv-channel__program-title {
  font-size: 1.05rem;
  font-weight: 700;
  text-align: center;
  overflow-wrap: anywhere;
}

.live-tv-channel__preview-details {
  display: flow-root;
  max-width: 100%;
}

.live-tv-channel__preview-details--with-image {
  width: min(560px, calc(100vw - 56px));
}

.live-tv-channel__preview-copy {
  overflow-wrap: anywhere;
}

.live-tv-channel__preview-copy > * + * {
  margin-top: 12px;
}

.live-tv-channel__preview-title {
  margin: 0;
  color: var(--text-primary);
  font-size: 1.1rem;
  font-weight: 800;
  line-height: 1.2;
}

.live-tv-channel__preview-image {
  display: block;
  float: left;
  width: 200px;
  margin: 0 16px 12px 0;
  max-width: 100%;
  max-height: 180px;
  object-fit: contain;
}

.live-tv-channel__preview-source,
.live-tv-channel__subtitle,
.live-tv-channel__times,
.live-tv-channel__empty {
  color: var(--text-secondary);
  font-size: 0.85rem;
  overflow-wrap: anywhere;
}

.live-tv-channel__selected {
  position: absolute;
  right: 8px;
  bottom: 8px;
  left: 8px;
  text-align: center;
  color: var(--color-primary);
  font-size: 0.8rem;
  font-weight: 700;
}

.live-tv-channel__programs {
  position: relative;
  min-width: 0;
  margin: 0;
  padding: 0;
  list-style: none;
  background-image: linear-gradient(to right, var(--live-grid-border) 1px, transparent 1px);
  background-size: var(--live-quarter-width) 100%;
}

.live-tv-channel__program {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  min-width: 0;
}

.live-tv-channel__program-action {
  display: flex;
  align-items: flex-start;
  width: 100%;
  height: 100%;
  min-width: 0;
  box-sizing: border-box;
  padding: 0;
  overflow: clip;
  border: 1px solid transparent;
  border-inline-color: var(--live-grid-border);
  border-radius: 0;
  background: var(--bg-surface);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
  color: var(--text-primary);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.live-tv-channel__program-action--current {
  border-color: var(--color-primary);
}

.live-tv-channel__program-action:disabled {
  cursor: default;
  opacity: 1;
}

.live-tv-channel__program-content {
  container: live-program-content / size;
  display: flex;
  flex: 0 0 auto;
  width: 100%;
  height: 100%;
}

.live-tv-channel__program-action--current .live-tv-channel__program-content {
  position: sticky;
  left: var(--live-channel-width);
}

.live-tv-channel__program-content--text-priority .live-tv-channel__thumbnail {
  display: none;
}

.live-tv-channel__program-action--current .live-tv-channel__program-copy {
  position: static;
}

.live-tv-channel__thumbnail {
  flex: 0 0 auto;
  width: auto;
  max-width: none;
  height: 100%;
  aspect-ratio: 16 / 9;
  object-fit: cover;
}

.live-tv-channel__program-copy {
  position: sticky;
  left: var(--live-channel-width);
  max-width: min(400px, calc(100vw - var(--live-channel-width) - 48px));
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  padding: 8px;
}

.live-tv-channel__times {
  display: block;
  white-space: nowrap;
}

.live-tv-channel__times--overflow {
  height: 0;
  overflow: hidden;
  visibility: hidden;
}

.live-tv-channel__program-title,
.live-tv-channel__subtitle {
  font-weight: 700;
  text-align: center;
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.live-tv-channel__empty {
  position: sticky;
  left: var(--live-channel-width);
  align-self: center;
  justify-self: start;
  margin: 0;
  padding: 8px;
}

.live-tv-channel__header:hover,
.live-tv-channel__program-action:hover:not(:disabled) {
  filter: brightness(1.12);
}

.live-tv-channel__header:focus-visible,
.live-tv-channel__program-action:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: -2px;
}

@media (max-width: 520px) {
  .live-tv-channel__preview-image {
    float: none;
    margin: 0 0 12px;
  }
}

@container live-program-content (max-aspect-ratio: 16 / 9) {
  .live-tv-channel__thumbnail {
    display: none;
  }
}
</style>
