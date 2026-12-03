<script setup lang="ts">
import { onUnmounted } from 'vue'
import { useI18n } from '@/i18n'
import { useStorage } from '@/services/storage'
import { queuePlayerPreferences } from '@/services/profilePlayerPreferences'
import { getProfileContext, isCurrentProfile } from '@/services/profileContext'
import type { VideoJsTextTrackSettings } from '@/types/media'
import SubtitleParameters from '@/components/parameters/SubtitleParameters.vue'

/** Immediate player editor attached to the stable fullscreen host. */
defineProps<{
  /** Stable player host that owns the fullscreen overlay. */
  attach: HTMLElement
  /** Current visual settings read from the active player. */
  appearance: VideoJsTextTrackSettings | null
}>()
const emit = defineEmits<{
  close: []
  'update:appearance': [value: VideoJsTextTrackSettings | null]
}>()
const { t } = useI18n()
const parameters = useStorage().getParameters()
const context = getProfileContext()
const previousFocus = document.activeElement
onUnmounted(() => {
  if (previousFocus instanceof HTMLElement && previousFocus.isConnected) previousFocus.focus()
})

/** Saves ordered languages and removes translation permissions for removed languages. @param languages Ordered language codes. */
function updateLanguages(languages: string[]): void {
  updateTranslation(Object.fromEntries(Object.entries(parameters['videoPlayer.subtitleTranslationByLanguage'].value)
    .filter(([language]) => languages.includes(language))), languages)
}

/** Applies and queues the shared subtitle preferences under the original profile. @param translation Per-language permission map. @param languages Ordered language codes, defaulting to the current list. */
function updateTranslation(translation: Record<string, boolean>, languages = parameters['videoPlayer.subtitleLanguagePriority'].value): void {
  if (!context || !isCurrentProfile(context)) return
  parameters['videoPlayer.subtitleLanguages'].value = [...languages]
  parameters['videoPlayer.subtitleLanguagePriority'].value = [...languages]
  parameters['videoPlayer.subtitleTranslationByLanguage'].value = { ...translation }
  queuePlayerPreferences({
    'videoPlayer.subtitleLanguagePriority': languages,
    'videoPlayer.subtitleLanguages': languages,
    'videoPlayer.subtitleTranslationByLanguage': translation,
    'arachnea.videoPlayer.preferences.audioTrack': null,
    'arachnea.videoPlayer.preferences.textTrack': { id: null, language: null, label: null, kind: null, mode: 'disabled', origin: 'profile' },
  }, context)
}
</script>

<template>
  <v-dialog :model-value="true" :attach="attach" width="720" scrollable class="subtitle-dialog"
    :aria-label="t('settings.subtitleAppearance.title')"
    @update:model-value="!$event && emit('close')">
    <v-card class="subtitle-dialog__surface" @keydown.stop @keyup.stop @keydown.esc="emit('close')">
      <v-card-text>
        <SubtitleParameters
          :appearance="appearance"
          :menu-attach="attach"
          :languages="parameters['videoPlayer.subtitleLanguagePriority'].value"
          :translation-by-language="parameters['videoPlayer.subtitleTranslationByLanguage'].value"
          :allow-browser-translation="parameters['videoPlayer.allowBrowserSubtitleTranslation'].value"
          @update:appearance="emit('update:appearance', $event)"
          @update:languages="updateLanguages"
          @update:translation-by-language="updateTranslation"
          @update:allow-browser-translation="parameters['videoPlayer.allowBrowserSubtitleTranslation'].value = $event"
        />
      </v-card-text>
      <v-card-actions>
        <v-btn @click="emit('close')">{{ t('settings.subtitleAppearance.close') }}</v-btn>
      </v-card-actions>
    </v-card>
  </v-dialog>
</template>

<style scoped>
.subtitle-dialog :deep(.v-overlay__content) {
  max-width: calc(100% - 32px);
  max-height: calc(100% - 32px);
  margin: 16px;
}

.subtitle-dialog__surface {
  background: var(--bg-surface);
  color: var(--text-primary);
  font-family: inherit;
}

.subtitle-dialog :deep(.v-overlay__scrim) {
  backdrop-filter: var(--backdrop-filter-strong);
  background: rgb(0 0 0 / 45%);
  opacity: 1;
}
</style>
