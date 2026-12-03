import { ref, watch, type Ref } from 'vue'

import { getStoreItem, setStoreItem } from './persistence'
import { sanitizeBoolean, sanitizeQuality } from './sanitizers'

/** Parameter keys persisted on this device instead of the profile document. */
export const LOCAL_PLAYBACK_PARAMETER_KEYS = [
  'isEpisodeAutoplayEnabled',
  'videoPlayer.allowBrowserSubtitleTranslation',
  'videoPlayer.autoskip.previously',
  'videoPlayer.autoskip.intro',
  'videoPlayer.autoskip.coming_next',
  'videoPlayer.autoskip.outro',
  'videoPlayer.autoskip.ads',
] as const

/** localStorage key holding the device quality choice. */
const QUALITY_STORAGE_KEY = 'videoPlayer.preferences.quality'

const localParameterKeySet = new Set<string>(LOCAL_PLAYBACK_PARAMETER_KEYS)

/**
 * Indicates whether one parameter is stored on the device instead of the profile.
 *
 * @param key Parameter key to check.
 * @returns True for device-local autoplay, browser subtitle translation and autoskip parameters.
 */
export function isLocalPlaybackParameter(key: string): boolean {
  return localParameterKeySet.has(key)
}

/**
 * Creates a boolean ref hydrated from localStorage and written back on every change.
 *
 * @param key Storage key, without the shared prefix.
 * @param fallback Value used when no valid stored value exists.
 * @returns Reactive device-local boolean preference.
 */
export function createLocalBooleanRef(key: string, fallback: boolean): Ref<boolean> {
  const value = ref(sanitizeBoolean(getStoreItem<unknown>(key, null), fallback))
  watch(value, (next) => setStoreItem(key, next))
  return value
}

/**
 * Creates a quality ref hydrated from localStorage and written back on every change.
 *
 * @returns Reactive device-local quality preference, or `null` for automatic quality.
 */
export function createLocalQualityRef(): Ref<string | null> {
  const value = ref(sanitizeQuality(getStoreItem<unknown>(QUALITY_STORAGE_KEY, null)))
  watch(value, (next) => setStoreItem(QUALITY_STORAGE_KEY, next))
  return value
}
