import type {
  EntryPlayerServerLanguage,
  EntryPlayerServerStatus,
} from '@/composables/entry-details/entryVideoPlayer'
import { t } from '@/i18n'

/** Placeholder used when a server declares no language for a column. */
export const NO_SERVER_LANGUAGE = '—'

/** Emoji shown in the status column of one server row. */
const serverStatusEmojis: Record<EntryPlayerServerStatus, string> = {
  untested: '',
  ok: '✅',
  error: '❌',
  warning: '⚠️',
}

/**
 * Formats the status emoji of one server row.
 *
 * @param status Last known result of opening the server.
 * @returns Green check for a working server, red cross for a failed one, warning sign for an
 * embed-only server, empty when untested.
 */
export function formatServerStatus(status: EntryPlayerServerStatus): string {
  return serverStatusEmojis[status]
}

/** Locale keys describing each displayed server status. */
const serverStatusTooltipKeys: Record<EntryPlayerServerStatus, string | null> = {
  untested: null,
  ok: 'player.serverMenu.statusOk',
  error: 'player.serverMenu.statusError',
  warning: 'player.serverMenu.statusWarning',
}

/**
 * Returns the localized tooltip of one server status emoji.
 *
 * @param status Status displayed in the picker.
 * @returns Localized label, or undefined when no emoji is shown.
 */
export function serverStatusTooltip(status: EntryPlayerServerStatus): string | undefined {
  const key = serverStatusTooltipKeys[status]
  return key ? t(key) : undefined
}

/**
 * Formats one compact flag/code language value shown in a server picker.
 *
 * @param language Language metadata prepared by the entry player selection.
 * @returns Flag followed by the two-letter code, or the code alone.
 */
export function formatServerLanguageValue(language: EntryPlayerServerLanguage): string {
  return language.flag ? `${language.flag} ${language.code}` : language.code
}
