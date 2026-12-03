<script setup lang="ts">
import { computed, useId, useTemplateRef } from 'vue'
import { usePriorityReorder } from '@/composables/usePriorityReorder'
import { LANGUAGES, formatLanguageLabel } from '@/services/languages'
import { MAX_TRACK_PROFILES } from '@/services/storage/sanitizers'
import type { VideoJsTrackProfile } from '@/types/media'
import { useI18n } from '@/i18n'
import ParametersSection from './ParametersSection.vue'
import ParametersPanel from './ParametersPanel.vue'
import ParameterSwitch from './ParameterSwitch.vue'

/** Controlled audio preferences shared by the settings draft and the player. */
const props = defineProps<{
  /** Audio profiles, highest priority first. */
  profiles: VideoJsTrackProfile[]
  /** Whether audio-description tracks may be selected. */
  allowAudioDescription: boolean
}>()
const emit = defineEmits<{
  'update:profiles': [value: VideoJsTrackProfile[]]
  'update:allowAudioDescription': [value: boolean]
}>()
const { t } = useI18n()
const componentId = useId()
const trackProfiles = computed(() => props.profiles)
const audioRows = useTemplateRef<HTMLElement>('audioRows')
const audioReorder = usePriorityReorder(audioRows, () => trackProfiles.value.length, (from, to) => {
  const next = [...trackProfiles.value]
  const [profile] = next.splice(from, 1)
  if (!profile) return
  next.splice(to, 0, profile)
  emit('update:profiles', next)
})
const audioLanguageOptions = LANGUAGES.map((language) => ({
  value: language.code,
  label: formatLanguageLabel(language.code),
}))

/**
 * Returns the effective audio value for one profile.
 *
 * @param index Profile index.
 * @returns Audio target value or `null`.
 */
function resolveProfileAudio(index: number): string | null {
  return trackProfiles.value[index]?.audio ?? null
}

/**
 * Updates the audio language of one track profile.
 *
 * @param index Profile index.
 * @param value New audio target: `original`, a language code, or `null`.
 */
function handleProfileAudioUpdate(index: number, value: string | null) {
  const next = trackProfiles.value.map((profile) => ({ ...profile }))
  if (!next[index]) {
    next[index] = { audio: null, subtitles: 'disabled' }
  }

  next[index].audio = value ?? null
  emit('update:profiles', next)
}

/**
 * Updates the subtitle behavior of one track profile.
 *
 * @param index Profile index.
 * @param value New subtitle mode: `disabled` or `auto`.
 */
function handleProfileSubtitlesUpdate(index: number, value: 'disabled' | 'auto') {
  const next = trackProfiles.value.map((profile) => ({ ...profile }))
  if (!next[index]) {
    next[index] = { audio: null, subtitles: 'disabled' }
  }

  next[index].subtitles = value
  emit('update:profiles', next)
}

/**
 * Adds a new audio track profile at the end of the list.
 */
function handleAddAudioProfile(): void {
  if (trackProfiles.value.length >= MAX_TRACK_PROFILES) return
  const next = [...trackProfiles.value]
  next.push({ audio: 'original', subtitles: 'disabled' })
  emit('update:profiles', next)
}

/**
 * Removes the audio track profile at the given index. The first profile
 * cannot be removed.
 *
 * @param index Profile index to remove.
 */
function handleRemoveAudioProfile(index: number): void {
  if (trackProfiles.value.length <= 1 || index === 0) {
    return
  }

  const next = [...trackProfiles.value]
  next.splice(index, 1)
  emit('update:profiles', next)
}
</script>

<template>
  <ParametersSection class="audio-parameters" :title="t('settings.preferredAudioLanguages')">
    <div class="parameters__grid">
      <ParametersPanel :title="t('settings.useAudioDescriptionIfAvailable')">
        <ParameterSwitch
          :input-id="`${componentId}-allow-audio-description`"
          :leading-label="t('settings.inactive')"
          :trailing-label="t('settings.active')"
          :checked="allowAudioDescription"
          @update:checked="emit('update:allowAudioDescription', $event)"
        />
      </ParametersPanel>

      <ParametersPanel>
        <div class="parameter-track-audio-group">
          <span class="parameter-track-audio__label">{{ t('settings.playerTracks.audio') }}</span>
          <div ref="audioRows" class="parameter-track-lines">
            <div
              v-for="(profile, index) in trackProfiles"
              :key="index"
              class="parameter-track-line"
              :data-priority-index="index"
              :class="{
                'parameter-track-line--dragging': audioReorder.sourceIndex.value === index,
                'parameter-track-line--drop-target': audioReorder.sourceIndex.value !== index && audioReorder.targetIndex.value === index,
              }"
            >
              <button
                type="button"
                class="parameter-track-line__button parameter-track-line__drag-handle"
                data-priority-handle
                :disabled="trackProfiles.length < 2"
                :aria-label="t('settings.reorderPriority', { index: index + 1 })"
                :title="t('settings.reorderPriority', { index: index + 1 })"
                @pointerdown="audioReorder.startDrag($event, index)"
                @pointermove="audioReorder.updateDrag"
                @pointerup="audioReorder.finishDrag"
                @pointercancel="audioReorder.cancelDrag"
                @lostpointercapture="audioReorder.cancelDrag"
                @keydown="audioReorder.handleKeydown($event, index)"
              >
                <span aria-hidden="true">⠿</span>
              </button>
              <select
                class="parameter-track-line__select"
                :value="resolveProfileAudio(index)"
                @change="(event: Event) => {
                  handleProfileAudioUpdate(index, (event.target as HTMLSelectElement).value as string | null)
                }"
              >
                <option value="original">{{ t('settings.playerTracks.original') }}</option>
                <option
                  v-for="language in audioLanguageOptions"
                  :key="language.value"
                  :value="language.value"
                >
                  {{ language.label }}
                </option>
              </select>

              <div class="parameter-track-line__subtitles">
                <span class="parameter-track-line__subtitles-label">{{ t('settings.playerTracks.subtitles') }}</span>
                <ParameterSwitch
                  :input-id="`${componentId}-subtitles-${index}`"
                  :leading-label="t('settings.inactive')"
                  :trailing-label="t('settings.active')"
                  :checked="trackProfiles[index]?.subtitles === 'auto'"
                  @update:checked="(checked: boolean) => handleProfileSubtitlesUpdate(index, checked ? 'auto' : 'disabled')"
                />
              </div>

              <button
                type="button"
                class="parameter-track-line__button parameter-track-line__button--remove"
                :class="{ 'parameter-track-line__button--hidden': index === 0 }"
                @click="() => handleRemoveAudioProfile(index)"
                :aria-label="t('settings.removeAudioProfile')"
              >
                −
              </button>
              <button
                type="button"
                class="parameter-track-line__button parameter-track-line__button--add"
                :class="{ 'parameter-track-line__button--hidden': index !== trackProfiles.length - 1 }"
                @click="handleAddAudioProfile"
                :disabled="trackProfiles.length >= MAX_TRACK_PROFILES"
                :aria-label="t('settings.addAudioProfile')"
              >
                +
              </button>
            </div>
          </div>
        </div>
      </ParametersPanel>
    </div>
  </ParametersSection>
</template>

<style scoped>
.audio-parameters {
  container: audio-languages / inline-size;
  min-width: 0;
  padding-bottom: 7px;
}

.parameters__grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}

.parameter-track-audio-group {
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  flex: 1 1 100%;
}

.parameter-track-lines {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
}

.parameter-track-line {
  display: grid;
  grid-template-columns: 28px minmax(0, 1fr) minmax(0, 1fr) 38px 38px;
  align-items: center;
  gap: 0;
  padding: 0 8px 0 0;
}

.parameter-track-line + .parameter-track-line {
  border-top: 1px solid var(--border-color-primary);
}

.parameter-track-line__button.parameter-track-line__drag-handle {
  border: 0;
  align-self: stretch;
  height: auto;
  min-height: 40px;
  flex-shrink: 0;
  cursor: grab;
  touch-action: none;
  user-select: none;
}

.parameter-track-line--dragging {
  opacity: 0.5;
}

.parameter-track-line--drop-target {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.parameter-track-line__button--hidden {
  visibility: hidden;
}

.parameter-track-line__select {
  width: 100%;
  min-width: 0;
  max-width: 360px;
  min-height: 40px;
}

.parameter-track-line__button {
  flex-shrink: 0;
  width: 28px;
  height: 28px;
  border: 1px solid var(--border-color-primary);
  border-radius: 6px;
  background: var(--bg-surface);
  color: var(--text-primary);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.9rem;
  line-height: 1;
}

.parameter-track-line__button:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.parameter-track-line__button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.parameter-track-line__button--remove {
  justify-self: end;
  grid-column: 4;
  color: var(--text-danger);
  border-color: var(--border-color-danger);
}

.parameter-track-line__button--add {
  justify-self: end;
  grid-column: 5;
  color: var(--text-primary);
  border-color: var(--border-color-primary);
}

.parameter-track-line__subtitles {
  margin-left: 10px;
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-width: 0;
}

.parameter-track-line__subtitles-label {
  color: var(--text-primary);
  font-size: 0.92rem;
  font-weight: 600;
  white-space: nowrap;
  line-height: 30px;
}

.parameter-track-audio__label {
  display: block;
  color: var(--text-primary);
  font-size: 0.92rem;
  font-weight: 700;
  margin-bottom: 8px;
  white-space: nowrap;
  margin-left: 10px;
  line-height: 1.2;
}

@container audio-languages (max-width: 620px) {
  .parameter-track-line {
    grid-template-columns: 28px minmax(0, 1fr) 38px 38px;
    row-gap: 6px;
  }

  .parameter-track-line__drag-handle {
    grid-column: 1;
    grid-row: 1 / span 2;
  }

  .parameter-track-line__select {
    grid-column: 2;
    grid-row: 1;
  }

  .parameter-track-line__subtitles {
    grid-column: 2;
    grid-row: 2;
  }

  .parameter-track-line__button--remove {
    grid-column: 3;
    grid-row: 1 / span 2;
  }

  .parameter-track-line__button--add {
    grid-column: 4;
    grid-row: 1 / span 2;
  }
}
</style>
