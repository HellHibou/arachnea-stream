<script setup lang="ts">
import { computed, useId, useTemplateRef } from 'vue'

import type { VideoJsTextTrackSettings, MediaCardCollectionMode } from '@/types/media'
import {
  type HomePreferences,
  type Parameters as StorageParameters,
} from '@/services/storage'
import { type SkipChapterType } from '@/composables/video/video-js-media-renderer/chapters'
import { useI18n } from '@/i18n'
import { isDesktopApp, openAdministrationWindow } from '@/services/rustify'

import ParameterSegmented from './parameters/ParameterSegmented.vue'
import ParameterSlider from './parameters/ParameterSlider.vue'
import SubtitleParameters from './parameters/SubtitleParameters.vue'
import AudioParameters from './parameters/AudioParameters.vue'
import ParameterSwitch from './parameters/ParameterSwitch.vue'
import ProfileCommonPreferences from './profiles/ProfileCommonPreferences.vue'
import ParametersPanel from './parameters/ParametersPanel.vue'
import ParametersSection from './parameters/ParametersSection.vue'

/** Detached refs supplied by the settings editor; controls never access shared storage. */
const { parameters, homePreferences, cinemaModeByDefault, subtitleAppearance } = defineProps<{
  parameters: StorageParameters
  /** Detached visual subtitle preferences. */
  subtitleAppearance: VideoJsTextTrackSettings | null
  homePreferences: Pick<HomePreferences, 'showSectionEditingButtons'>
  /** Device-only cinema default edited by the parent draft. */
  cinemaModeByDefault: boolean
}>()
const emit = defineEmits<{
  'update:subtitle-appearance': [value: VideoJsTextTrackSettings | null]
  /** Updates the detached device-only preference without writing to storage. */
  'update:cinema-mode-by-default': [enabled: boolean]
}>()
const { t } = useI18n()
/** Settings root containing navigation targets. */
const parametersRoot = useTemplateRef<HTMLElement>('parametersRoot')
/** Unique component identifier for generating element IDs. */
const componentId = useId()
/** Unique ID for the thumbnail orientation switch. */
const thumbnailOrientationInputId = `${componentId}-thumbnail-orientation`
/** Unique ID for the thumbnail image fit switch. */
const thumbnailImageFitInputId = `${componentId}-thumbnail-image-fit`
/** Unique name for the collection mode segmented control. */
const collectionModeInputName = `${componentId}-collection-mode`
/** Unique ID for the show section editing buttons switch. */
const showSectionEditingButtonsInputId = `${componentId}-show-section-editing-buttons`
/** Unique ID for the background animation switch. */
const backgroundAnimationInputId = `${componentId}-background-animation`
/** Unique ID for the background image fit switch. */
const backgroundImageFitInputId = `${componentId}-background-image-fit`
/** Unique ID for the use trailer as background switch. */
const useTrailerAsBackgroundInputId = `${componentId}-use-trailer-as-background`
/** Unique ID for the use catalog banners as background switch. */
const useCatalogBannersAsBackgroundInputId = `${componentId}-use-catalog-banners-as-background`
/** Unique ID for the embedded player mode select. */
const embeddedPlayerModeInputId = `${componentId}-embedded-player-mode`
/** Skippable chapter types whose autoskip switch stays in the parameters panel; the other types are configured from the player menu. */
const AUTOSKIP_PARAMETER_TYPES = ['ads'] as const satisfies readonly SkipChapterType[]

/** Unique input ID suffix per autoskip switch exposed in the parameters panel. */
const autoskipInputIdSuffix: Record<(typeof AUTOSKIP_PARAMETER_TYPES)[number], string> = {
  ads: 'autoskip-ads',
}
/** Collection mode type excluding single-row for search. */
type SearchCollectionMode = Exclude<MediaCardCollectionMode, 'single-row'>
/** Available options for search collection mode selection. */
const searchCollectionModeOptions = computed<Array<{ value: SearchCollectionMode; label: string }>>(() => [
  { value: 'grid', label: t('layout.grid') },
  { value: 'list', label: t('layout.list') },
])
/** Available thumbnail orientation options for the segmented control. */
const thumbnailOrientationOptions = computed<Array<{ value: 'portrait' | 'landscape'; label: string }>>(() => [
  { value: 'portrait', label: t('settings.portrait') },
  { value: 'landscape', label: t('settings.landscape') },
])
/** Available thumbnail image fit options for the segmented control. */
const thumbnailImageFitOptions = computed<Array<{ value: 'cover' | 'contain'; label: string }>>(() => [
  { value: 'cover', label: t('settings.cropped') },
  { value: 'contain', label: t('settings.complete') },
])
/** Available background animation options for the segmented control. */
const backgroundAnimationOptions = computed<Array<{ value: boolean; label: string }>>(() => [
  { value: false, label: t('settings.fixed') },
  { value: true, label: t('settings.animated') },
])
/** Available background image fit options for the segmented control. */
const backgroundImageFitOptions = computed<Array<{ value: 'cover' | 'contain'; label: string }>>(() => [
  { value: 'cover', label: t('settings.cropped') },
  { value: 'contain', label: t('settings.complete') },
])
/** Configured subtitle languages, highest priority first. */
const subtitleLanguages = computed(() => parameters['videoPlayer.subtitleLanguagePriority'].value)
/** Per-language authorization to generate subtitles by translation. */
const subtitleTranslationByLanguage = computed(
  () => parameters['videoPlayer.subtitleTranslationByLanguage'].value,
)
/** Whether the dedicated administration window can be opened from this desktop app. */
const canOpenAdministration = isDesktopApp()

/** Visible settings blocks, in the same order as their navigation targets. */
const sections = computed(() => [
  { id: 'display', title: t('settings.general') },
  { id: 'background', title: t('settings.background') },
  ...(canOpenAdministration ? [{ id: 'administration', title: t('settings.administration') }] : []),
  { id: 'player', title: t('settings.player') },
  { id: 'audio-languages', title: t('settings.preferredAudioLanguages') },
  { id: 'subtitles', title: t('settings.subtitleAppearance.title') },
])

/**
 * Scrolls the dialog body to a block and moves keyboard focus to it.
 * @param id Settings block identifier.
 */
function scrollToSection(id: string): void {
  const target = parametersRoot.value?.querySelector<HTMLElement>(`[id="${componentId}-${id}"]`)
  const body = parametersRoot.value?.closest<HTMLElement>('.v-card-text')
  if (!target || !body) return

  target.focus({ preventScroll: true })
  body.scrollTo({
    top: body.scrollTop + target.getBoundingClientRect().top - body.getBoundingClientRect().top,
    behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth',
  })
}

/** Current search collection mode derived from parameters. */
const searchCollectionMode = computed<SearchCollectionMode>(() =>
  parameters.collectionMode.value === 'list' ? 'list' : 'grid',
)

/**
 * Forwards the thumbnail orientation selected by the segmented control.
 *
 * @param value Newly selected thumbnail orientation.
 */
function handleThumbnailOrientationUpdate(value: string | number | boolean) {
  parameters.thumbnailOrientation.value = value as 'portrait' | 'landscape'
}

/**
 * Forwards the thumbnail fit mode selected by the segmented control.
 *
 * @param value Newly selected thumbnail fit mode.
 */
function handleThumbnailImageFitUpdate(value: string | number | boolean) {
  parameters.thumbnailImageFit.value = value as 'cover' | 'contain'
}

/**
 * Forwards the thumbnail size multiplier selected by the slider.
 *
 * @param value Newly selected thumbnail size multiplier.
 */
function handleThumbnailSizeMultiplierUpdate(value: number) {
  parameters.thumbnailSizeMultiplier.value = value
}

/**
 * Forwards the result collection layout selected by the segmented control.
 *
 * @param value Newly selected collection mode.
 */
function handleCollectionModeUpdate(value: string | number | boolean) {
  if (value !== 'grid' && value !== 'list') {
    return
  }

  parameters.collectionMode.value = value as 'grid' | 'list'
}

/**
 * Forwards the home editing button visibility selected by the switch.
 *
 * @param checked Checked state reported by the reusable switch component.
 */
function handleShowSectionEditingButtonsUpdate(checked: boolean) {
  homePreferences.showSectionEditingButtons.value = checked
}

/**
 * Forwards the background animation preference selected by the segmented control.
 *
 * @param value Newly selected background animation state.
 */
function handleBackgroundAnimationUpdate(value: string | number | boolean) {
  parameters.isBackgroundAnimated.value = value as boolean
}

/**
 * Forwards the background image fit preference selected by the segmented control.
 *
 * @param value Newly selected background image fit mode.
 */
function handleBackgroundImageFitUpdate(value: string | number | boolean) {
  parameters.backgroundImageFit.value = value as 'cover' | 'contain'
}

/**
 * Forwards the trailer background preference selected by the segmented control.
 *
 * @param value Newly selected trailer usage state.
 */
function handleUseTrailerAsBackgroundUpdate(value: string | number | boolean) {
  parameters.useTrailerAsBackground.value = value as boolean
}

/**
 * Forwards the catalog banner background preference selected by the switch.
 *
 * @param checked Checked state reported by the reusable switch component.
 */
function handleUseCatalogBannersAsBackgroundUpdate(checked: boolean) {
  parameters.useCatalogBannersAsBackground.value = checked
}

/**
 * Updates the draft for the embedded player mode selected by the user.
 *
 * @param event Change event fired by the embedded player mode select.
 */
function handleEmbeddedPlayerModeUpdate(event: Event) {
  const target = event.target as HTMLSelectElement
  parameters.securityMode.value = target.value as 'unsafe' | 'confirmation' | 'safe'
}

/**
 * Updates the draft for the automatic chapter skip preference selected by the switch.
 *
 * @param chapterType Skippable chapter type owning the `videoPlayer.autoskip.*` parameter.
 * @param checked Checked state reported by the reusable switch component.
 */
function handleAutoskipUpdate(chapterType: SkipChapterType, checked: boolean) {
  parameters[`videoPlayer.autoskip.${chapterType}`].value = checked
}

/**
 * Updates the draft for the configured subtitle languages.
 *
 * @param value New ordered language code list.
 */
function handleSubtitleLanguagesUpdate(value: string[]): void {
  parameters['videoPlayer.subtitleLanguagePriority'].value = value
}

/**
 * Updates the draft for per-language subtitle translation authorization.
 *
 * @param value Updated authorization map.
 */
function handleSubtitleTranslationByLanguageUpdate(value: Record<string, boolean>): void {
  parameters['videoPlayer.subtitleTranslationByLanguage'].value = value
}

/** Opens the dedicated administration window in the desktop application. */
function handleOpenAdministration(): void {
  void openAdministrationWindow()
}
</script>

<template>
  <section ref="parametersRoot" class="parameters" :aria-label="t('settings.ariaLabel')">
    <nav class="parameters__navigation" :aria-label="t('settings.ariaLabel')">
      <h2 class="parameters__navigation-title">{{ t('navigation.settings') }}</h2>
      <button
        v-for="section in sections"
        :key="section.id"
        type="button"
        class="parameters__navigation-button"
        :aria-controls="`${componentId}-${section.id}`"
        @click="scrollToSection(section.id)"
      >
        {{ section.title }}
      </button>
    </nav>
    <div class="parameters__content">
      <ParametersSection :id="`${componentId}-display`" tabindex="-1" class="parameters__group--columns" :title="t('settings.general')">
        <div class="parameters__grid parameters__grid--responsive">
          <ProfileCommonPreferences
            :language="parameters.language.value" :theme="parameters.theme.value"
            @update:language="parameters.language.value = $event"
            @update:theme="parameters.theme.value = $event"
          />

          <ParametersPanel :title="t('settings.thumbnailFormat')">
            <ParameterSegmented
              :input-name="thumbnailOrientationInputId"
              :label="t('settings.thumbnailFormat')"
              :model-value="parameters.thumbnailOrientation.value"
              :options="thumbnailOrientationOptions"
              @update:model-value="handleThumbnailOrientationUpdate"
            />
          </ParametersPanel>
   
          <ParametersPanel :title="t('settings.thumbnailSize')">
            <ParameterSlider
              :label="t('settings.thumbnailSize')"
              :model-value="parameters.thumbnailSizeMultiplier.value"
              :min="0.5"
              :max="1.5"
              :step="0.10"
              :value-suffix="'×'"
              @update:model-value="handleThumbnailSizeMultiplierUpdate"
            />
          </ParametersPanel>

          <ParametersPanel :title="t('settings.imageDisplay')">
            <ParameterSegmented
              :input-name="thumbnailImageFitInputId"
              :label="t('settings.imageDisplay')"
              :model-value="parameters.thumbnailImageFit.value"
              :options="thumbnailImageFitOptions"
              @update:model-value="handleThumbnailImageFitUpdate"
            />
          </ParametersPanel>

          <ParametersPanel :title="t('settings.cardLayout')">
            <ParameterSegmented
              :input-name="collectionModeInputName"
              :label="t('settings.cardLayout')"
              :model-value="searchCollectionMode"
              :options="searchCollectionModeOptions"
              @update:model-value="handleCollectionModeUpdate"
            />
          </ParametersPanel>
          <ParametersPanel :title="t('settings.editingButtons')">
            <ParameterSwitch
              :input-id="showSectionEditingButtonsInputId"
              :leading-label="t('settings.hidden')"
              :trailing-label="t('settings.visible')"
              :checked="homePreferences.showSectionEditingButtons.value"
              @update:checked="handleShowSectionEditingButtonsUpdate"
            />
          </ParametersPanel>
        </div>
      </ParametersSection>

      <ParametersSection :id="`${componentId}-background`" tabindex="-1" class="parameters__group--bottom-spacing parameters__group--columns" :title="t('settings.background')">
        <div class="parameters__grid parameters__grid--responsive">
           <ParametersPanel :title="t('settings.backgroundImage')">
             <ParameterSwitch
               :input-id="useCatalogBannersAsBackgroundInputId"
               :leading-label="t('settings.inactive')"
               :trailing-label="t('settings.active')"
               :checked="parameters.useCatalogBannersAsBackground.value"
               @update:checked="handleUseCatalogBannersAsBackgroundUpdate"
             />
           </ParametersPanel>

           <ParametersPanel :title="t('settings.backgroundAnimation')" :disabled="!parameters.useCatalogBannersAsBackground.value">
             <ParameterSegmented
               :input-name="backgroundAnimationInputId"
               :label="t('settings.backgroundAnimation')"
               :model-value="parameters.isBackgroundAnimated.value"
               :options="backgroundAnimationOptions"
               :disabled="!parameters.useCatalogBannersAsBackground.value"
               @update:model-value="handleBackgroundAnimationUpdate"
             />
           </ParametersPanel>

           <ParametersPanel
             :title="t('settings.imageDisplay')"
             :disabled="parameters.isBackgroundAnimated.value || !parameters.useCatalogBannersAsBackground.value"
           >
             <ParameterSegmented
               :input-name="backgroundImageFitInputId"
               :label="t('settings.imageDisplay')"
               :model-value="parameters.backgroundImageFit.value"
               :options="backgroundImageFitOptions"
               :disabled="parameters.isBackgroundAnimated.value || !parameters.useCatalogBannersAsBackground.value"
               @update:model-value="handleBackgroundImageFitUpdate"
             />
           </ParametersPanel>

           <ParametersPanel :title="t('settings.trailerUsage')">
             <ParameterSwitch
               :input-id="useTrailerAsBackgroundInputId"
               :leading-label="t('settings.inactive')"
               :trailing-label="t('settings.active')"
               :checked="parameters.useTrailerAsBackground.value"
               @update:checked="handleUseTrailerAsBackgroundUpdate"
             />
           </ParametersPanel>
         </div>
       </ParametersSection>

      <ParametersSection v-if="canOpenAdministration" :id="`${componentId}-administration`" tabindex="-1" :title="t('settings.administration')">
        <div class="parameters__grid">
          <ParametersPanel :title="t('settings.openAdministration')">
            <button
              type="button"
              class="parameters__action-button"
              @click="handleOpenAdministration"
            >
              {{ t('settings.openAdministration') }}
            </button>
          </ParametersPanel>
        </div>
      </ParametersSection>
      <ParametersSection :id="`${componentId}-player`" tabindex="-1" class="parameters__group--player-spacing parameters__group--columns" :title="t('settings.player')">
        <div class="parameters__grid parameters__grid--responsive">
          <ParametersPanel :title="t('settings.securityMode')">
            <label class="parameters__select-field" :for="embeddedPlayerModeInputId">
              <span class="parameters__select-label">{{ t('settings.securityMode') }}</span>
              <select
                :id="embeddedPlayerModeInputId"
                class="parameters__select"
                :value="parameters.securityMode.value"
                @change="handleEmbeddedPlayerModeUpdate"
              >
                <option
                  v-for="mode in ['safe', 'confirmation', 'unsafe']"
                  :key="mode"
                  :value="mode"
                >
                  {{ t(`settings.${mode}`) }}
                </option>
              </select>
            </label>
          </ParametersPanel>
          <ParametersPanel :title="t('settings.cinemaModeByDefault')">
            <ParameterSwitch
              :input-id="`${componentId}-cinema-mode-by-default`"
              :leading-label="t('settings.inactive')"
              :trailing-label="t('settings.active')"
              :checked="cinemaModeByDefault"
              @update:checked="emit('update:cinema-mode-by-default', $event)"
            />
          </ParametersPanel>

          <ParametersPanel
            v-for="chapterType in AUTOSKIP_PARAMETER_TYPES"
            :key="chapterType"
            :title="t(`settings.autoskip.${chapterType}`)"
          >
            <ParameterSwitch
              :input-id="`${componentId}-${autoskipInputIdSuffix[chapterType]}`"
              :leading-label="t('settings.inactive')"
              :trailing-label="t('settings.active')"
              :checked="parameters[`videoPlayer.autoskip.${chapterType}`].value"
              @update:checked="(checked: boolean) => handleAutoskipUpdate(chapterType, checked)"
            />
          </ParametersPanel>

        </div>
      </ParametersSection>

      <AudioParameters
        :id="`${componentId}-audio-languages`"
        tabindex="-1"
        :profiles="parameters['videoPlayer.trackProfiles'].value"
        :allow-audio-description="parameters['videoPlayer.allowAudioDescription'].value"
        @update:profiles="parameters['videoPlayer.trackProfiles'].value = $event"
        @update:allow-audio-description="parameters['videoPlayer.allowAudioDescription'].value = $event"
      />

      <SubtitleParameters
        :id="`${componentId}-subtitles`"
        tabindex="-1"
        :appearance="subtitleAppearance"
        :languages="subtitleLanguages"
        :translation-by-language="subtitleTranslationByLanguage"
        :allow-browser-translation="parameters['videoPlayer.allowBrowserSubtitleTranslation'].value"
        @update:appearance="emit('update:subtitle-appearance', $event)"
        @update:languages="handleSubtitleLanguagesUpdate"
        @update:translation-by-language="handleSubtitleTranslationByLanguageUpdate"
        @update:allow-browser-translation="parameters['videoPlayer.allowBrowserSubtitleTranslation'].value = $event"
      />
    </div>
  </section>
</template>

<style scoped>
.parameters__action-button {
  padding: 8px 12px;
  border: 1px solid var(--border-color-primary);
  border-radius: 8px;
  color: var(--text-primary);
  background: var(--bg-surface);
  cursor: pointer;
}

.parameters__action-button:hover,
.parameters__action-button:focus-visible {
  border-color: var(--color-primary);
}

.parameters {
  display: grid;
  grid-template-columns: minmax(100px, 180px) minmax(0, 1fr);
  align-items: start;
  gap: 16px;
}

.parameters__navigation {
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: calc(100dvh - 200px);
  overflow-y: auto;
}

.parameters__navigation-title {
  position: relative;
  margin: 2px 0 12px;
  padding: 8px 0 10px 12px;
  color: var(--text-primary);
  font-size: 1.5rem;
  font-weight: 800;
  letter-spacing: 0.01em;
  line-height: 1.2;
  overflow-wrap: anywhere;
}

.parameters__navigation-title::before {
  content: '';
  position: absolute;
  top: 50%;
  left: 0;
  width: 4px;
  height: 18px;
  border-radius: 999px;
  transform: translateY(-50%);
  background: var(--bg-accent-marker-primary);
}

.parameters__navigation-button {
  padding: 10px 12px;
  border: 0;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-weight: 700;
  text-align: left;
  overflow-wrap: anywhere;
  cursor: pointer;
}

.parameters__navigation-button:hover:not(:disabled),
.parameters__navigation-button:focus-visible {
  color: var(--color-primary);
}

.parameters__navigation-button:focus-visible,
.parameters :deep(.parameters__group:focus-visible) {
  outline: var(--common-focus-ring);
  outline-offset: -2px;
}

.parameters__content {
  display: flex;
  flex-direction: column;
  min-width: 0;
  gap: 12px;
}

.parameters :deep(.parameters__group) {
  min-width: 0;
  width: 100%;
}

@media (max-width: 600px) {
  .parameters {
    grid-template-columns: 100px minmax(0, 1fr);
    gap: 8px;
  }

  .parameters__navigation-button {
    padding: 8px 4px;
    font-size: 0.85rem;
  }
}

.parameters :deep(.parameters__group--bottom-spacing) {
  padding-bottom: 7px;
}

.parameters :deep(.parameters__group--player-spacing) {
  padding-bottom: 17px;
}

.parameters__grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 0;
}

.parameters :deep(.parameters__group--columns) {
  container: settings-group / inline-size;
}

.parameters__grid--responsive {
  gap: 12px 20px;
}

.parameters__grid--responsive :deep(.profile-preferences) {
  display: contents;
}

.parameters__grid--responsive :deep(.profile-preferences__field),
.parameters__grid--responsive :deep(.parameters__panel) {
  min-width: 0;
}

.parameters__grid--responsive :deep(.parameters__panel) {
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
}

@container settings-group (min-width: 640px) {
  .parameters__grid--responsive {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.parameters__select-field {
  width: min(100%, var(--parameters-control-width));
}

.parameters__select-label {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: 0px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.parameters__select {
  width: 100%;
  min-height: 40px;
  padding: 8px 14px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
}

.parameters__select:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}
</style>
