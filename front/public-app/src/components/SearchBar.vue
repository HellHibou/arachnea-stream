<script setup lang="ts">
import { computed, ref } from 'vue'
import type { SearchFilterOption } from '@/services/rustify'
import { useI18n } from '@/i18n'

/**
 * Props accepted by the search form component.
 */
interface Props {
  /**
   * Controlled search query value.
   */
  modelValue: string
  /**
   * Placeholder shown when the field is empty.
   * @default 'Chercher...'
   */
  placeholder?: string
  /**
   * Label displayed on the submit button.
   * @default 'Chercher'
   */
  buttonLabel?: string
  /**
   * Available media type filter values.
   * @default []
   */
  mediaTypeOptions?: SearchFilterOption[]
  /**
   * Selected media type values.
   * @default []
   */
  selectedMediaTypes?: string[]
  /**
   * Available service filter values.
   * @default []
   */
  serviceOptions?: SearchFilterOption[]
  /**
   * Selected service values; an empty list searches every service.
   * @default []
   */
  selectedServices?: string[]
}

/** Component props with applied defaults. */
const props = withDefaults(defineProps<Props>(), {
  placeholder: 'Chercher...',
  buttonLabel: 'Chercher',
  mediaTypeOptions: () => [],
  selectedMediaTypes: () => [],
  serviceOptions: () => [],
  selectedServices: () => [],
})

const emit = defineEmits<{
  /** Emitted when the search query changes. */
  'update:modelValue': [value: string]
  /** Emitted when selected media types change. */
  'update:selectedMediaTypes': [value: string[]]
  /** Emitted when selected services change. */
  'update:selectedServices': [value: string[]]
  /** Emitted when the search form is submitted. */
  submit: []
}>()

/** Internationalization utilities. */
const { t } = useI18n()

/**
 * Reference to the search input element for programmatic focus.
 */
const searchInputRef = ref<HTMLInputElement | null>(null)

/**
 * Emits the updated field value so the parent keeps the search state in sync.
 * @param event Input event fired by the search field.
 */
function onInput(event: Event) {
  const target = event.target as HTMLInputElement
  emit('update:modelValue', target.value)
}

/**
 * Emits the search submit event without reloading the page.
 */
function onSubmit() {
  emit('submit')
}

/**
 * Emits the selected media type from the single-select browser option.
 * @param event Change event fired by the select element.
 */
function onMediaTypeChange(event: Event) {
  const value = (event.target as HTMLSelectElement).value
  emit('update:selectedMediaTypes', value ? [value] : [])
}

/** Whether the service selection menu is open. */
const isServiceMenuOpen = ref(false)

/** Label shown on the service combobox trigger for the current selection. */
const serviceSelectionLabel = computed(() => {
  const values = props.selectedServices
  if (values.length === 0) {
    return t('filters.all')
  }
  if (values.length === 1) {
    return props.serviceOptions.find((option) => option.value === values[0])?.label ?? values[0]!
  }
  return t('filters.servicesSelected', { count: values.length })
})

/** Clears the service selection so every service is searched. */
function selectAllServices() {
  emit('update:selectedServices', [])
}

/**
 * Adds or removes one service from the current selection.
 * @param value Service id to toggle.
 */
function toggleService(value: string) {
  const values = props.selectedServices.includes(value)
    ? props.selectedServices.filter((item) => item !== value)
    : [...props.selectedServices, value]
  emit('update:selectedServices', values)
}

/**
 * Focuses the search input element.
 */
function focus() {
  searchInputRef.value?.focus()
}

defineExpose({ focus })
</script>

<template>
  <form class="search-bar" role="search" @submit.prevent="onSubmit">
    <label class="search-bar__field">
      <!-- Keep a real label for screen readers while leaving the visual layout uncluttered. -->
      <span class="search-bar__label">{{ t('search.label') }}</span>
      <v-icon class="search-bar__field-icon" icon="$Search" size="22" aria-hidden="true" />
      <input
        ref="searchInputRef"
        class="search-bar__input"
        :placeholder="placeholder"
        :value="modelValue"
        type="search"
        @input="onInput"
      />
    </label>

    <div class="search-bar__filters">
      <label class="search-bar__select-field">
        <span class="search-bar__label">{{ t('filters.type') }}</span>
        <select
          class="search-bar__select"
          :value="selectedMediaTypes[0] ?? ''"
          @change="onMediaTypeChange"
        >
          <option v-for="option in mediaTypeOptions" :key="option.value" :value="option.value">
            {{ option.label }}
          </option>
        </select>
      </label>

      <div class="search-bar__select-field">
        <span class="search-bar__label">{{ t('filters.service') }}</span>
        <v-menu v-model="isServiceMenuOpen" :close-on-content-click="false" :offset="7">
          <template #activator="{ props: activatorProps }">
            <button
              v-bind="activatorProps"
              class="search-bar__select search-bar__service-trigger"
              type="button"
              :aria-label="t('filters.service')"
            >
              <span class="search-bar__service-label">{{ serviceSelectionLabel }}</span>
              <v-icon icon="mdi-chevron-down" size="18" aria-hidden="true" />
            </button>
          </template>

          <div class="search-bar__service-menu" role="group" :aria-label="t('filters.service')">
            <!-- "All" is a plain action, the service rows below carry the checkboxes. -->
            <button
              type="button"
              class="search-bar__service-option search-bar__service-option--all"
              :class="{ 'is-active': selectedServices.length === 0 }"
              :aria-pressed="selectedServices.length === 0"
              @click="selectAllServices"
            >
              {{ t('filters.all') }}
            </button>
            <label v-for="option in serviceOptions" :key="option.value" class="search-bar__service-option">
              <input
                class="search-bar__service-checkbox"
                type="checkbox"
                :checked="selectedServices.includes(option.value)"
                @change="toggleService(option.value)"
              />
              <span>{{ option.label }}</span>
            </label>
          </div>
        </v-menu>
      </div>
    </div>

    <button class="search-bar__button" type="submit">
      {{ buttonLabel }}
    </button>
  </form>
</template>

<style scoped>
.search-bar {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  gap: 10px;
  align-items: center;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-transparent);
  box-shadow:
    var(--shadow-heavy),
    var(--inset-light);
  backdrop-filter: var(--backdrop-filter-medium);
}

.search-bar__field {
  position: relative;
  display: block;
}

.search-bar__select-field {
  display: block;
}

.search-bar__filters {
  display: flex;
  align-items: center;
  gap: 10px;
}

.search-bar__field-icon {
  position: absolute;
  top: 50%;
  left: 18px;
  transform: translateY(-50%);
  color: var(--text-disabled);
  pointer-events: none;
}

.search-bar__label {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.search-bar__input {
  width: 100%;
  min-height: 40px;
  padding: 0 18px 0 52px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  outline: none;
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
  font-size: 1.05rem;
  letter-spacing: 0.01em;
  transition:
    border-color var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease,
    background-color var(--duration-fast) ease;
}

.search-bar__select {
  min-width: 170px;
  min-height: 40px;
  padding: 10px 14px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
}

.search-bar__service-trigger {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  text-align: left;
  cursor: pointer;
}

.search-bar__service-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-bar__service-menu {
  min-width: 220px;
  max-width: calc(100vw - 32px);
  max-height: 320px;
  overflow-y: auto;
  padding: 6px;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface-strong);
  box-shadow: var(--shadow-heavy);
  backdrop-filter: var(--backdrop-filter-medium);
}

.search-bar__service-option {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 34px;
  padding: 6px 10px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.search-bar__service-option:hover,
.search-bar__service-option:focus-visible {
  background: var(--bg-surface);
  color: var(--color-primary);
}

.search-bar__service-option:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: -2px;
}

.search-bar__service-option--all {
  font-weight: 600;
}

.search-bar__service-option--all.is-active {
  color: var(--color-primary);
}

.search-bar__service-checkbox {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--color-primary);
  cursor: pointer;
}

:deep(.v-overlay__content) {
  background: transparent;
  box-shadow: none;
}

.search-bar__select:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.search-bar__input::placeholder {
  color: var(--text-disabled);
}

.search-bar__input:focus {
  border-color: var(--color-primary);
  background: var(--bg-surface);
}

.search-bar__input:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.search-bar__button {
  min-width: 116px;
  min-height: 40px;
  padding: 0 20px;
  border: 0;
  border-radius: var(--radius);
  background: var(--bg-accent-primary);
  color: var(--text-primary);
  font: inherit;
  font-size: 1rem;
  font-weight: 700;
  letter-spacing: 0.01em;
  cursor: pointer;
  transition:
    transform var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease,
    filter var(--duration-fast) ease;
}

.search-bar__button:hover {
  transform: translateY(-1px);
  filter: brightness(1.04);
}
.search-bar__button:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}


@media (max-width: 720px) {
  .search-bar {
    grid-template-columns: 1fr;
    padding: 10px;
  }

  .search-bar__filters {
    display: grid;
    grid-template-columns: 1fr;
  }

  .search-bar__select {
    width: 100%;
    min-width: 0;
  }

  .search-bar__button {
    width: 100%;
  }
}
</style>
