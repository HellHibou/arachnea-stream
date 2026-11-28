<script setup lang="ts">

import type { SearchFilterOption } from '@/services/rustify'
import type { ChannelAttribution } from '@/types/entry'
import MainBarToolbar from './main-bar/MainBarToolbar.vue'

/**
 * Props accepted by the main toolbar displayed above the current screen.
 */
interface Props {
  /** Channel returned for the active category. @default null */
  categoryChannel?: ChannelAttribution | null
  /** Navigation trigger availability and controlled expansion. @default false */
  showNavigationButton?: boolean
  /** Whether the navigation sidebar or drawer is expanded. @default false */
  isNavigationOpen?: boolean
  /**
   * Controlled search query value.
   */
  modelValue: string
  /**
   * Indicates whether the back button should be rendered.
   * @default false
   */
  showBackButton?: boolean
  /**
   * Indicates whether the search bar should be visible.
   * @default false
   */
  isSearchVisible?: boolean
  /**
   * Available media type filter labels.
   * @default []
   */
  mediaTypeOptions?: SearchFilterOption[]
  /**
   * Selected media type filter labels.
   * @default []
   */
  selectedMediaTypes?: string[]
  /**
   * Available service filter labels.
   * @default []
   */
  serviceOptions?: SearchFilterOption[]
  /**
   * Selected service filter values; an empty list searches every service.
   * @default []
   */
  selectedServices?: string[]
}

/** Component props with applied defaults. */
withDefaults(defineProps<Props>(), {
  categoryChannel: null,
  showBackButton: false,
  showNavigationButton: false,
  isNavigationOpen: false,
  isSearchVisible: false,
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
  /** Emitted when the back button is clicked. */
  back: []
  /** Emitted when the home button is clicked. */
  home: []
  /** Emitted when the navigation toggle is clicked. */
  'toggle-navigation': []
  /** Emitted when the search toggle is clicked. */
  'toggle-search': []
  /** Emitted when settings are requested from the profile menu. */
  settings: []
}>()


/**
 * Focuses the search input inside the search bar.
 * Only works when the search bar is visible.
 */
function focusSearchInput() {
  // Forward to the toolbar's SearchBar via DOM query (simple and reliable)
  const searchInput = document.querySelector('.main-bar__search .search-bar__input') as HTMLInputElement | null
  searchInput?.focus()
}

/** Restores focus to the mobile drawer trigger after dismissal. */
function focusNavigationButton(): void {
  document.getElementById('app-navigation-toggle')?.focus()
}
defineExpose({ focusSearchInput, focusNavigationButton })
</script>

<template>
  <header class="main-bar">
    <MainBarToolbar
      :category-channel="categoryChannel"
      :model-value="modelValue"
      :show-back-button="showBackButton"
      :show-navigation-button="showNavigationButton"
      :is-navigation-open="isNavigationOpen"
      :is-search-visible="isSearchVisible"
      :media-type-options="mediaTypeOptions"
      :selected-media-types="selectedMediaTypes"
      :service-options="serviceOptions"
      :selected-services="selectedServices"
      @update:model-value="emit('update:modelValue', $event)"
      @update:selected-media-types="emit('update:selectedMediaTypes', $event)"
      @update:selected-services="emit('update:selectedServices', $event)"
      @submit="emit('submit')"
      @back="emit('back')"
      @home="emit('home')"
      @toggle-navigation="emit('toggle-navigation')"
      @toggle-search="emit('toggle-search')"
      @settings="emit('settings')"
    />


  </header>
</template>

<style scoped>
.main-bar {
  position: sticky;
  top: 0;
  z-index: 10;
  isolation: isolate;
  display: grid;
  gap: 14px;
  padding-top: 2px;
  padding-bottom: 6px;
  background: var(--bg-transparent);
}

.main-bar::before {
  content: '';
  position: absolute;
  inset: 0 auto 0 50%;
  z-index: 0;
  width: 100vw;
  transform: translateX(-50%);
  background: var(--bg-surface);
  backdrop-filter: var(--backdrop-filter-medium);
  -webkit-backdrop-filter: var(--backdrop-filter-medium);
  pointer-events: none;
}

@media (max-width: 640px) {
  .main-bar {
    gap: 12px;
    padding-top: 2px;
  }
}
</style>
