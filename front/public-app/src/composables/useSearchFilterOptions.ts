import { computed } from 'vue'

import { useI18n } from '@/i18n'
import { mediaTypeValues, type SearchFilterOption } from '@/services/rustify'
import { useServiceMetadata } from './useServiceMetadata'

/**
 * Builds localized search filter options from static media types and service metadata.
 *
 * @returns Object containing all filter options for search: allFilterOption, mediaTypeFilterOptions, serviceFilterOptions.
 */
export function useSearchFilterOptions() {
  const { services } = useServiceMetadata()
  const { resolvedLanguage, t } = useI18n()

  const allFilterOption = computed<SearchFilterOption>(() => ({
    value: '',
    label: t('filters.all'),
  }))

  const mediaTypeFilterOptions = computed<SearchFilterOption[]>(() => [
    allFilterOption.value,
    ...mediaTypeValues
      .map((value) => ({
        value,
        label: t(`mediaTypes.${value}`),
      }))
      .sort((left, right) => left.label.localeCompare(right.label, resolvedLanguage.value)),
  ])

  const serviceFilterOptions = computed<SearchFilterOption[]>(() => [
    ...services.value
      .filter((service) => service.supportedQueries.includes('search'))
      .map((service) => ({
        value: service.id,
        label: service.title,
      }))
      .sort((left, right) => left.label.localeCompare(right.label, resolvedLanguage.value)),
  ])

  return {
    allFilterOption,
    mediaTypeFilterOptions,
    serviceFilterOptions,
  }
}
