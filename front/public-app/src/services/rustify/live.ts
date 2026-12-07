import { t } from '@/i18n'
import type { EntryPlayer } from '@/types/entry'
import type { LiveChannel, LiveGuideWindow, LiveProgram } from '@/types/live'
import type { LiveSelectionTarget, MediaItem } from '@/types/media'

import { call_api } from './apiClient'
import { normalizeEntryPlayers } from './entry/players'
import { normalizeMediaItem } from './media'
import { firstNonEmptyString, isJsonRecord, readFirstLink, resolveAssetUrl } from './primitives/readers'

/**
 * Loads channel-owned programs through the shared REST/Tauri conditional cache.
 * @param window Optional explicit Unix-second window, forwarded with both bounds.
 * @returns Channels deduplicated by source and opaque channel identifier.
 */
export async function listLiveChannels(window?: LiveGuideWindow): Promise<LiveChannel[]> {
  const response = await call_api<unknown[]>('list_lives', window ? { ...window } : {})
  if (!Array.isArray(response)) throw new Error(t('errors.unexpectedLiveListResponseFormat'))
  const channels = new Map<string, LiveChannel>()
  for (const entry of response) {
    if (!isJsonRecord(entry)) continue
    const source = firstNonEmptyString([entry.source])
    const link = firstNonEmptyString([entry.link])
    if (!source || !link) continue
    const media = normalizeMediaItem({ ...entry, 'media-type': 'video/live', request: { channel: link } },
      0, source, { includeMediaTypeInMetaLine: false, liveTarget: true })
    const programs = new Map<string, LiveProgram>()
    for (const raw of Array.isArray(entry.programs) ? entry.programs : []) {
      if (!isJsonRecord(raw)) continue
      const title = firstNonEmptyString([raw.title])
      const start = raw.start
      const end = raw.end
      if (!title || !isTimestamp(start) || (end != null && (!isTimestamp(end) || end <= start))) continue
      if (window && (start >= window.end || (typeof end === 'number' && end <= window.start))) continue
      const key = firstNonEmptyString([raw.key])
      const id = JSON.stringify([source, link, key ?? start])
      const presentation = normalizeMediaItem({ ...raw, 'media-type': 'video' }, 0, source)
      if (!programs.has(id)) programs.set(id, {
        id, key, title, start, ...(typeof end === 'number' ? { end } : {}),
        alternativeTitleLabel: presentation.alternativeTitleLabel,
        overview: presentation.overview,
        imagePosterUrl: presentation.imagePosterUrl,
        imagePortraitUrl: presentation.imagePortraitUrl,
        imageLandscapeUrl: presentation.imageLandscapeUrl,
        imageUrl: presentation.imageUrl,
        themeLabels: presentation.themeLabels,
        audioLabel: presentation.audioLabel,
        durationLabel: presentation.durationLabel,
      })
    }
    const previous = channels.get(media.id)
    for (const program of previous?.programs ?? []) {
      if (!programs.has(program.id)) programs.set(program.id, program)
    }
    channels.set(media.id, {
      ...(previous ?? media), source, entryUrl: link,
      live: { source, channel: link, title: media.title, webUrl: media.webUrl },
      logoUrl: previous?.logoUrl ?? resolveAssetUrl(readFirstLink(entry, 'img/logo', ['img', 'logo']), source),
      programs: [...programs.values()].sort((a, b) => a.start - b.start || a.id.localeCompare(b.id)),
    })
  }
  return [...channels.values()]
}

/** Checks strict numeric Unix seconds without coercing strings. @param value Raw timestamp. */
function isTimestamp(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && Math.abs(value) <= 8640000000000
}

/**
 * Finds a program whose explicit interval contains the current instant.
 * @param channel Channel owning the guide.
 * @param now Current Unix seconds.
 */
export function currentLiveProgram(channel: LiveChannel, now: number): LiveProgram | null {
  return [...channel.programs].reverse().find((program) => program.start <= now && program.end !== undefined && now < program.end) ?? null
}

/**
 * Adapts current program presentation without changing the channel playback identity.
 * @param channel Normalized channel, also usable when programs is empty.
 * @param now Current Unix seconds; defaults to the current clock.
 */
export function liveChannelMediaItem(channel: LiveChannel, now = Math.floor(Date.now() / 1000)): MediaItem {
  const program = currentLiveProgram(channel, now)
  return {
    ...channel,
    alternativeTitleLabel: program?.title ?? channel.alternativeTitleLabel,
    overview: program?.overview ?? channel.overview,
    imagePosterUrl: program?.imagePosterUrl ?? channel.imagePosterUrl,
    imagePortraitUrl: program?.imagePortraitUrl ?? channel.imagePortraitUrl,
    imageLandscapeUrl: program?.imageLandscapeUrl ?? channel.imageLandscapeUrl,
    imageUrl: program?.imageUrl ?? channel.imageUrl ?? channel.logoUrl,
    themeLabels: program?.themeLabels ?? channel.themeLabels,
    audioLabel: program?.audioLabel ?? channel.audioLabel,
    durationLabel: program?.durationLabel ?? channel.durationLabel,
    live: { ...channel.live, imageUrl: channel.imageLandscapeUrl ?? channel.imageUrl ?? channel.logoUrl,
      description: channel.overview },
  }
}

/**
 * Compatibility adapter for existing media collections.
 * @param window Optional Unix-second guide window.
 */
export async function listLiveMediaItems(window?: LiveGuideWindow): Promise<MediaItem[]> {
  return (await listLiveChannels(window)).map((channel) => liveChannelMediaItem(channel))
}

/**
 * Executes the backend live endpoint and normalizes the returned embedded players.
 *
 * @param source Backend source name that owns the live channel.
 * @param channel Source-specific opaque live channel or event identifier.
 * @returns Normalized players available for the selected live channel.
 */
export async function getLivePlayers(source: string, channel: string): Promise<EntryPlayer[]> {
  const response = await call_api<unknown>('get_live', { source, channel })

  if (!isJsonRecord(response)) {
    throw new Error(t('errors.unexpectedLiveResponseFormat'))
  }

  return normalizeEntryPlayers(response, source)
}

/**
 * Builds the live-details presentation for a target that need not appear in list_lives.
 * @param target Explicit source, live identifier and optional catalog presentation.
 * @returns A media presentation consumed by the existing live player page.
 */
export function liveTargetMediaItem(target: LiveSelectionTarget): MediaItem {
  return {
    ...normalizeMediaItem({
      source: target.source,
      link: target.channel,
      title: target.title ?? t('live.title'),
      description: target.description,
      'web-link': target.webUrl,
      'img/url': { link: target.imageUrl },
      'media-type': 'video/live',
    }, 0, target.source, { liveTarget: true }),
    id: `get_live:${JSON.stringify([target.source, target.channel])}`,
    entryUrl: target.channel,
  }
}
