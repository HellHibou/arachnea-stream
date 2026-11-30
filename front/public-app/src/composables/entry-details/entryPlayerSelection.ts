import { computed, shallowRef, watch } from 'vue'
import { t } from '@/i18n'
import {
  formatLanguageLabel,
  getBaseLanguageCode,
  getLanguage,
  getLanguageFlag,
  normalizeLanguageCode,
} from '@/services/languages'
import { useStorage } from '@/services/storage'
import type { EntryPlayer } from '@/types/entry'
import type {
  EntryPlayerLanguageOption,
  EntryPlayerServerLanguage,
  EntryPlayerServerOption,
  EntryPlayerServerStatus,
  EntryPlayerSubtitleOption,
  UseEntryVideoPlayerOptions,
} from './entryPlayerTypes'

/** Sentinel value used for players without a language code. */
const unknownLanguageKey = '__unknown__'
/** Sentinel value used by the subtitle selector for players without embedded subtitles. */
const noSubtitlesKey = '__none__'
/** Neutral globe flag used for the original version, which has no country flag. */
const originalVersionFlag = '🌐'

/** Preference snapshot used to rank players until the next entry or episode load. */
interface PlayerPreferenceRanking {
  /** Audio codes in profile order, most preferred first. */
  audio: string[]
  /** Subtitle codes in priority order, most preferred first. */
  subtitles: string[]
}

/**
 * Normalizes a backend language value into a stable comparison key.
 *
 * @param value Raw language code returned by the backend.
 * @returns Lowercase code, or `null` when the value is blank or malformed.
 */
function normalizeLanguageKey(value: string | null | undefined): string | null {
  const normalized = normalizeLanguageCode(value)
  if (normalized) {
    return normalized
  }

  return value?.trim().toLocaleLowerCase() || null
}

/**
 * Returns a stable grouping key for one player audio language.
 *
 * @param player Player rendered by the current built-in player context.
 * @returns Stable language key used by the audio selector.
 */
function getPlayerLanguageKey(player: EntryPlayer): string {
  return normalizeLanguageKey(player.lang) || unknownLanguageKey
}

/**
 * Formats one language code for display using the shared language catalog.
 *
 * @param code Language code, or `original` for the original version.
 * @returns Localized or human-readable language label.
 */
function formatLanguageCodeLabel(code: string | null): string {
  if (!code) {
    return t('player.undefined')
  }

  const normalized = normalizeLanguageKey(code) ?? code.trim().toLocaleLowerCase()
  if (normalized === 'original') {
    return `${originalVersionFlag} ${t('settings.playerTracks.original')}`
  }

  const language = getLanguage(normalized) ?? getLanguage(getBaseLanguageCode(normalized))
  if (!language) {
    return normalized.toLocaleUpperCase()
  }
  if (normalized === language.code) {
    return formatLanguageLabel(language.code)
  }

  const subtags = normalized.split('-').slice(1).join('-')
  return subtags ? `${formatLanguageLabel(language.code)} (${subtags})` : formatLanguageLabel(language.code)
}

/**
 * Formats one selection key as the compact flag/code value of the in-player server picker.
 *
 * @param key Normalized audio or embedded-subtitle key of one server.
 * @returns Flag emoji and uppercase two-letter code, or an em dash when unknown.
 */
function formatServerLanguage(key: string): EntryPlayerServerLanguage {
  if (key === 'original') {
    return { flag: originalVersionFlag, code: t('settings.playerTracks.originalAbbreviation') }
  }

  const base = getBaseLanguageCode(normalizeLanguageCode(key))
  if (!base) {
    return { flag: null, code: '—' }
  }

  return { flag: getLanguageFlag(base), code: base.toLocaleUpperCase() }
}

/**
 * Builds sorted rows for the in-player server picker from a set of players.
 *
 * @param players Players available for one entry, episode or live selection.
 * @param getStatus Reader for the last known result of opening one server.
 * @returns Rows ordered by audio language, embedded-subtitle language and name.
 */
export function buildServerPickerOptions(
  players: EntryPlayer[],
  getStatus: (playerId: string) => EntryPlayerServerStatus = () => 'untested',
): EntryPlayerServerOption[] {
  type ServerRow = EntryPlayerServerOption & {
    audioSortKey: string
    subtitleSortKey: string
  }

  const rows: ServerRow[] = players.map((player) => {
    const audio = formatServerLanguage(getPlayerLanguageKey(player))
    const subtitles = getPlayerSubtitleKeys(player)
      .map((key) => formatServerLanguage(key))
      .sort((left, right) => left.code.localeCompare(right.code))

    return {
      id: player.id,
      label: player.label,
      audio,
      subtitles,
      status: getStatus(player.id),
      audioSortKey: audio.code,
      subtitleSortKey: subtitles[0]?.code ?? '—',
    }
  })

  rows.sort((left, right) =>
    left.audioSortKey.localeCompare(right.audioSortKey) ||
    left.subtitleSortKey.localeCompare(right.subtitleSortKey) ||
    left.label.localeCompare(right.label),
  )

  return rows.map(({ audioSortKey, subtitleSortKey, ...option }) => option)
}

/**
 * Lists the embedded subtitle keys exposed by one player.
 *
 * @param player Player rendered by the current built-in player context.
 * @returns Deduplicated normalized subtitle keys.
 */
function getPlayerSubtitleKeys(player: EntryPlayer): string[] {
  const keys = new Set<string>()
  player.langSubtitles.forEach((language) => {
    const key = normalizeLanguageKey(language)
    if (key) {
      keys.add(key)
    }
  })

  return [...keys]
}

/**
 * Checks whether a player matches one subtitle selector option.
 *
 * @param player Player rendered by the current built-in player context.
 * @param key Subtitle key, or the `none` sentinel for players without embedded subtitles.
 * @returns True when the player matches the selected subtitle option.
 */
function playerHasSubtitleKey(player: EntryPlayer, key: string | null): boolean {
  const playerKeys = getPlayerSubtitleKeys(player)
  return key === noSubtitlesKey ? playerKeys.length === 0 : playerKeys.includes(key ?? '')
}

/**
 * Orders native streams, unresolved candidates and confirmed iframes in that order.
 * @param players Players available for one language.
 * @param playerRenderers Renderer kinds discovered during stream resolution.
 * @returns Sorted copy of the candidates.
 */
function sortEntryPlayers(players: EntryPlayer[], playerRenderers: ReadonlyMap<string, 'video' | 'iframe'>): EntryPlayer[] {
  /** @param player Candidate whose known renderer takes precedence over its discovery hint. */
  const rank = (player: EntryPlayer): number => {
    const renderer = playerRenderers.get(player.id)
    if (renderer === 'iframe') return 3
    if (renderer === 'video' || player.streams.length > 0) return 0
    return player.isEmbed ? 2 : 1
  }
  return [...players].sort((left, right) => rank(left) - rank(right))
}

/**
 * Builds the audio selector options from the current player list.
 *
 * @param players Players rendered by the current built-in player context.
 * @returns Deduplicated audio options preserving the current player order.
 */
function buildEntryPlayerLanguageOptions(
  players: EntryPlayer[],
): EntryPlayerLanguageOption[] {
  const options: EntryPlayerLanguageOption[] = []
  const seen = new Set<string>()

  players.forEach((player) => {
    const key = getPlayerLanguageKey(player)

    if (seen.has(key)) {
      return
    }

    seen.add(key)
    options.push({
      key,
      label: formatLanguageCodeLabel(player.lang),
    })
  })

  return options
}

/**
 * Builds the embedded-subtitle options available for one audio group.
 *
 * @param players Players already filtered by audio language.
 * @returns Subtitle options, with a `none` option when a version has no embedded subtitles.
 */
function buildEntryPlayerSubtitleOptions(players: EntryPlayer[]): EntryPlayerSubtitleOption[] {
  const options: EntryPlayerSubtitleOption[] = []
  const seen = new Set<string>()
  let hasVersionWithoutSubtitles = false

  players.forEach((player) => {
    const codes = player.langSubtitles.filter((language) => Boolean(language.trim()))
    if (codes.length === 0) {
      hasVersionWithoutSubtitles = true
      return
    }

    codes.forEach((code) => {
      const key = normalizeLanguageKey(code)
      if (!key || seen.has(key)) {
        return
      }
      seen.add(key)
      options.push({ key, label: formatLanguageCodeLabel(code) })
    })
  })

  if (hasVersionWithoutSubtitles) {
    options.push({ key: noSubtitlesKey, label: t('player.subtitles.none') })
  }

  return options
}

/**
 * Ranks players by the audio profiles and subtitle priority captured at load time.
 * Audio is the primary criterion; `original` never matches a concrete language.
 * A player whose embedded subtitles do not match is kept at its audio rank.
 *
 * @param players Players exposed by the current entry or episode.
 * @param ranking Preference snapshot captured on load.
 * @returns Players ordered by preference, then by their original backend order.
 */
function rankPlayersByPreferences(
  players: EntryPlayer[],
  ranking: PlayerPreferenceRanking,
): EntryPlayer[] {
  const audioPriority = ranking.audio
    .map((audio) => normalizeLanguageKey(audio))
    .filter((key): key is string => Boolean(key))
  if (audioPriority.length === 0) {
    return players
  }

  const hasPreferredAudio = players.some((player) => audioPriority.includes(getPlayerLanguageKey(player)))
  if (!hasPreferredAudio) {
    return players
  }

  const subtitlePriority = ranking.subtitles
    .map((subtitle) => normalizeLanguageKey(subtitle))
    .filter((key): key is string => Boolean(key))

  /** @param player Player whose audio rank is requested. */
  const audioRank = (player: EntryPlayer): number => {
    const index = audioPriority.indexOf(getPlayerLanguageKey(player))
    return index === -1 ? audioPriority.length : index
  }
  /** @param player Player whose best subtitle rank is requested. */
  const subtitleRank = (player: EntryPlayer): number => {
    const playerKeys = getPlayerSubtitleKeys(player)
    const index = subtitlePriority.findIndex((key) => playerKeys.includes(key))
    return index === -1 ? subtitlePriority.length : index
  }

  return [...players].sort((left, right) =>
    audioRank(left) - audioRank(right) || subtitleRank(left) - subtitleRank(right),
  )
}

interface EntryPlayerSelectionOptions extends Pick<UseEntryVideoPlayerOptions, 'details' | 'selectedPlayableItem'> {
  activateMedia: () => void
}

/**
 * Owns language/player selections and remembered preferences for one entry controller.
 * @param options Reactive entry/item refs and the action selecting media mode.
 * @returns Selector state and explicit reset/observer operations.
 */
export function createEntryPlayerSelection(options: EntryPlayerSelectionOptions) {
  /** The currently selected audio language key in the language selector. */
  const selectedLanguageKey = shallowRef<string | null>(null)

  /** The currently selected embedded-subtitle key. */
  const selectedSubtitleKey = shallowRef<string | null>(null)

  /** The currently selected player identifier. */
  const selectedPlayerId = shallowRef<string | null>(null)

  /** Server explicitly requested from the in-player picker, honored by selector reconciliation. */
  const requestedServerId = shallowRef<string | null>(null)

  /** Requested server kept active until the language/subtitle reconciliation settles. */
  const requestedServerPlayer = shallowRef<EntryPlayer | null>(null)

  /** The language key selected for the current playable item. */
  const selectedPlayableLanguageKey = shallowRef<string | null>(null)

  /** The subtitle key selected for the current playable item. */
  const selectedPlayableSubtitleKey = shallowRef<string | null>(null)

  /** The player identifier selected for the current playable item. */
  const selectedPlayablePlayerId = shallowRef<string | null>(null)

  /** Iframe classifications are retained only for the current entry. */
  const playerRenderers = shallowRef<ReadonlyMap<string, 'video' | 'iframe'>>(new Map())
  /** Servers already tried during the current fallback cycle. */
  const failedPlayerIds = new Set<string>()
  /** Last known opening result of each server, keyed by player id. */
  const serverStatuses = shallowRef<ReadonlyMap<string, EntryPlayerServerStatus>>(new Map())
  /** Identifiers of the player list the recorded statuses belong to. */
  let statusPlayerIds: string[] = []
  let prioritizedPlayerId: string | null = null
  let explicitPlayerId: string | null = null

  /**
   * Records the result of the last attempt to open one server.
   *
   * @param playerId Identifier of the tested server.
   * @param status Result of the attempt.
   */
  function markServerStatus(playerId: string, status: EntryPlayerServerStatus): void {
    serverStatuses.value = new Map([...serverStatuses.value, [playerId, status]])
  }

  /**
   * Returns the display status of one server, using the renderer confirmed by its resolver.
   * A server with a resolver stays untested until that call answers, so an embed is only
   * flagged once the response actually identifies an iframe source.
   *
   * @param playerId Identifier of the server.
   * @returns Warning for a confirmed embed, otherwise the recorded status or `untested`.
   */
  function getServerStatus(playerId: string): EntryPlayerServerStatus {
    const renderer = playerRenderers.value.get(playerId)
    if (renderer === 'iframe') return 'warning'

    const player = activePlayers.value.find((candidate) => candidate.id === playerId)
    if (!renderer && !player?.resolver && player?.isEmbed) return 'warning'

    return serverStatuses.value.get(playerId) ?? 'untested'
  }

  /** Forgets every recorded server test result. */
  function clearServerStatuses(): void {
    serverStatuses.value = new Map()
  }

  const preferenceParameters = useStorage().getParameters()
  /** Preferences are read once per entry/episode load, not on every settings edit. */
  const preferenceRanking = shallowRef<PlayerPreferenceRanking>({ audio: [], subtitles: [] })

  /**
   * Exposes the embedded players returned by the backend entry payload.
   *
   * @returns Array of all players for the entry.
   */
  const availablePlayers = computed<EntryPlayer[]>(() => options.details.value?.players.entries ?? [])

  /**
   * Exposes the players that should drive the built-in player.
   * Keeps deferred episode lists empty until loaded, otherwise falls back to entry players.
   *
   * @returns Array of players relevant to the current playable context.
   */
  const activePlayers = computed<EntryPlayer[]>(() => {
    const item = options.selectedPlayableItem.value
    if (item && (item.players.entries.length > 0 || item.players.link)) return item.players.entries
    return availablePlayers.value
  })

  // Server results describe one player list; filters and explicit choices must not discard them.
  watch(activePlayers, (players) => {
    const ids = players.map((player) => player.id)
    if (ids.length === statusPlayerIds.length && ids.every((id, index) => id === statusPlayerIds[index])) {
      return
    }
    clearServerStatuses()
    statusPlayerIds = ids
  }, { immediate: true })

  /**
   * Applies the load-time preference ranking to the active player list.
   *
   * @returns Players ordered by audio and embedded-subtitle preferences.
   */
  const rankedPlayers = computed<EntryPlayer[]>(() =>
    rankPlayersByPreferences(activePlayers.value, preferenceRanking.value),
  )

  /**
   * Exposes the audio language identifier currently selected in the UI.
   * Automatically switches between playable item and entry language selection.
   *
   * @returns The active audio language key.
   */
  const activeLanguageKey = computed<string | null>({
    get() {
      return options.selectedPlayableItem.value?.players.entries.length
        ? selectedPlayableLanguageKey.value
        : selectedLanguageKey.value
    },
    set(value) {
      if (options.selectedPlayableItem.value?.players.entries.length) {
        selectedPlayableLanguageKey.value = value
        return
      }

      selectedLanguageKey.value = value
    },
  })

  /**
   * Exposes the embedded-subtitle identifier currently selected in the UI.
   *
   * @returns The active subtitle key.
   */
  const activeSubtitleKey = computed<string | null>({
    get() {
      return options.selectedPlayableItem.value?.players.entries.length
        ? selectedPlayableSubtitleKey.value
        : selectedSubtitleKey.value
    },
    set(value) {
      if (options.selectedPlayableItem.value?.players.entries.length) {
        selectedPlayableSubtitleKey.value = value
        return
      }

      selectedSubtitleKey.value = value
    },
  })

  /**
   * Exposes the player identifier currently selected in the UI.
   * Automatically switches between playable item and entry player selection.
   *
   * @returns The active player identifier.
   */
  const activePlayerId = computed<string | null>({
    get() {
      return options.selectedPlayableItem.value?.players.entries.length
        ? selectedPlayablePlayerId.value
        : selectedPlayerId.value
    },
    set(value) {
      if (options.selectedPlayableItem.value?.players.entries.length) {
        selectedPlayablePlayerId.value = value
        return
      }

      selectedPlayerId.value = value
    },
  })

  /**
   * Exposes the distinct audio language filters available for the current player list.
   *
   * @returns Array of audio options for the language selector.
   */
  const availableLanguages = computed(() => buildEntryPlayerLanguageOptions(rankedPlayers.value))

  /**
   * Exposes the effective audio key driving the filtered player list.
   *
   * @returns The resolved language key or null.
   */
  const resolvedLanguageKey = computed<string | null>(() => {
    if (availableLanguages.value.length === 0) {
      return null
    }

    if (
      activeLanguageKey.value &&
      availableLanguages.value.some((language) => language.key === activeLanguageKey.value)
    ) {
      return activeLanguageKey.value
    }

    return availableLanguages.value[0]?.key ?? null
  })

  /**
   * Exposes the players belonging to the selected audio group.
   *
   * @returns Array of players matching the selected audio language.
   */
  const audioFilteredPlayers = computed<EntryPlayer[]>(() => {
    if (availableLanguages.value.length < 2) {
      return rankedPlayers.value
    }

    return rankedPlayers.value.filter((player) => getPlayerLanguageKey(player) === resolvedLanguageKey.value)
  })

  /**
   * Exposes the embedded-subtitle options of the selected audio group.
   *
   * @returns Array of subtitle options, empty when no version declares embedded subtitles.
   */
  const availableSubtitles = computed(() => buildEntryPlayerSubtitleOptions(audioFilteredPlayers.value))

  /**
   * Exposes the effective subtitle key driving the filtered player list.
   *
   * @returns The resolved subtitle key or null.
   */
  const resolvedSubtitleKey = computed<string | null>(() => {
    if (availableSubtitles.value.length === 0) {
      return null
    }

    if (
      activeSubtitleKey.value &&
      availableSubtitles.value.some((subtitle) => subtitle.key === activeSubtitleKey.value)
    ) {
      return activeSubtitleKey.value
    }

    return availableSubtitles.value[0]?.key ?? null
  })

  /**
   * Exposes the players matching both the selected audio language and subtitle version.
   *
   * @returns Array of players filtered by the two selector values.
   */
  const filteredPlayers = computed<EntryPlayer[]>(() => {
    const players = audioFilteredPlayers.value
    if (availableSubtitles.value.length === 0) {
      return sortEntryPlayers(players, playerRenderers.value)
    }

    return sortEntryPlayers(
      players.filter((player) => playerHasSubtitleKey(player, resolvedSubtitleKey.value)),
      playerRenderers.value,
    )
  })

  /**
   * Exposes every server of the current entry for the in-player picker.
   * Rows are ordered by audio language, embedded-subtitle language and server name.
   *
   * @returns Sorted server rows with compact language values.
   */
  const serverPickerOptions = computed<EntryPlayerServerOption[]>(() =>
    buildServerPickerOptions(rankedPlayers.value, getServerStatus),
  )

  /**
   * Resolves the embedded player currently selected in the UI.
   *
   * @returns The selected player, or the first filtered player, or null.
   */
  const selectedPlayer = computed<EntryPlayer | null>(() => {
    const requested = requestedServerPlayer.value
    if (requested) {
      return requested
    }

    const players = filteredPlayers.value

    if (!players.length) {
      return null
    }

    return players.find((player) => player.id === activePlayerId.value) ?? players[0] ?? null
  })

  /**
   * Exposes the selected playable item title displayed above the built-in player.
   *
   * @returns The playable item title or null.
   */
  const selectedPlayableTitle = computed(() =>
    options.selectedPlayableItem.value?.title?.trim() || null,
  )

  /**
   * Indicates whether the in-player server picker is available.
   *
   * @returns True when the current entry offers more than one server.
   */
  const showPlayerControls = computed(() => serverPickerOptions.value.length > 1)

  /**
   * Captures the current player preferences so settings edits do not reorder active players.
   */
  function capturePlayerPreferenceRanking(): void {
    preferenceRanking.value = {
      audio: preferenceParameters['videoPlayer.trackProfiles'].value
        .map((profile) => profile.audio)
        .filter((audio): audio is string => typeof audio === 'string'),
      subtitles: [...preferenceParameters['videoPlayer.subtitleLanguagePriority'].value],
    }
  }

  /**
   * Clears the selected-item-specific language, subtitle and player state.
   */
  function clearSelectedPlayablePlayerState(): void {
    selectedPlayableLanguageKey.value = null
    selectedPlayableSubtitleKey.value = null
    selectedPlayablePlayerId.value = null
  }

  /**
   * Activates one server from the in-player picker, aligning both filters with its languages.
   *
   * @param playerId Identifier of the server to activate.
   */
  function selectServer(playerId: string): void {
    const player = rankedPlayers.value.find((candidate) => candidate.id === playerId)
    if (!player) return

    const nextLanguageKey = getPlayerLanguageKey(player)
    const subtitles = getPlayerSubtitleKeys(player)
    const nextSubtitleKey = subtitles[0] ?? noSubtitlesKey
    const filtersChanged = nextLanguageKey !== activeLanguageKey.value ||
      nextSubtitleKey !== activeSubtitleKey.value

    requestedServerId.value = playerId
    requestedServerPlayer.value = player
    activeLanguageKey.value = nextLanguageKey
    activeSubtitleKey.value = nextSubtitleKey
    activePlayerId.value = playerId

    if (!filtersChanged) {
      requestedServerId.value = null
      requestedServerPlayer.value = null
      failedPlayerIds.clear()
      prioritizedPlayerId = playerId
      explicitPlayerId = playerId
    }
  }

  /**
   * Advances after one failed server, trying every remaining server at most once.
   * @returns Whether a remaining server was selected; explicit server choices never advance.
   */
  function selectNextPlayer(): boolean {
    const current = selectedPlayer.value
    if (!current) return false
    markServerStatus(current.id, 'error')
    if (current.id === explicitPlayerId) return false
    prioritizedPlayerId = null
    failedPlayerIds.add(current.id)
    const next = filteredPlayers.value.find((player) => !failedPlayerIds.has(player.id))
    if (!next) return false
    activePlayerId.value = next.id
    return true
  }

  /**
   * Defers an iframe until native and unresolved candidates have been tried.
   * @param player Player whose renderer was resolved.
   * @param renderer Renderer returned by the stream resolver.
   * @returns Whether this source should be displayed immediately.
   */
  function acceptResolvedPlayer(player: EntryPlayer, renderer: 'video' | 'iframe'): boolean {
    playerRenderers.value = new Map([...playerRenderers.value, [player.id, renderer]])
    if (renderer !== 'iframe' || player.id === prioritizedPlayerId) return true
    const next = filteredPlayers.value.find((candidate) => !failedPlayerIds.has(candidate.id))
    if (!next || next.id === player.id) return true
    activePlayerId.value = next.id
    return false
  }

  /** Clears entry and item language choices before loading another entry. */
  function resetForEntryLoad() {
    capturePlayerPreferenceRanking()
    prioritizedPlayerId = null
    explicitPlayerId = null
    failedPlayerIds.clear()
    playerRenderers.value = new Map()
    selectedLanguageKey.value = null
    selectedSubtitleKey.value = null
    selectedPlayerId.value = null
    requestedServerId.value = null
    requestedServerPlayer.value = null
    clearSelectedPlayablePlayerState()
  }

  /** Starts a freshly loaded entry without a previous entry's language choice. */
  function applyLoadedEntryDefaults() {
    resetForEntryLoad()
  }

  /** Reconciles audio, subtitle and player choices after episode defaults are initialized. */
  function observeSelectors() {
    watch(availableLanguages, (languages) => {
      if (languages.length === 0) {
        activeLanguageKey.value = null
        return
      }

      if (languages.some((language) => language.key === activeLanguageKey.value)) {
        return
      }

      activeLanguageKey.value = languages[0]?.key ?? null
    }, { immediate: true })
    watch(availableSubtitles, (subtitles) => {
      if (subtitles.length === 0) {
        activeSubtitleKey.value = null
        return
      }

      if (subtitles.some((subtitle) => subtitle.key === activeSubtitleKey.value)) {
        return
      }

      activeSubtitleKey.value = subtitles[0]?.key ?? null
    }, { immediate: true })
    watch(
      [rankedPlayers, resolvedLanguageKey, resolvedSubtitleKey],
      () => {
        failedPlayerIds.clear()
        const players = filteredPlayers.value
        const requested = requestedServerId.value
        requestedServerId.value = null
        if (requested && players.some((player) => player.id === requested)) {
          prioritizedPlayerId = requested
          explicitPlayerId = requested
          activePlayerId.value = requested
          requestedServerPlayer.value = null
          return
        }
        requestedServerPlayer.value = null
        explicitPlayerId = null
        prioritizedPlayerId = null
        activePlayerId.value = players[0]?.id ?? null
      },
      { immediate: true },
    )
  }

  /** Restores the language across episodes while starting at the first sorted server. */
  function observePlayableItem() {
    watch(
      () => options.selectedPlayableItem.value?.id ?? null,
      (nextPlayableItemId, previousPlayableItemId) => {
        clearSelectedPlayablePlayerState()
        requestedServerId.value = null
        requestedServerPlayer.value = null
        prioritizedPlayerId = null
        explicitPlayerId = null
        failedPlayerIds.clear()
        capturePlayerPreferenceRanking()
        if (!nextPlayableItemId || nextPlayableItemId === previousPlayableItemId) return
        const players = rankedPlayers.value
        const languages = buildEntryPlayerLanguageOptions(players)
        selectedPlayableLanguageKey.value = languages[0]?.key ?? null
        const audioPlayers = languages.length < 2
          ? players
          : players.filter((player) => getPlayerLanguageKey(player) === selectedPlayableLanguageKey.value)
        const subtitles = buildEntryPlayerSubtitleOptions(audioPlayers)
        selectedPlayableSubtitleKey.value = subtitles[0]?.key ?? null
        selectedPlayablePlayerId.value = sortEntryPlayers(
          subtitles.length === 0
            ? audioPlayers
            : audioPlayers.filter((player) => playerHasSubtitleKey(player, selectedPlayableSubtitleKey.value)),
          playerRenderers.value,
        )[0]?.id ?? null
        options.activateMedia()
      },
      { immediate: true },
    )
  }

  return {
    activePlayerId, serverPickerOptions, selectedPlayer, selectedPlayableTitle,
    showPlayerControls, activePlayers, markServerStatus,
    resetForEntryLoad, applyLoadedEntryDefaults, observeSelectors, observePlayableItem,
    selectNextPlayer, selectServer, acceptResolvedPlayer,
  }
}
