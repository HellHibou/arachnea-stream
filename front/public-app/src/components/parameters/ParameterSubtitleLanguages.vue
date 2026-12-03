<script setup lang="ts">
import { onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import { usePriorityReorder } from '@/composables/usePriorityReorder'
import { LANGUAGES, formatLanguageLabel } from '@/services/languages'
import { ensureTranslationCatalog, serviceSupportsSubtitleTarget, toTranslationCode, translationCatalog } from '@/services/translationCatalog'
import { useI18n } from '@/i18n'
import { MAX_SUBTITLE_LANGUAGE_PRIORITY } from '@/services/storage/sanitizers'

/**
 * Props accepted by the subtitle language list control.
 */
interface Props {
  /**
   * Currently configured subtitle language codes, highest priority first.
   */
  modelValue: string[]
  /**
   * Accessible label for the list.
   */
  label: string
  /**
   * Per-language authorization to generate subtitles by translation.
   */
  translationByLanguage: Record<string, boolean>
}

const props = withDefaults(defineProps<Props>(), {})

const { t } = useI18n()

const emit = defineEmits<{
  /** Emitted when the ordered language list changes. */
  'update:modelValue': [value: string[]]
  /** Emitted when translation authorization changes. */
  'update:translationByLanguage': [value: Record<string, boolean>]
}>()

/** Working copy of the configured language list. */
const languages = ref([...props.modelValue])

watch(() => props.modelValue, (nextValue) => {
  languages.value = [...nextValue]
}, { deep: true })

/** Available subtitle language options derived from the shared catalog. */
const languageOptions = LANGUAGES.map((language) => ({
  value: language.code,
  label: formatLanguageLabel(language.code),
}))

/** Requests the catalog again when the settings view regains focus after a failure. */
function refreshCatalog(): void {
  void ensureTranslationCatalog()
}

onMounted(() => {
  refreshCatalog()
  window.addEventListener('focus', refreshCatalog)
})
onUnmounted(() => window.removeEventListener('focus', refreshCatalog))

/**
 * Checks whether a target is available for WebVTT translation.
 * @param code Configured subtitle language.
 * @returns Whether an active service can translate into this language.
 */
function isTranslationAvailable(code: string): boolean {
  const target = toTranslationCode(code)
  return target !== null && (translationCatalog.value?.services ?? [])
    .some((service) => serviceSupportsSubtitleTarget(service, target))
}

/**
 * Checks whether translation is enabled for a language row.
 *
 * @param code Configured language code.
 * @returns True when the language is explicitly authorized.
 */
function isTranslationEnabled(code: string): boolean {
  const translationCode = toTranslationCode(code)
  return translationCode !== null && props.translationByLanguage[translationCode] === true
}

/**
 * Toggles translation authorization for one language row.
 *
 * @param code Configured language code.
 * @param enabled Whether translation should be authorized.
 */
function handleTranslationToggle(code: string, enabled: boolean): void {
  const translationCode = toTranslationCode(code)
  if (!translationCode || !isTranslationAvailable(code)) return

  const next = { ...props.translationByLanguage }
  if (enabled) {
    next[translationCode] = true
  } else {
    delete next[translationCode]
  }
  emit('update:translationByLanguage', next)
}

/**
 * Updates the language code at one row.
 *
 * @param index Row index to update.
 * @param value Newly selected language code.
 */
function handleLanguageUpdate(index: number, value: string): void {
  const next = [...languages.value]
  next[index] = value
  languages.value = next
  emit('update:modelValue', languages.value)
}

/**
 * Removes the language at the given row. The first row cannot be removed.
 *
 * @param index Row index to remove.
 */
function handleRemoveLanguage(index: number): void {
  if (languages.value.length <= 1 || index === 0) {
    return
  }

  const next = [...languages.value]
  next.splice(index, 1)
  languages.value = next
  emit('update:modelValue', languages.value)
}

/**
 * Adds a new language row at the end of the list.
 */
function handleAddLanguage(): void {
  if (languages.value.length >= MAX_SUBTITLE_LANGUAGE_PRIORITY) return
  const next = [...languages.value, '']
  languages.value = next
  emit('update:modelValue', languages.value)
}

/** Shared pointer and keyboard ordering for subtitle language rows. */
const languageRows = useTemplateRef<HTMLElement>('languageRows')
const languageReorder = usePriorityReorder(languageRows, () => languages.value.length, (from, to) => {
  const next = [...languages.value]
  const [language] = next.splice(from, 1)
  if (language === undefined) return
  next.splice(to, 0, language)
  languages.value = next
  emit('update:modelValue', next)
})
</script>

<template>
  <div class="parameter-subtitle-languages">
    <span class="parameter-subtitle-languages__label">{{ label }}</span>

    <div ref="languageRows" class="parameter-subtitle-languages__lines">
      <div
        v-for="(code, index) in languages"
        :key="index"
        class="parameter-subtitle-languages__line"
        :data-priority-index="index"
        :class="{
          'parameter-subtitle-languages__line--dragging': languageReorder.sourceIndex.value === index,
          'parameter-subtitle-languages__line--drop-target': languageReorder.sourceIndex.value !== index && languageReorder.targetIndex.value === index,
        }"
      >
        <button
          type="button"
          class="parameter-subtitle-languages__button parameter-subtitle-languages__drag-handle"
          data-priority-handle
          :disabled="languages.length < 2"
          :aria-label="t('settings.reorderPriority', { index: index + 1 })"
          :title="t('settings.reorderPriority', { index: index + 1 })"
          @pointerdown="languageReorder.startDrag($event, index)"
          @pointermove="languageReorder.updateDrag"
          @pointerup="languageReorder.finishDrag"
          @pointercancel="languageReorder.cancelDrag"
          @lostpointercapture="languageReorder.cancelDrag"
          @keydown="languageReorder.handleKeydown($event, index)"
        >
          <span aria-hidden="true">⠿</span>
        </button>
        <select
          class="parameter-subtitle-languages__select"
          :value="code"
          @change="(event: Event) => handleLanguageUpdate(index, (event.target as HTMLSelectElement).value)"
        >
          <option value="">{{ t('settings.subtitleLanguages.chooseLanguage') }}</option>
          <option
            v-for="language in languageOptions"
            :key="language.value"
            :value="language.value"
          >
            {{ language.label }}
          </option>
        </select>

        <label
          v-if="code"
          class="parameter-subtitle-languages__translation"
          :title="t('settings.subtitleLanguages.generateTranslationHint', { language: formatLanguageLabel(code) })"
        >
          <input
            type="checkbox"
            class="parameter-subtitle-languages__translation-input"
            :checked="isTranslationEnabled(code)"
            :disabled="!isTranslationAvailable(code)"
            :aria-label="t('settings.subtitleLanguages.generateTranslationFor', { language: formatLanguageLabel(code) })"
            @change="(event: Event) => handleTranslationToggle(code, (event.target as HTMLInputElement).checked)"
          />
          <span class="parameter-subtitle-languages__translation-label">
            {{ t('settings.subtitleLanguages.generateTranslation') }}
          </span>
        </label>

        <button
          type="button"
          class="parameter-subtitle-languages__button parameter-subtitle-languages__button--remove"
          :class="{ 'parameter-subtitle-languages__button--hidden': index === 0 }"
          @click="handleRemoveLanguage(index)"
          :aria-label="t('settings.subtitleLanguages.removeLanguage', { code })"
        >
          −
        </button>
        <button
          type="button"
          class="parameter-subtitle-languages__button parameter-subtitle-languages__button--add"
          :class="{ 'parameter-subtitle-languages__button--hidden': index !== languages.length - 1 }"
          @click="handleAddLanguage"
          :disabled="languages.length >= MAX_SUBTITLE_LANGUAGE_PRIORITY"
          :aria-label="t('settings.subtitleLanguages.addLanguage')"
        >
          +
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.parameter-subtitle-languages {
  container: subtitle-languages / inline-size;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  flex: 1 1 100%;
}

.parameter-subtitle-languages__label {
  display: block;
  color: var(--text-primary);
  font-size: 0.92rem;
  font-weight: 700;
  margin-bottom: 8px;
  white-space: nowrap;
  margin-left: 10px;
  line-height: 1.2;
}

.parameter-subtitle-languages__lines {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
}

.parameter-subtitle-languages__line {
  display: grid;
  grid-template-columns: 28px minmax(0, 1fr) minmax(0, 1fr) 38px 38px;
  align-items: center;
  gap: 0;
  padding: 0 8px 0 0;
}

.parameter-subtitle-languages__line + .parameter-subtitle-languages__line {
  border-top: 1px solid var(--border-color-primary);
}

.parameter-subtitle-languages__select {
  width: 100%;
  min-width: 0;
  max-width: 360px;
  min-height: 40px;
}

.parameter-subtitle-languages__button {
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

.parameter-subtitle-languages__drag-handle {
  border: 0;
  align-self: stretch;
  height: auto;
  min-height: 40px;
  flex-shrink: 0;
  cursor: grab;
  touch-action: none;
  user-select: none;
}

.parameter-subtitle-languages__line--dragging {
  opacity: 0.5;
}

.parameter-subtitle-languages__line--drop-target {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.parameter-subtitle-languages__button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.parameter-subtitle-languages__button:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.parameter-subtitle-languages__button--remove {
  justify-self: end;
  grid-column: 4;
  color: var(--text-danger);
  border-color: var(--border-color-danger);
}

.parameter-subtitle-languages__button--add {
  justify-self: end;
  grid-column: 5;
  color: var(--text-primary);
  border-color: var(--border-color-primary);
}

.parameter-subtitle-languages__button--hidden {
  visibility: hidden;
}

.parameter-subtitle-languages__translation {
  margin-left: 10px;
  grid-column: 3;
  display: inline-flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 6px;
  min-height: 40px;
  color: var(--text-secondary);
  font-size: 0.82rem;
  line-height: 1.2;
  cursor: pointer;
}

.parameter-subtitle-languages__translation-input {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--accent-color);
  cursor: pointer;
}

.parameter-subtitle-languages__translation-input:disabled {
  cursor: not-allowed;
}

.parameter-subtitle-languages__translation:has(.parameter-subtitle-languages__translation-input:focus-visible) {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
  border-radius: 4px;
}

@container subtitle-languages (max-width: 620px) {
  .parameter-subtitle-languages__line {
    grid-template-columns: 28px minmax(0, 1fr) 38px 38px;
    row-gap: 6px;
  }

  .parameter-subtitle-languages__drag-handle {
    grid-column: 1;
    grid-row: 1 / span 2;
  }

  .parameter-subtitle-languages__select {
    grid-column: 2;
    grid-row: 1;
  }

  .parameter-subtitle-languages__translation {
    grid-column: 2;
    grid-row: 2;
  }

  .parameter-subtitle-languages__button--remove {
    grid-column: 3;
    grid-row: 1 / span 2;
  }

  .parameter-subtitle-languages__button--add {
    grid-column: 4;
    grid-row: 1 / span 2;
  }
}
</style>
