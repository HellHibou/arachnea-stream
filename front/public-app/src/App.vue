<script setup lang="ts">
import { computed, nextTick, onMounted, shallowRef, useTemplateRef, watch } from 'vue'
import type { ComponentPublicInstance } from 'vue'
import { RouterView, useRoute, useRouter, type RouteLocationRaw } from 'vue-router'
import { type Parameters, useStorage } from '@/services/storage'
import {
  buildSearchRouteQuery,
  readSearchRouteQuery,
} from '@/router/searchQuery'
import { categoryMediaTarget, liveMediaTarget, mediaRoute } from '@/services/mediaRouting'
import type { BackgroundMediaCandidate, MediaSelectionTarget, LiveSelectionTarget } from '@/types/media'
/** Measured desktop navigation width used to reserve the content gutter. */
const sidebarWidth = shallowRef(260)
import type { HomeCategory } from '@/types/home'
import type { ChannelAttribution } from '@/types/entry'
import Background from './components/Background.vue'
import MainBar from './components/MainBar.vue'
import PersonalDataStatus from './components/errors/PersonalDataStatus.vue'
import ErrorNotificationStack from './components/errors/ErrorNotificationStack.vue'
import { useSearchFilterOptions } from '@/composables/useSearchFilterOptions'
import { useErrorNotifications } from '@/composables/useErrorNotifications'
import ParametersDialog from '@/components/parameters/ParametersDialog.vue'
import AppNavigation from '@/components/navigation/AppNavigation.vue'
import { useAppNavigation } from '@/composables/useAppNavigation'
import { resolveDefaultHomeRoute } from '@/services/defaultHome'
import { getProfileContext, isCurrentProfile } from '@/services/profileContext'

// Router instances
const route = useRoute()
const router = useRouter()
onMounted(restoreProfileRoute)

/** Template reference to the MainBar component for search input focus control. */
const mainBarRef =
  useTemplateRef<ComponentPublicInstance<{ focusSearchInput: () => void; focusNavigationButton: () => void }>>('mainBar')
const navigation = useAppNavigation({
  toolbarElement: () => mainBarRef.value?.$el as HTMLElement | null,
  restoreFocus: () => mainBarRef.value?.focusNavigationButton(),
})

/** Reactive search state extracted from the current route query parameters. */
const routeSearchState = computed(() => readSearchRouteQuery(route.query))

/** Current search query string entered by the user. */
const searchQuery = shallowRef('')

/** Media types currently selected in the search filter. */
const selectedMediaTypes = shallowRef<string[]>([])

/** Services currently selected in the search filter; an empty list searches every service. */
const selectedServices = shallowRef<string[]>([])

/** Whether the settings dialog is currently visible. */
const isParametersVisible = shallowRef(false)

/** Whether the search bar is currently visible. */
const isSearchVisible = shallowRef(false)

/** Application parameters loaded from persistent storage. */
const parameters: Parameters = useStorage().getParameters()

/** Filter options for media types and services from the search configuration. */
const { mediaTypeFilterOptions, serviceFilterOptions } = useSearchFilterOptions()

/** Session-global scraper errors rendered independently of route-level load state. */
const { notifications, dismiss: dismissErrorNotification } = useErrorNotifications()

/** Background media items collected from catalog screens for the background layer. */
const catalogBackgroundMediaItems = shallowRef<BackgroundMediaCandidate[]>([])
watch(() => route.fullPath, () => { catalogBackgroundMediaItems.value = [] }, { flush: 'sync' })

/** Channel received for the active category. */
const categoryChannel = shallowRef<ChannelAttribution | null>(null)
watch(() => route.params.categoryToken, () => { categoryChannel.value = null }, { flush: 'sync' })

/**
 * Publishes the channel for the current category route.
 * @param categoryToken Token of the category that emitted the response.
 * @param channel Channel identity returned by that category.
 */
function updateCategoryChannel(categoryToken: string, channel: ChannelAttribution | null): void {
  if (route.name === 'category' && route.params.categoryToken === categoryToken) {
    categoryChannel.value = channel
  }
}

/**
 * Indicates whether the generic back button should be visible for the current route.
 */
const showBackButton = computed(() => route.name !== 'home' && route.name !== 'sources')

/**
 * Indicates whether the app-level background layer should be rendered.
 */
const shouldShowAppBackground = computed(
  () => route.name !== 'entry-details' && route.name !== 'lives' && route.name !== 'live-details',
)

watch(
  () => [route.name, JSON.stringify(routeSearchState.value)] as const,
  () => {
    if (route.name !== 'search') {
      return
    }

    searchQuery.value = routeSearchState.value.query
    selectedMediaTypes.value = [...routeSearchState.value.mediaTypes]
    selectedServices.value = [...routeSearchState.value.services]
  },
  { immediate: true },
)

/**
 * Toggles the visibility of the settings dialog.
 */
function toggleParameters() {
  isParametersVisible.value = !isParametersVisible.value
}

/**
 * Closes the settings dialog.
 */
function closeParameters() {
  isParametersVisible.value = false
}

/**
 * Toggles the visibility of the search bar and focuses the input when shown.
 */
function toggleSearch() {
  isSearchVisible.value = !isSearchVisible.value
  if (isSearchVisible.value) {
    nextTick(() => {
      mainBarRef.value?.focusSearchInput()
    })
  }
}

/**
 * Returns the background media items that should be shown behind catalog and search screens.
 *
 * Both usage gates (`useCatalogBannersAsBackground` for images,
 * `useTrailerAsBackground` for banner videos) are applied by the emitting
 * composables, so the routed payload is forwarded as-is.
 */
const catalogScreenBackgroundMediaItems = computed(() => {
  if (route.name !== 'home' && route.name !== 'source-home' && route.name !== 'custom-home' && route.name !== 'category' && route.name !== 'search') {
    return []
  }

  return catalogBackgroundMediaItems.value
})

/**
 * Stores the current background media candidates exposed by catalog and search screens.
 *
 * @param mediaItems Background image and banner-video candidates collected from the active screen.
 */
function handleCatalogBackgroundMediaItemsUpdate(mediaItems: BackgroundMediaCandidate[]) {
  catalogBackgroundMediaItems.value = mediaItems
}

/**
 * Navigates to the requested route without awaiting the Vue Router promise in UI handlers.
 *
 * @param target Route location passed to Vue Router.
 */
function navigateTo(target: RouteLocationRaw) {
  void router.push(target)
}

/**
 * Submits the toolbar search and exposes the query and filters in the URL.
 * Legacy theme filters from the current URL are preserved for compatibility.
 */
function handleSearchSubmit() {
  navigateTo({
    name: 'search',
    query: buildSearchRouteQuery({
      query: searchQuery.value,
      mediaTypes: selectedMediaTypes.value,
      services: selectedServices.value,
      themes: routeSearchState.value.themes,
    }),
  })
}

/**
 * Opens the registered view for selected catalog or search content.
 *
 * @param item Content target selected from a rendered media card or banner.
 */
function handleSelectedItem(item: MediaSelectionTarget) {
  const destination = mediaRoute(item)
  if (destination) navigateTo(destination)
}

/**
 * Opens the route for one aggregated category.
 *
 * @param category Category selected from the home/category strip.
 */
function handleSelectedCategory(category: HomeCategory) {
  handleSelectedItem(categoryMediaTarget(category))
}

/**
 * Opens the route for one selected live stream.
 *
 * @param item Explicit catalog live target or legacy media target from the live list.
 */
function handleSelectedLive(item: MediaSelectionTarget | LiveSelectionTarget) {
  handleSelectedItem('channel' in item ? liveMediaTarget(item) : item)
}

/**
 * Navigates to the home route.
 */
async function handleGoHome() {
  navigateTo(await resolveDefaultHomeRoute())
}

/** Resolves profile-owned home routes after activation, preserving explicit destinations and later navigation. */
async function restoreProfileRoute(): Promise<void> {
  const context = getProfileContext()
  await router.isReady()
  if (!context || !isCurrentProfile(context)) return
  if (route.name === 'custom-home' || route.name === 'legacy-custom-home') {
    await router.replace({ path: route.fullPath, force: true })
    return
  }
  if (route.name !== 'home') return
  const initialPath = route.fullPath
  const target = await resolveDefaultHomeRoute()
  if (!isCurrentProfile(context) || route.fullPath !== initialPath) return
  if (typeof target === 'object' && 'name' in target && target.name !== 'home') {
    await router.replace({ ...target, query: route.query, hash: route.hash })
  }
}

/**
 * Uses browser history when Vue Router knows a previous location, otherwise returns home.
 */
function handleBackNavigation() {
  if (typeof window.history.state?.back === 'string') {
    router.back()
    return
  }

  handleGoHome()
}
</script>

<template>
  <div class="app-shell" :class="{ 'app-shell--sidebar': !navigation.isMobile.value && navigation.isVisible.value }"
    :style="{ '--app-toolbar-height': `${navigation.toolbarHeight.value}px`, '--app-sidebar-width': `${sidebarWidth}px` }">
    <Background
      v-if="shouldShowAppBackground"
      :is-animated="parameters.isBackgroundAnimated.value"
      :media-items="catalogScreenBackgroundMediaItems"
      :image-fit="parameters.backgroundImageFit.value"
    />

    <MainBar
      ref="mainBar"
      v-model="searchQuery"
      :category-channel="categoryChannel"
      :media-type-options="mediaTypeFilterOptions"
      :selected-media-types="selectedMediaTypes"
      :service-options="serviceFilterOptions"
      :selected-services="selectedServices"
      :show-back-button="showBackButton"
      :show-navigation-button="!navigation.isFullscreen.value"
      :is-navigation-open="navigation.isVisible.value"
      :is-search-visible="isSearchVisible"
      @submit="handleSearchSubmit"
      @update:selected-media-types="selectedMediaTypes = $event"
      @update:selected-services="selectedServices = $event"
      @back="handleBackNavigation"
      @home="handleGoHome"
      @toggle-navigation="closeParameters(); isSearchVisible = false; navigation.toggle()"
      @toggle-search="toggleSearch"
      @settings="navigation.close(); toggleParameters()"
    />

    <AppNavigation :mobile="navigation.isMobile.value" :open="navigation.isOpen.value" :hidden="navigation.isFullscreen.value || (!navigation.isMobile.value && !navigation.isVisible.value)"
      @update:width="sidebarWidth = $event"
      @close="navigation.close()" />
    <ParametersDialog v-model:open="isParametersVisible" />
    <main class="app-content">
      <RouterView v-slot="{ Component }">
        <component
          :is="Component"
          @select-item="handleSelectedItem"
          @select-category="handleSelectedCategory"
          @select-live="handleSelectedLive"
          @update:background-media-items="handleCatalogBackgroundMediaItemsUpdate"
          @update:category-channel="updateCategoryChannel"
        />
      </RouterView>
    </main>

    <PersonalDataStatus />
    <ErrorNotificationStack
      :notifications="notifications"
      @dismiss="dismissErrorNotification"
    />
  </div>
</template>

<style scoped>
.app-shell {
  --app-sidebar-width: 260px;
  min-height: 100vh;
  min-height: 100dvh;
  padding: 0 16px 32px;
  background: var(--bg-transparent);
}

.app-shell--sidebar .app-content {
  margin-left: var(--app-sidebar-width);
}

.app-content {
  position: relative;
  z-index: 1;
  display: grid;
  min-width: 0;
  min-height: 0;
}

.app-content :deep(.media-search) {
  min-height: calc(100vh - 124px);
  min-height: calc(100dvh - 124px);
}

@media (max-width: 640px) {
  .app-shell {
    padding: 0 10px 24px;
  }

  .app-content :deep(.media-search) {
    min-height: calc(100vh - 110px);
    min-height: calc(100dvh - 110px);
  }
}

@media (min-width: 1001px) and (max-width: 1280px) {
  .app-shell {
    --app-sidebar-width: 220px;
  }
}
</style>
