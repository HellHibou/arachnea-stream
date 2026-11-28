<script setup lang="ts">
import { computed, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'

import type { EntryPlayerServerOption } from '@/composables/entry-details/entryVideoPlayer'
import {
  formatServerLanguageValue,
  formatServerStatus,
  NO_SERVER_LANGUAGE,
  serverStatusTooltip,
} from '@/composables/video/video-js-media-renderer/serverPicker'
import { useI18n } from '@/i18n'

interface Props {
  /** Server rows offered by the in-player picker. @default [] */
  serverPickerOptions?: EntryPlayerServerOption[]
  /** Identifier of the active server. @default null */
  activePlayerId?: string | null
  /** Whether the cinema layout toggle is available. @default false */
  showCinemaToggle?: boolean
  /** Whether the cinema layout is currently active. @default false */
  isCinemaMode?: boolean
  /** Keeps the action bar visible instead of relying on playback state rules. @default false */
  alwaysVisible?: boolean
}

const props = withDefaults(defineProps<Props>(), {
  serverPickerOptions: () => [],
  activePlayerId: null,
  showCinemaToggle: false,
  isCinemaMode: false,
  alwaysVisible: false,
})

const emit = defineEmits<{
  /** Requests activation of one server. */
  'select-server': [playerId: string]
  /** Requests a cinema layout change. */
  'update:is-cinema-mode': [value: boolean]
}>()

/** Internationalization utilities. */
const { t } = useI18n()
/** Container of the floating action bar. */
const overlay = useTemplateRef<HTMLElement>('overlay')
/** Whether the floating server list is expanded. */
const isServerMenuOpen = ref(false)
/** Listeners owned by the floating server picker. */
const listeners = new AbortController()

watch(() => props.serverPickerOptions.length > 1, (visible) => {
  if (!visible) isServerMenuOpen.value = false
})

/** Whether the action bar has at least one control to display. */
const hasActions = computed(() => props.showCinemaToggle || props.serverPickerOptions.length > 1)

document.addEventListener('pointerdown', (event) => {
  if (!overlay.value?.contains(event.target as Node)) isServerMenuOpen.value = false
}, { signal: listeners.signal })
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') isServerMenuOpen.value = false
}, { signal: listeners.signal })
onBeforeUnmount(() => listeners.abort())

/** @param playerId Identifier of the server selected from the floating list. */
function selectServer(playerId: string) {
  isServerMenuOpen.value = false
  emit('select-server', playerId)
}
</script>

<template>
  <div
    v-if="hasActions"
    ref="overlay"
    class="videojs-media-paused-server"
    :class="{ 'videojs-media-paused-server--always-visible': props.alwaysVisible }"
  >
    <div class="videojs-media-paused-server__actions">
      <button
        v-if="props.serverPickerOptions.length > 1"
        type="button"
        class="videojs-media-paused-server__toggle"
        :title="t('player.serverMenu.label')"
        :aria-label="t('player.serverMenu.label')"
        :aria-expanded="isServerMenuOpen"
        @click="isServerMenuOpen = !isServerMenuOpen"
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
      v-if="isServerMenuOpen"
      class="videojs-media-paused-server__menu arachnea-server-picker"
      role="menu"
      :aria-label="t('player.serverMenu.label')"
    >
      <div class="arachnea-server-picker__header" aria-hidden="true">
        <span class="arachnea-server-picker__header__status" />
        <span class="arachnea-server-picker__name">{{ t('player.serverMenu.name') }}</span>
        <span class="arachnea-server-picker__header__audio" />
        <span class="arachnea-server-picker__header__subtitles" />
      </div>

      <button
        v-for="option in props.serverPickerOptions"
        :key="option.id"
        type="button"
        class="arachnea-server-picker__item"
        role="menuitemradio"
        :aria-checked="option.id === props.activePlayerId"
        @click="selectServer(option.id)"
      >
        <span
          class="arachnea-server-picker__status"
          :title="serverStatusTooltip(option.status)"
        >{{ formatServerStatus(option.status) }}</span>
        <span class="arachnea-server-picker__name">{{ option.label }}</span>
        <span class="arachnea-server-picker__audio">{{ formatServerLanguageValue(option.audio) }}</span>
        <span class="arachnea-server-picker__subtitles">{{ option.subtitles.length ? option.subtitles.map(formatServerLanguageValue).join(' · ') : NO_SERVER_LANGUAGE }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped src="./pausedServer.css"></style>

<style scoped>
/* An embedded placeholder has no Video.js playback state to reveal the bar. */
.videojs-media-paused-server--always-visible {
  display: block;
}
</style>
