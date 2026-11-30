<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ThumbnailImageFit, ThumbnailOrientation } from '@/types/media'
import { useI18n } from '@/i18n'
import { formatPriceAccess } from '@/services/priceAccess'
import { getLanguageFlag } from '@/services/languages'

/**
 * Props accepted by the shared media poster component.
 */
interface Props {
  /** Shows two decorative thumbnail layers behind category artwork. @default false */
  isCategory?: boolean
  /**
   * Stable title used as the accessible image label.
   */
  displayTitle: string
  /**
   * Portrait poster image displayed inside the card.
   */
  imagePosterUrl: string | null
  /**
   * Landscape poster image displayed inside the card.
   */
  imageLandscapeUrl: string | null
  /**
   * Generic image used when no oriented poster is available.
   */
  imageUrl: string | null
  /**
   * Thumbnail orientation applied to the poster frame.
   */
  thumbnailOrientation: ThumbnailOrientation
  /**
   * Poster fit mode applied to the foreground image.
   */
  thumbnailImageFit: ThumbnailImageFit
  /**
   * Indicates whether the poster image loaded successfully.
   */
  imageAvailable: boolean
  /**
   * Optional badge rendered on the poster.
   */
  mediaTypeLabel?: string | null
  /**
   * Optional audio badge rendered on the poster.
   */
  audioLabel?: string | null
  /**
   * Optional duration badge rendered on the poster.
   */
  durationLabel?: string | null
  /**
   * Optional rating badge rendered on the poster.
   */
  formattedRating?: string | null
  /**
   * CSS class applied to the rating badge.
   */
  ratingClass?: string
  /** Normalized paid-access indicator rendered on the poster. */
  price?: string | null
  /**
   * Controls whether overlay badges should be displayed.
   * @default true
   */
  showBadges?: boolean
  /**
   * Display title for the backend service attached to this item.
   */
  serviceTitle?: string | null
  /**
   * Logo URL for the backend service attached to this item.
   */
  serviceLogo?: string | null
}

/** Component props with applied defaults. */
const props = withDefaults(defineProps<Props>(), {
  isCategory: false,
  mediaTypeLabel: null,
  audioLabel: null,
  durationLabel: null,
  formattedRating: null,
  ratingClass: '',
  price: null,
  showBadges: true,
  serviceTitle: null,
  serviceLogo: null,
})

/** Internationalization utilities. */
const { resolvedLanguage, t } = useI18n()

/**
 * Selects the appropriate image source based on orientation preference
 * with fallback to the alternate orientation image if needed.
 */
const imageSource = computed(() => {
  if (props.thumbnailOrientation === 'landscape') {
    return props.imageLandscapeUrl ?? props.imagePosterUrl ?? props.imageUrl
  } else {
    return props.imagePosterUrl ?? props.imageLandscapeUrl ?? props.imageUrl
  }
})

/** Artwork already loaded by the lazy foreground image. */
const loadedImageSource = ref<string | null>(null)

/** Reuses loaded artwork without making decorative layers fetch images eagerly. */
const categoryStackStyle = computed(() =>
  props.isCategory && imageSource.value && props.imageAvailable && loadedImageSource.value === imageSource.value
    ? { '--media-card-stack-image': `url(${JSON.stringify(imageSource.value)})` }
    : undefined,
)

/**
 * Enables decorative artwork after the foreground has loaded.
 * @param event Load event emitted by the foreground image.
 */
function handleImageLoad(event: Event): void {
  loadedImageSource.value = (event.currentTarget as HTMLImageElement).getAttribute('src')
}

/** Display label for a paid-access badge, when the item needs one. */
const priceLabel = computed(() =>
  formatPriceAccess(props.price, resolvedLanguage.value, t),
)

/** Audio badge shown on the poster: a language flag, the localized original-version abbreviation, or the raw code. */
const audioBadge = computed(() => {
  const label = props.audioLabel
  if (!label) return null
  if (label === 'original') return t('settings.playerTracks.originalAbbreviation')
  return getLanguageFlag(label) ?? label
})

defineEmits<{
  /** Emitted when the poster image fails to load. */
  imageError: []
  /** Emitted when the service logo fails to load. */
  serviceLogoError: []
}>()
</script>

<template>
  <div
    class="media-card__poster-stack"
    :class="{ 'media-card__poster-stack--category': isCategory }"
    :style="categoryStackStyle"
  >
    <div
      class="media-card__poster"
      :class="[
        `media-card__poster--${thumbnailOrientation}`,
        `media-card__poster--fit-${thumbnailImageFit}`,
      ]"
    >
      <!-- Reuse the poster as a decorative blurred backdrop when contain mode would otherwise expose empty edges. -->
      <img
        v-if="thumbnailImageFit === 'contain' && imageSource && imageAvailable"
        class="media-card__image media-card__image--backdrop"
        :src="imageSource"
        loading="lazy"
        alt=""
        aria-hidden="true"
      />

      <img
        v-if="imageSource && imageAvailable"
        class="media-card__image media-card__image--foreground"
        :src="imageSource"
        loading="lazy"
        :alt="displayTitle"
        @load="handleImageLoad"
        @error="$emit('imageError')"
      />
      <!-- Keep the visual fallback hidden from assistive tech because the card title already provides the accessible name. -->
      <div v-else class="media-card__fallback" aria-hidden="true">
        <span>{{ displayTitle }}</span>
      </div>

      <div
        v-if="serviceLogo || (showBadges && audioBadge)"
        class="media-card__top-right-badges"
        :class="{ 'media-card__top-right-badges--combined': serviceLogo && showBadges && audioBadge }"
      >
        <span v-if="showBadges && audioBadge" class="media-card__audio" :title="audioLabel ?? undefined">
          {{ audioBadge }}
        </span>

        <span
          v-if="serviceLogo"
          class="media-card__preview-source-logo"
          :title="serviceTitle ?? undefined"
        >
          <img
            class="media-card__preview-source-logo-image"
            :src="serviceLogo"
            :alt="serviceTitle ? `${serviceTitle} logo` : ''"
            @error="$emit('serviceLogoError')"
          />
        </span>
      </div>

      <template v-if="showBadges">
        <div v-if="priceLabel || mediaTypeLabel" class="media-card__top-left-badges">
          <span
            v-if="priceLabel"
            class="media-card__premium-crown"
            :title="priceLabel ?? undefined"
            :aria-label="priceLabel ?? undefined"
          >
            <v-icon icon="mdi-crown" size="18" aria-hidden="true" />
          </span>

          <span v-if="mediaTypeLabel" class="media-card__media-type">
            {{ mediaTypeLabel }}
          </span>
        </div>

        <span v-if="durationLabel" class="media-card__duration">
          {{ durationLabel }}
        </span>

        <span
          v-if="formattedRating != null"
          class="media-card__rating"
          :class="ratingClass"
        >
          {{ formattedRating }}
        </span>
      </template>
    </div>
  </div>
</template>

<style scoped>
.media-card__poster-stack--category {
  position: relative;
  isolation: isolate;
  padding: 12px 12px 0 0;
}

.media-card__poster-stack--category::before,
.media-card__poster-stack--category::after {
  position: absolute;
  content: '';
  border: 1px solid var(--border-color-primary);
  border-radius: var(--radius);
  background-color: var(--bg-surface-strong);
  background-image:
    linear-gradient(rgba(12, 16, 24, 0.35), rgba(12, 16, 24, 0.35)),
    var(--media-card-stack-image, none);
  background-position: center;
  background-size: cover;
  box-shadow: 0 2px 5px var(--shadow-color);
  pointer-events: none;
}

.media-card__poster-stack--category::before {
  inset: 0 0 12px 12px;
  z-index: 0;
  filter: brightness(0.65);
}

.media-card__poster-stack--category::after {
  inset: 6px;
  z-index: 1;
  filter: brightness(0.85);
}

.media-card__poster-stack--category > .media-card__poster {
  z-index: 2;
  border-radius: var(--radius);
  box-shadow: 0 2px 6px var(--shadow-color);
}

.media-card__poster {
  position: relative;
  aspect-ratio: 0.72;
  isolation: isolate;
  overflow: hidden;
  background: linear-gradient(160deg, rgba(58, 91, 126, 0.75), rgba(36, 39, 48, 0.95));
}

.media-card__poster--landscape {
  aspect-ratio: 16 / 9;
}

.media-card__image {
  width: 100%;
  height: 100%;
  display: block;
  object-fit: cover;
  object-position: center;
}

.media-card__image--backdrop {
  position: absolute;
  inset: 0;
  z-index: 0;
  filter: var(--filter-media-card-backdrop);
}

.media-card__image--foreground {
  position: relative;
  z-index: 1;
}

.media-card__poster--fit-contain .media-card__image--foreground {
  object-fit: contain;
  background: var(--bg-surface);
}

.media-card__fallback {
  display: grid;
  place-items: center;
  width: 100%;
  height: 100%;
  padding-left: 18px;
  padding-right: 18px;
  background:
    radial-gradient(circle at top, var(--color-primary), transparent 36%),
    linear-gradient(180deg, rgba(24, 28, 38, 0.92), rgba(17, 20, 27, 0.98));
  color: var(--text-primary);
  text-align: center;
  font-size: 1.2rem;
  font-weight: 700;
  text-overflow: ellipsis;
}

.media-card__preview-source-logo {
  display: inline-flex;
  height: 26px;
  padding: 4px 4px 4px 8px;
  align-items: center;
  justify-content: center;
  flex: 0 0 auto;
  overflow: visible;
  background: var(--bg-surface);
  border-radius:  0 0 0 14px;
  backdrop-filter: var(--backdrop-filter-soft);
}

.media-card__preview-source-logo-image {
  display: block;
  height: 100%;
  max-width: none;
  object-fit: contain;
}

.media-card__top-right-badges {
  position: absolute;
  top: 0;
  right: 0;
  z-index: 3;
  display: flex;
  align-items: flex-start;
  justify-content: flex-end;
  max-width: 100%;
}

.media-card__top-left-badges {
  position: absolute;
  top: 0;
  left: 0;
  z-index: 3;
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  max-width: 100%;
}

.media-card__top-right-badges .media-card__audio,
.media-card__top-right-badges .media-card__preview-source-logo {
  position: static;
}

.media-card__top-right-badges--combined .media-card__preview-source-logo {
  border-radius: 0;
}

.media-card__media-type,
.media-card__audio,
.media-card__duration,
.media-card__rating {
  position: absolute;
  z-index: 3;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 26px;
  padding: 0 10px;
  padding-right: 12px;
  color: var(--text-primary);
  font-size: 0.85rem;
  font-weight: 700;
  letter-spacing: 0.01em;
  backdrop-filter: var(--backdrop-filter-soft);
}

.media-card__media-type {
  position: static;
  border-radius: 0 0 14px 0;
  background: var(--bg-surface);
}

.media-card__premium-crown {
  display: inline-flex;
  min-width: 34px;
  min-height: 26px;
  padding: 0 8px;
  align-items: center;
  justify-content: center;
  color: var(--color-premium-crown);
  background: var(--bg-surface);
  border-radius: 0 0 14px;
  backdrop-filter: var(--backdrop-filter-soft);
}

.media-card__audio {
  top: 0;
  right: 0;
  border-radius: 0 0 0 14px;
  background: var(--bg-surface);
}

.media-card__duration {
  right: 0;
  bottom: 0;
  border-radius: 14px 0 0 14px;
  background: var(--bg-surface);
}

.media-card__rating {
  bottom: 0;
  left: 0;
  padding-left: 5px;
  border-radius: 0 14px 14px 0;
}

.media-card__rating--good {
  background: var(--bg-rating-good);
}

.media-card__rating--average {
  background: var(--bg-rating-average);
}

.media-card__rating--low {
  background: var(--bg-rating-low);
}
</style>
