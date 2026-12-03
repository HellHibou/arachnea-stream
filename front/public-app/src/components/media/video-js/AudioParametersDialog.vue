<script setup lang="ts">
import { onUnmounted } from 'vue'
import { useI18n } from '@/i18n'
import { useStorage } from '@/services/storage'
import { queuePlayerPreferences } from '@/services/profilePlayerPreferences'
import { getProfileContext, isCurrentProfile } from '@/services/profileContext'
import type { VideoJsTrackProfile } from '@/types/media'
import AudioParameters from '@/components/parameters/AudioParameters.vue'

/** Immediate audio editor attached to the stable fullscreen player host. */
defineProps<{
  /** Stable player host that owns the fullscreen overlay. */
  attach: HTMLElement
}>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const parameters = useStorage().getParameters()
const context = getProfileContext()
const previousFocus = document.activeElement
onUnmounted(() => {
  if (previousFocus instanceof HTMLElement && previousFocus.isConnected) previousFocus.focus()
})

/** Queues audio changes and clears manual track choices so the new rules apply. @param values Changed audio preferences. */
function savePreferences(values: Record<string, unknown>): void {
  if (!context || !isCurrentProfile(context)) return
  queuePlayerPreferences({
    ...values,
    'arachnea.videoPlayer.preferences.audioTrack': null,
    'arachnea.videoPlayer.preferences.textTrack': { id: null, language: null, label: null, kind: null, mode: 'disabled', origin: 'profile' },
  }, context)
}

/** Updates audio profiles without changing their associated subtitle behavior. @param profiles Ordered profiles. */
function updateProfiles(profiles: VideoJsTrackProfile[]): void {
  if (!context || !isCurrentProfile(context)) return
  const next = profiles.map((profile) => ({ ...profile }))
  parameters['videoPlayer.trackProfiles'].value = next
  savePreferences({ 'videoPlayer.trackProfiles': next })
}

/** Applies and saves the audio-description preference. @param enabled Whether audio description may be selected. */
function updateAudioDescription(enabled: boolean): void {
  if (!context || !isCurrentProfile(context)) return
  parameters['videoPlayer.allowAudioDescription'].value = enabled
  savePreferences({ 'videoPlayer.allowAudioDescription': enabled })
}
</script>

<template>
  <v-dialog :model-value="true" :attach="attach" width="900" scrollable class="audio-dialog"
    :aria-label="t('settings.preferredAudioLanguages')"
    @update:model-value="!$event && emit('close')">
    <v-card class="audio-dialog__surface" @keydown.stop @keyup.stop @keydown.esc="emit('close')">
      <v-card-text>
        <AudioParameters
          :profiles="parameters['videoPlayer.trackProfiles'].value"
          :allow-audio-description="parameters['videoPlayer.allowAudioDescription'].value"
          @update:profiles="updateProfiles"
          @update:allow-audio-description="updateAudioDescription"
        />
      </v-card-text>
      <v-card-actions>
        <v-btn @click="emit('close')">{{ t('settings.subtitleAppearance.close') }}</v-btn>
      </v-card-actions>
    </v-card>
  </v-dialog>
</template>

<style scoped>
.audio-dialog :deep(.v-overlay__content) {
  max-width: calc(100% - 32px);
  max-height: calc(100% - 32px);
  margin: 16px;
}

.audio-dialog__surface {
  background: var(--bg-surface);
  color: var(--text-primary);
  font-family: inherit;
}

.audio-dialog :deep(.v-overlay__scrim) {
  backdrop-filter: var(--backdrop-filter-strong);
  background: rgb(0 0 0 / 45%);
  opacity: 1;
}
</style>
