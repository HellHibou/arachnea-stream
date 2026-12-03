<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from '@/i18n'
import type { VideoJsTextTrackSettings } from '@/types/media'
import ParametersSection from './ParametersSection.vue'
import ParametersPanel from './ParametersPanel.vue'
import ParameterSwitch from './ParameterSwitch.vue'
import ParameterSubtitleLanguages from './ParameterSubtitleLanguages.vue'

/** Controlled subtitle section shared by the settings draft and the active player. */
const props = defineProps<{
  /** Visual overrides, or null for the player defaults. */
  appearance: VideoJsTextTrackSettings | null
  /** Preferred subtitle languages in descending priority. */
  languages: string[]
  /** Permission to generate a translated track for each language. */
  translationByLanguage: Record<string, boolean>
  /** Device-local permission for browser page translation of cues. */
  allowBrowserTranslation: boolean
  /** Optional fullscreen host for dropdown menus; defaults to the document overlay. */
  menuAttach?: HTMLElement
}>()
const emit = defineEmits<{
  'update:appearance': [value: VideoJsTextTrackSettings | null]
  'update:languages': [value: string[]]
  'update:translationByLanguage': [value: Record<string, boolean>]
  'update:allowBrowserTranslation': [value: boolean]
}>()
const { t } = useI18n()
const id = useId()
const colors = ['#FFF', '#000', '#F00', '#0F0', '#00F', '#FF0', '#F0F', '#0FF']
const colorNames = ['white', 'black', 'red', 'green', 'blue', 'yellow', 'magenta', 'cyan']
const fonts = ['proportionalSansSerif', 'monospaceSansSerif', 'proportionalSerif', 'monospaceSerif', 'casual', 'script', 'small-caps']
const edges = ['none', 'raised', 'depressed', 'uniform', 'dropshadow']
const sizes = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3, 4]
const appearanceFields = [
  { key: 'fontFamily', default: fonts[0]!, options: fonts.map((value) => ({ value, label: `fonts.${value}` })) },
  { key: 'fontPercent', default: 1, options: sizes.map((value) => ({ value, text: `${value * 100}%` })) },
  ...(['color', 'backgroundColor', 'windowColor'] as const).flatMap((key) => [
    { key, default: key === 'color' ? '#FFF' : '#000', options: colors.map((value, index) => ({ value, label: `colors.${colorNames[index]}` })) },
    { key: key === 'color' ? 'textOpacity' : key === 'backgroundColor' ? 'backgroundOpacity' : 'windowOpacity',
      default: key === 'windowColor' ? '0' : '1',
      options: (key === 'color' ? ['1', '0.5'] : ['1', '0.5', '0']).map((value) => ({ value, text: `${Number(value) * 100}%` })) },
  ]),
  { key: 'edgeStyle', default: 'none', options: edges.map((value) => ({ value, label: `edges.${value}` })) },
] as const
const fields = computed(() => appearanceFields.map((field) => ({
  ...field,
  preview: ['color', 'backgroundColor', 'windowColor', 'edgeStyle'].includes(field.key),
  options: field.options.map((option) => ({
    value: option.value,
    title: 'text' in option ? option.text : t(`settings.subtitleAppearance.${option.label}`),
  })),
})))
const edgeShadows: Record<string, string> = {
  none: 'none',
  raised: '1px 1px #222, 2px 2px #222, 3px 3px #222',
  depressed: '1px 1px #ccc, 0 1px #ccc, -1px -1px #222, 0 -1px #222',
  uniform: '0 0 4px #222, 0 0 4px #222, 0 0 4px #222, 0 0 4px #222',
  dropshadow: '2px 2px 3px #222, 2px 2px 4px #222, 2px 2px 5px #222',
}

/** Emits one selected appearance value without mutating the parent. @param key Setting key. @param value Selected value. */
function selectAppearance(key: string, value: string | number): void {
  emit('update:appearance', { ...props.appearance, [key]: key === 'fontPercent' ? Number(value) : value })
}

/** Updates one appearance field without mutating the parent value. @param key Setting key. @param event Native select change. */
function updateAppearance(key: string, event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  selectAppearance(key, value)
}
</script>

<template>
  <ParametersSection :title="t('settings.subtitleAppearance.title')" class="subtitle-parameters">
    <div class="subtitle-parameters__appearance">
      <ParametersPanel v-for="field in fields" :key="field.key" :title="t(`settings.subtitleAppearance.${field.key}`)">
        <v-select
          v-if="field.preview"
          :id="`${id}-${field.key}`"
          class="subtitle-parameters__preview-select"
          :aria-label="t(`settings.subtitleAppearance.${field.key}`)"
          :model-value="appearance?.[field.key as keyof VideoJsTextTrackSettings] ?? field.default"
          :items="field.options"
          :menu-props="{ attach: menuAttach ?? false }"
          :list-props="{ bgColor: 'var(--bg-surface)', style: { color: 'var(--text-primary)' } }"
          variant="outlined"
          density="compact"
          hide-details
          @update:model-value="selectAppearance(field.key, $event)"
        >
          <template #item="{ props: itemProps, item }">
            <v-list-item v-bind="itemProps">
              <template v-if="field.key !== 'edgeStyle'" #prepend>
                <span class="subtitle-parameters__swatch" :style="{ backgroundColor: String(item.value) }" aria-hidden="true" />
              </template>
              <template #title>
                <span :class="{ 'subtitle-parameters__edge-preview': field.key === 'edgeStyle' }"
                  :style="field.key === 'edgeStyle' ? { textShadow: edgeShadows[String(item.value)] } : undefined">
                  {{ item.title }}
                </span>
              </template>
            </v-list-item>
          </template>
          <template #selection="{ item }">
            <span v-if="field.key !== 'edgeStyle'" class="subtitle-parameters__swatch"
              :style="{ backgroundColor: String(item.value) }" aria-hidden="true" />
            <span :class="{ 'subtitle-parameters__edge-preview': field.key === 'edgeStyle' }"
              :style="field.key === 'edgeStyle' ? { textShadow: edgeShadows[String(item.value)] } : undefined">
              {{ item.title }}
            </span>
          </template>
        </v-select>
        <select
          v-else
          :id="`${id}-${field.key}`"
          class="subtitle-parameters__select"
          :aria-label="t(`settings.subtitleAppearance.${field.key}`)"
          :value="appearance?.[field.key as keyof VideoJsTextTrackSettings] ?? field.default"
          @change="updateAppearance(field.key, $event)"
        >
          <option v-for="option in field.options" :key="option.value" :value="option.value">
            {{ option.title }}
          </option>
        </select>
      </ParametersPanel>
      <ParametersPanel :title="t('settings.browserSubtitleTranslation')">
        <ParameterSwitch
          :input-id="`${id}-browser-translation`"
          :leading-label="t('settings.inactive')"
          :trailing-label="t('settings.active')"
          :checked="allowBrowserTranslation"
          @update:checked="emit('update:allowBrowserTranslation', $event)"
        />
      </ParametersPanel>
    </div>
    <ParametersPanel>
      <button type="button" class="subtitle-parameters__reset" @click="emit('update:appearance', null)">
        {{ t('settings.subtitleAppearance.reset') }}
      </button>
    </ParametersPanel>

    <ParametersPanel>
      <ParameterSubtitleLanguages
        :model-value="languages"
        :translation-by-language="translationByLanguage"
        :label="t('settings.subtitleLanguagesTitle')"
        @update:model-value="emit('update:languages', $event)"
        @update:translation-by-language="emit('update:translationByLanguage', $event)"
      />
    </ParametersPanel>
  </ParametersSection>
</template>

<style scoped>
.subtitle-parameters {
  container: subtitle-parameters / inline-size;
  gap: 8px;
  padding-bottom: 16px;
}

.subtitle-parameters__appearance {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px 20px;
}

.subtitle-parameters__appearance :deep(.parameters__panel) {
  min-width: 0;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
}

.subtitle-parameters__appearance .subtitle-parameters__select {
  width: 100%;
  min-width: 0;
}

@container subtitle-parameters (min-width: 560px) {
  .subtitle-parameters__appearance {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.subtitle-parameters__select,
.subtitle-parameters__reset {
  min-height: 40px;
  padding: 8px 14px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
}

.subtitle-parameters__select {
  width: min(100%, var(--parameters-control-width));
}

.subtitle-parameters__preview-select {
  width: 100%;
  min-width: 0;
  color: var(--text-primary);
}

.subtitle-parameters__preview-select :deep(.v-field) {
  border-radius: var(--radius);
  background: var(--bg-surface);
  font: inherit;
}

.subtitle-parameters__preview-select :deep(.v-select__selection) {
  gap: 8px;
}

.subtitle-parameters__swatch {
  display: inline-block;
  flex: 0 0 14px;
  width: 14px;
  height: 14px;
  margin-right: 8px;
  border: 1px solid #888;
  border-radius: 2px;
}

.subtitle-parameters__edge-preview {
  padding: 2px 6px;
  border-radius: 4px;
  background: #555;
  color: #fff;
}

.subtitle-parameters__reset {
  margin-left: auto;
  cursor: pointer;
}

.subtitle-parameters__select:focus-visible,
.subtitle-parameters__reset:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

@media (max-width: 720px) {
  .subtitle-parameters__select {
    width: 100%;
  }
}
</style>
