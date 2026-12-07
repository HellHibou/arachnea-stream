<script setup lang="ts">
import { computed, onMounted, useTemplateRef, watch } from 'vue'

import { markImageUrlFailed, resolveImageUrl } from '@/composables/media/useFailedImageUrls'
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
  /** Counter incremented when the user requests a return to now. */
  nowRequest: number
}

const props = withDefaults(defineProps<Props>(), { thumbnailImageFit: 'cover' })
const emit = defineEmits<{
  /** Channel target only, even when a past/future program was clicked. */
  'select-live': [target: LiveSelectionTarget]
}>()
const { t, resolvedLanguage } = useI18n()
const programsRef = useTemplateRef<HTMLElement>('programsRef')
const channelTitle = computed(() => props.channel.title ?? props.channel.source)
const logoUrl = computed(() => resolveImageUrl([props.channel.logoUrl, props.channel.imageUrl]))
const currentProgramId = computed(() => currentLiveProgram(props.channel, props.now)?.id ?? null)
const timeFormatter = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset',
}))
const dateFormatter = computed(() => new Intl.DateTimeFormat(resolvedLanguage.value, {
  day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset',
}))

/** Formats cross-midnight boundaries with a date as well as local time. @param timestamp Unix seconds. */
function formatTime(timestamp: number): string {
  const formatter = formatLiveGuideDate(timestamp) === formatLiveGuideDate(props.window.start)
    ? timeFormatter.value : dateFormatter.value
  return formatter.format(timestamp * 1000)
}

const programs = computed(() => props.channel.programs.map((program) => ({
  ...program,
  imageUrl: resolveImageUrl([program.imageLandscapeUrl, program.imagePosterUrl, program.imagePortraitUrl, program.imageUrl]),
  startLabel: formatTime(program.start),
  startIso: new Date(program.start * 1000).toISOString(),
  endLabel: program.end === undefined ? null : formatTime(program.end),
  endIso: program.end === undefined ? undefined : new Date(program.end * 1000).toISOString(),
  isCurrent: program.id === currentProgramId.value,
  actionLabel: t('live.openCurrentStream', { channel: channelTitle.value, program: program.title }),
})))

/** Emits the channel target, never a program identifier. */
function selectChannel(): void {
  emit('select-live', props.channel.live)
}

/** Shows the current card inside the desktop rail without moving the page or keyboard focus. */
function scrollToCurrentProgram(): void {
  const rail = programsRef.value
  const current = rail?.querySelector<HTMLElement>('[data-current-program="true"]')
  if (!rail || !current || globalThis.window.matchMedia('(max-width: 720px)').matches) return
  rail.scrollTo({ left: rail.scrollLeft + current.getBoundingClientRect().left - rail.getBoundingClientRect().left })
}

onMounted(scrollToCurrentProgram)
watch([currentProgramId, () => props.nowRequest], scrollToCurrentProgram, { flush: 'post' })
</script>

<template>
  <article class="live-tv-channel" :class="{ 'live-tv-channel--selected': props.selected }">
    <header class="live-tv-channel__header">
      <button class="live-tv-channel__identity" type="button" @click="selectChannel">
        <img v-if="logoUrl" class="live-tv-channel__logo" :src="logoUrl" alt="" loading="lazy" @error="markImageUrlFailed(logoUrl)" />
        <span class="live-tv-channel__name">{{ channelTitle }}</span>
      </button>
      <span class="live-tv-channel__source">{{ props.channel.source }}</span>
      <span v-if="props.selected" class="live-tv-channel__selected">{{ t('live.selectedChannel') }}</span>
      <button class="live-tv-channel__play" type="button" :aria-label="t('live.watchChannel', { channel: channelTitle })" @click="selectChannel">
        {{ t('live.watchLive') }}
      </button>
    </header>

    <ul
      v-if="programs.length"
      ref="programsRef"
      class="live-tv-channel__programs"
      tabindex="0"
      :aria-label="t('live.channelPrograms', { channel: channelTitle })"
    >
      <li v-for="program in programs" :key="program.id" class="live-tv-channel__program">
        <button
          class="live-tv-channel__program-action"
          :class="{ 'live-tv-channel__program-action--current': program.isCurrent }"
          type="button"
          :aria-label="`${program.startLabel} · ${program.endLabel ?? t('live.unknownEnd')} · ${program.actionLabel}`"
          :aria-current="program.isCurrent ? 'true' : undefined"
          :data-current-program="program.isCurrent"
          @click="selectChannel"
        >
          <img v-if="program.imageUrl" class="live-tv-channel__thumbnail" :style="{ objectFit: props.thumbnailImageFit }" :src="program.imageUrl" alt="" loading="lazy" @error="markImageUrlFailed(program.imageUrl)" />
          <span class="live-tv-channel__program-copy">
            <span class="live-tv-channel__times">
              <time :datetime="program.startIso">{{ program.startLabel }}</time>
              <span aria-hidden="true"> – </span>
              <time v-if="program.endLabel" :datetime="program.endIso">{{ program.endLabel }}</time>
              <span v-else>{{ t('live.unknownEnd') }}</span>
            </span>
            <span v-if="program.isCurrent" class="live-tv-channel__current">{{ t('live.onNow') }}</span>
            <span class="live-tv-channel__program-title">{{ program.title }}</span>
            <span v-if="program.alternativeTitleLabel" class="live-tv-channel__subtitle">{{ program.alternativeTitleLabel }}</span>
            <span class="live-tv-channel__action-label">{{ t('live.watchCurrentLive') }}</span>
          </span>
        </button>
      </li>
    </ul>
    <p v-else class="live-tv-channel__empty">{{ t('live.programUnavailable') }}</p>
  </article>
</template>

<style scoped>
.live-tv-channel {
  display: grid;
  grid-template-columns: minmax(150px, 190px) minmax(0, 1fr);
  gap: 18px;
  min-width: 0;
  padding: 18px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
}

.live-tv-channel--selected {
  border-color: var(--color-primary);
}

.live-tv-channel__header {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
}

.live-tv-channel__identity {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-primary);
  text-align: left;
  cursor: pointer;
  font: inherit;
}

.live-tv-channel__logo {
  width: 84px;
  height: 48px;
  object-fit: contain;
}

.live-tv-channel__name,
.live-tv-channel__program-title {
  font-size: 1.05rem;
  font-weight: 700;
  overflow-wrap: anywhere;
}

.live-tv-channel__source,
.live-tv-channel__subtitle,
.live-tv-channel__times,
.live-tv-channel__empty {
  color: var(--text-secondary);
  font-size: 0.85rem;
  overflow-wrap: anywhere;
}

.live-tv-channel__selected,
.live-tv-channel__current {
  color: var(--color-primary);
  font-size: 0.8rem;
  font-weight: 700;
}

.live-tv-channel__play {
  min-height: 44px;
  padding: 8px 12px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-accent-primary);
  color: var(--text-primary);
  font: inherit;
  font-size: 0.85rem;
  font-weight: 700;
  cursor: pointer;
}

.live-tv-channel__programs {
  display: flex;
  gap: 12px;
  min-width: 0;
  margin: 0;
  padding: 4px;
  overflow-x: auto;
  list-style: none;
  scrollbar-width: thin;
  scrollbar-color: var(--border-color-primary) transparent;
}

.live-tv-channel__program {
  display: flex;
  flex: 0 0 260px;
}

.live-tv-channel__program-action {
  display: flex;
  flex-direction: column;
  width: 100%;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface-strong);
  color: var(--text-primary);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.live-tv-channel__program-action--current {
  border-color: var(--color-primary);
  box-shadow: inset 0 0 0 1px var(--color-primary);
}

.live-tv-channel__thumbnail {
  width: 100%;
  height: 112px;
  object-fit: cover;
}

.live-tv-channel__program-copy {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
}

.live-tv-channel__action-label {
  color: var(--text-secondary);
  font-size: 0.8rem;
}

.live-tv-channel__empty {
  align-self: center;
  margin: 0;
}

.live-tv-channel__identity:hover,
.live-tv-channel__program-action:hover,
.live-tv-channel__play:hover {
  filter: brightness(1.12);
}

.live-tv-channel__identity:focus-visible,
.live-tv-channel__play:focus-visible,
.live-tv-channel__program-action:focus-visible,
.live-tv-channel__programs:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

@media (max-width: 720px) {
  .live-tv-channel {
    grid-template-columns: minmax(0, 1fr);
    padding: 12px;
  }

  .live-tv-channel__identity {
    flex-direction: row;
    align-items: center;
  }

  .live-tv-channel__programs {
    flex-direction: column;
    overflow-x: visible;
  }

  .live-tv-channel__program {
    flex-basis: auto;
  }

  .live-tv-channel__program-action {
    flex-direction: row;
    align-items: flex-start;
  }

  .live-tv-channel__thumbnail {
    flex-shrink: 0;
    width: 80px;
    height: 70px;
    margin: 12px 0 12px 12px;
    border-radius: var(--radius);
  }
}
</style>
