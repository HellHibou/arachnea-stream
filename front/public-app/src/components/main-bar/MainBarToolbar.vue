<script setup lang="ts">
import { resolvedCustomHome } from '@/services/customHomeRoute'
import { useRoute, useRouter } from 'vue-router'
import { computed, shallowRef } from 'vue'
import { useServiceMetadata } from '@/composables/useServiceMetadata'
import { useCustomHomeDefinition } from '@/composables/home/useCustomHomeDefinition'
import { useStorage } from '@/services/storage'

import type { SearchFilterOption } from '@/services/rustify'
import type { ChannelAttribution } from '@/types/entry'
import { useI18n } from '@/i18n'
import { decodeCategoryRoutePayload } from '@/router/routePayloads'

import SearchBar from '../SearchBar.vue'
import ProfileMenu from '../profiles/ProfileMenu.vue'
import { APP_TITLE } from '../../constants'


/**
 * Props accepted by the main toolbar row rendered above the current screen.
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
   */
  mediaTypeOptions: SearchFilterOption[]
  /**
   * Controlled selected media type labels.
   */
  selectedMediaTypes: string[]
  /**
   * Available service filter labels.
   */
  serviceOptions: SearchFilterOption[]
  /**
   * Controlled selected service values; an empty list searches every service.
   */
  selectedServices: string[]
}

/** Component props with applied defaults. */
const props = withDefaults(defineProps<Props>(), {
  categoryChannel: null,
  showBackButton: false,
  showNavigationButton: false,
  isNavigationOpen: false,
  isSearchVisible: false,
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
  /** Emitted when the mobile drawer toggle is clicked. */
  'toggle-navigation': []
  /** Emitted when the search toggle is clicked. */
  'toggle-search': []
  /** Emitted when settings are requested from the profile menu. */
  settings: []
}>()

/** Internationalization utilities. */
const { t } = useI18n()

/** Vue Router instance used to resolve the main home link. */
const router = useRouter()
const route = useRoute()
const metadata = useServiceMetadata()
const activeService = computed(() => route.name === 'source-home' ? metadata.getService(String(route.params.sourceId)) : undefined)
const resolvedHome = computed(() => resolvedCustomHome(route.meta))
const customHome = useCustomHomeDefinition(() => resolvedHome.value?.id ?? '', () => resolvedHome.value)

/**
 * Extracts a string route parameter from a potentially array-valued parameter.
 *
 * @param value Route parameter value.
 * @returns The first string value, or an empty string when unavailable.
 */
function readRouteParam(value: string | string[] | undefined): string {
  return Array.isArray(value) ? value[0] ?? '' : value ?? ''
}

/** Category payload decoded from the active category route, or null on other screens. */
const activeCategory = computed(() => {
  const token = route.name === 'category' ? readRouteParam(route.params.categoryToken) : ''
  const payload = token ? decodeCategoryRoutePayload(token) : null

  return payload?.label ? payload : null
})

/** Single source id shared by the active category, used to resolve its display metadata. */
const activeCategorySourceId = computed(() => {
  const sourceIds = new Set(
    (activeCategory.value?.sources ?? [])
      .map((source) => source.name?.trim())
      .filter((name): name is string => Boolean(name)),
  )

  return sourceIds.size === 1 ? [...sourceIds][0]! : null
})

/** Display metadata of the service owning the active category, or null when unknown. */
const activeCategoryService = computed(() => metadata.getService(activeCategorySourceId.value))

/** Channel logo URL that failed to load, hidden until another URL replaces it. */
const failedCategoryLogoUrl = shallowRef<string | null>(null)

/** Identity shown before the category label: channel attribution wins over service metadata. */
const activeCategoryIdentity = computed(() => {
  const channel = props.categoryChannel
  if (channel) {
    return {
      label: channel.name,
      logo: failedCategoryLogoUrl.value === channel.logo ? null : channel.logo,
    }
  }

  const service = activeCategoryService.value
  return service ? { label: service.title, logo: service.logo } : null
})

/**
 * Hides a channel logo that cannot be loaded, keeping its name visible.
 *
 * @param event Error event emitted by the toolbar channel logo image.
 */
function handleCategoryLogoError(event: Event): void {
  failedCategoryLogoUrl.value = (event.target as HTMLImageElement).currentSrc
}

/** Browser href for the home route. */
const homeHref = computed(() => {
  return router.resolve({ name: 'home' }).href
})
</script>

<template>
  <div class="main-bar__row">
    <div class="main-bar__leading">
      <button v-if="showNavigationButton" id="app-navigation-toggle" class="main-bar__home-button" type="button"
        aria-controls="app-navigation" :aria-expanded="isNavigationOpen" :aria-label="t('navigation.open')"
        @click="emit('toggle-navigation')"><v-icon icon="mdi-menu" aria-hidden="true" /></button>
      <button
        class="main-bar__back-button"
        :class="{ 'main-bar__back-button--hidden': !showBackButton }"
        type="button"
        :tabindex="showBackButton ? 0 : -1"
        :aria-hidden="!showBackButton"
        :aria-label="t('toolbar.back')"
        @click="emit('back')"
      >
        <v-icon icon="$NavigateBefore" size="22" aria-hidden="true" />
      </button>

      <a :href="homeHref" :aria-label="t('toolbar.home')" class="main-bar__brand-link" @click.prevent="emit('home')">
        <img src="/logo.png" alt="" class="logo" />
        <span class="main-bar__brand">
          {{APP_TITLE}}
        </span>
      </a>
      <span v-if="activeService" class="main-bar__service">
        <span class="main-bar__brand" aria-hidden="true">-</span>
        <img v-if="activeService.logo" :src="activeService.logo" alt="" class="main-bar__service-logo" />
        <span class="main-bar__brand">{{ activeService.title }}</span>
      </span>
      <span v-else-if="activeCategory" class="main-bar__service">
        <template v-if="activeCategoryIdentity">
          <span class="main-bar__brand" aria-hidden="true">-</span>
          <img
            v-if="activeCategoryIdentity.logo"
            :src="activeCategoryIdentity.logo"
            alt=""
            class="main-bar__service-logo"
            @error="handleCategoryLogoError"
          />
          <span class="main-bar__brand">{{ activeCategoryIdentity.label }}</span>
        </template>
        <span class="main-bar__brand" aria-hidden="true">-</span>
        <span class="main-bar__brand">{{ activeCategory.label }}</span>
        <span id="main-bar-category-action" class="main-bar__category-action"></span>
      </span>
      <span v-else-if="customHome.definition.value" class="main-bar__service">
        <span class="main-bar__brand" aria-hidden="true">-</span>
        <v-icon icon="mdi-home-outline" size="32" aria-hidden="true" />
        <span class="main-bar__brand">{{ customHome.definition.value.name }}</span>
      </span>
    </div>

    <div class="main-bar__search-group">
      <SearchBar
        v-show="isSearchVisible"
        class="main-bar__search"
        :model-value="modelValue"
        :media-type-options="mediaTypeOptions"
        :selected-media-types="selectedMediaTypes"
        :service-options="serviceOptions"
        :selected-services="selectedServices"
        :button-label="t('search.button')"
        :placeholder="t('search.placeholder')"
        @update:model-value="emit('update:modelValue', $event)"
        @update:selected-media-types="emit('update:selectedMediaTypes', $event)"
        @update:selected-services="emit('update:selectedServices', $event)"
        @submit="emit('submit')"
      />
    </div>

    <div class="main-bar__actions">
      <button
        class="main-bar__search-toggle-button"
        type="button"
        :aria-expanded="isSearchVisible"
        :aria-label="isSearchVisible ? t('toolbar.hideSearch') : t('toolbar.showSearch')"
        @click="emit('toggle-search')"
      >
        <v-icon icon="$Search" size="22" aria-hidden="true" />
      </button>

      <ProfileMenu @settings="emit('settings')" />

    </div>
  </div>
</template>

<style scoped>
.main-bar__service {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
}

.main-bar__service-logo {
  height: 32px;
  width: auto;
  object-fit: contain;
  flex-shrink: 0;
}

.main-bar__category-action {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

.main-bar__category-action:empty {
  display: none;
}
.logo  {
  width: 32px;
  height: 32px;
  position: relative;
  top: 2px;
}
.main-bar__row {
  position: relative;
  z-index: 2;
  display: grid;
  align-items: center;
  grid-template-columns: minmax(0, auto) minmax(0, 1fr) auto;
  gap: 16px;
}

.main-bar__leading {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.main-bar__brand-link {
  display: inline-flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  color: var(--text-primary);
  text-decoration: none;
}

.main-bar__brand-link:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.main-bar__search-group {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.main-bar__search {
  min-width: 0;
  flex: 1 1 auto;
}

.main-bar__actions {
  display: flex;
  align-items: center;
  justify-content: end;
  gap: 12px;
}

.main-bar__brand {
  min-width: 0;
  justify-self: center;
  color: var(--text-primary);
  font-size: 1.5rem;
  font-weight: 800;
  letter-spacing: 0.02em;
  line-height: 1.25;
  text-align: center;
  text-shadow: var(--text-shadow-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.main-bar__back-button,
.main-bar__home-button,
.main-bar__lives-button,
.main-bar__parameters-button,
.main-bar__search-toggle-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 52px;
  min-height: var(--control-height);
  padding: 0;
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
  font-size: 0.96rem;
  font-weight: 700;
  cursor: pointer;
  text-decoration: none;
  box-shadow:
    var(--shadow-heavy),
    var(--inset-light);
  transition:
    transform var(--duration-fast) ease,
    border-color var(--duration-fast) ease,
    background-color var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease;
}

.main-bar__back-button--hidden {
  visibility: hidden;
  pointer-events: none;
}

.main-bar__back-button:hover,
.main-bar__home-button:hover,
.main-bar__lives-button:hover,
.main-bar__parameters-button:hover,
.main-bar__search-toggle-button:hover {
  transform: translateY(-1px);
  border-color: var(--color-primary);
  background: var(--bg-surface);
}

.main-bar__back-button:focus-visible,
.main-bar__home-button:focus-visible,
.main-bar__lives-button:focus-visible,
.main-bar__parameters-button:focus-visible,
.main-bar__search-toggle-button:focus-visible {
  outline: var(--common-focus-ring);
  outline-offset: 2px;
}

.main-bar__search-toggle-button[aria-expanded='true'],
.main-bar__parameters-button[aria-expanded='true'] {
  border-color: var(--color-primary);
  background: var(--bg-surface);
  box-shadow:
    var(--shadow-heavy),
    0 0 0 1px var(--color-primary);
}

@media (max-width: 1080px) {
  .main-bar__row {
    grid-template-columns: minmax(0, auto) minmax(0, 1fr) auto;
    grid-template-rows: auto auto;
    gap: 0 16px;
  }

  .main-bar__search-group {
    grid-column: 1 / -1;
    grid-row: 2;
    min-width: 0;
  }
}

@media (max-width: 820px) {
  .main-bar__row {
    grid-template-columns: auto auto;
    grid-template-rows: auto auto;
    align-items: start;
  }

  .main-bar__leading {
    grid-column: 1;
    grid-row: 1;
    grid-template-columns: 48px 48px minmax(0, auto);
  }

  .main-bar__search-group {
    grid-column: 1 / -1;
    grid-row: 2;
    min-width: 0;
  }

  .main-bar__actions {
    grid-column: 2;
    grid-row: 1;
  }
}

@media (max-width: 640px) {
  .main-bar__row {
    grid-template-columns: auto auto;
    grid-template-rows: auto auto;
  }

  .main-bar__back-button,
  .main-bar__home-button,
  .main-bar__lives-button,
  .main-bar__parameters-button,
  .main-bar__search-toggle-button {
    min-height: var(--control-height);
  }

  .main-bar__leading {
    grid-column: 1;
    grid-row: 1;
    grid-template-columns: 48px 48px minmax(0, auto);
  }

  .main-bar__search-group {
    gap: 10px;
    grid-column: 1 / -1;
    grid-row: 2;
  }

  .main-bar__actions {
    grid-column: 2;
    grid-row: 1;
    justify-self: end;
  }

  .main-bar__back-button,
  .main-bar__home-button,
  .main-bar__lives-button,
  .main-bar__search-toggle-button {
    min-width: 48px;
  }

  .main-bar__search-group,
  .main-bar__actions {
    grid-column: 1 / -1;
  }

}
</style>
