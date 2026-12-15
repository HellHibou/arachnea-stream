<script setup lang="ts">
import { toRef, useTemplateRef } from 'vue'
import type { EntryDetails } from '@/types/entry'
import { useI18n } from '@/i18n'
import { useEntryRecommendationsRail } from '@/composables/entry-details/useEntryRecommendationsRail'
import MediaCardCollection from '../MediaCardCollection.vue'

/** One independently observed and paginated recommendation section. */
const props = defineProps<{
  /** Backend source owning the recommendations. */
  source: string
  /** Entry details carrying this section's recommendations. */
  details: EntryDetails
}>()
const { t } = useI18n()
const rail = useTemplateRef<{ $el: HTMLElement }>('rail')
const {
  recommendationItems, isRecommendationsLoading, isRecommendationsLoadingMore,
  recommendationsErrorMessage, hasMoreRecommendations, showRecommendations,
  handleLoadMoreRecommendations, handleRecommendationSelect,
} = useEntryRecommendationsRail({
  source: toRef(props, 'source'),
  details: toRef(props, 'details'),
  rail,
})
</script>

<template>
  <MediaCardCollection
    v-if="showRecommendations"
    ref="rail"
    :items="recommendationItems"
    :label="details.recommendations?.label ?? t('entry.recommendations')"
    mode="single-row"
    thumbnail-orientation="landscape"
    thumbnail-image-fit="cover"
    :is-loading-more="isRecommendationsLoading || isRecommendationsLoadingMore"
    :have-more="hasMoreRecommendations"
    :load-more-error-message="recommendationsErrorMessage"
    :initial-loading-message="t('entry.loadingRecommendationsMessage')"
    :on-load-more="handleLoadMoreRecommendations"
    :show-service-logo="true"
    @select="handleRecommendationSelect"
  />
</template>
