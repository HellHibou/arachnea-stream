/**
 * Runtime allowlist of trusted embedded/video sources.
 *
 * Loaded from the public `video-sources-whitelist.json` asset so operators can
 * centralize which external player and video hosts are considered safe. The
 * allowlist gates iframe (embedded player / trailer) rendering according to the
 * current security mode.
 *
 * The module keeps a stable array reference (like `services/theme.ts`) so
 * consumers holding a reference see updates without re-binding.
 */
import { resolveAppPath } from '@/services/baseUrl'

/** One allowlisted source entry loaded from the JSON asset. */
export interface VideoSourceAllowlistEntry {
  /** Human-readable name shown for maintenance. */
  label: string
  /** Allowed HTTP(S) URL, optionally restricted to a path and query parameters. */
  url: string
  /** Optional maintenance note. */
  description?: string
}

/** Runtime allowlist entries loaded from `public/video-sources-whitelist.json`. */
export const videoSourcesAllowlist: VideoSourceAllowlistEntry[] = []

/**
 * Normalized identity of a candidate or allowlisted source URL.
 */
interface SourceIdentity {
  /** Lowercased hostname of the source. */
  host: string
  /** Case-sensitive pathname used for prefix matching. */
  path: string
  /** Query parameters restricting this source when present in the allowlist. */
  query: URLSearchParams
}

/**
 * Parses a source URL without provider-specific aliases or URL conversion.
 * @param value Candidate or allowlisted HTTP(S) URL.
 * @returns Generic URL identity, or null when the protocol or URL is invalid.
 */
function identifySource(value: string): SourceIdentity | null {
  try {
    const url = new URL(value, window.location.href)
    if (url.protocol !== 'http:' && url.protocol !== 'https:') return null
    return { host: url.hostname.toLowerCase(), path: url.pathname, query: url.searchParams }
  } catch {
    return null
  }
}

/**
 * Matches an exact host, path prefix and any query restrictions supplied by an allowlist entry.
 * @param allowlistEntry Allowed source URL.
 * @param candidate Parsed URL to check.
 * @returns True when every configured URL restriction matches.
 */
function matchesEntry(
  allowlistEntry: VideoSourceAllowlistEntry,
  candidate: SourceIdentity,
): boolean {
  const allowed = identifySource(allowlistEntry.url)
  if (!allowed || allowed.host !== candidate.host || !candidate.path.startsWith(allowed.path)) return false
  return [...allowed.query.keys()].every(key => {
    const expected = allowed.query.getAll(key)
    const actual = candidate.query.getAll(key)
    return expected.length === actual.length && expected.every((value, index) => value === actual[index])
  })
}

/**
 * Whether a media URL is covered by the loaded allowlist.
 *
 * An empty allowlist reports nothing as trusted, which disables the allowlist
 * gating for video playback while leaving the rest of the security rules intact.
 *
 * @param value The resolved iframe or video source URL to check.
 * @returns True when the URL matches at least one allowlisted entry.
 */
export function isUrlAllowlisted(value: string | null): boolean {
  if (!value || videoSourcesAllowlist.length === 0) {
    return false
  }

  const candidate = identifySource(value)
  if (!candidate) {
    return false
  }

  return videoSourcesAllowlist.some((entry) => matchesEntry(entry, candidate))
}

/** Media source shape consumed by the shared security policy check. */
export interface SecurityConstrainedMediaSource {
  /** Renderer kind of the resolved source. */
  renderer: 'iframe' | 'video'
  /** Restricts this embed to an explicit confirmation on the main player. */
  requiresConfirmation?: boolean
  /** Resolved source URL. */
  src?: string | null
}

/**
 * Returns whether a resolved media source may render under a security mode.
 *
 * Native video sources ('video') are always playable. Embedded iframe sources
 * play only in `unsafe` mode or when their URL is covered by the allowlist. This
 * shared policy is used by standalone surfaces such as backgrounds and banners.
 * Sources requiring explicit confirmation are never allowed on these surfaces.
 *
 * @param source The resolved media source to evaluate, or `null`/`undefined`.
 * @param mode The current security mode.
 * @returns True when the source may be rendered under the given security mode.
 */
export function isMediaSourceAllowedBySecurity(
  source: SecurityConstrainedMediaSource | null | undefined,
  mode: 'unsafe' | 'confirmation' | 'safe',
): boolean {
  if (!source) {
    return false
  }

  if (source.renderer === 'video') {
    return true
  }

  return !source.requiresConfirmation && (mode === 'unsafe' || isUrlAllowlisted(source.src ?? null))
}

/**
 * Validates that a value matches the {@link VideoSourceAllowlistEntry} shape.
 *
 * @param value Value to validate.
 * @returns True when the value is a valid allowlist entry.
 */
function isVideoSourceAllowlistEntry(value: unknown): value is VideoSourceAllowlistEntry {
  if (typeof value !== 'object' || value === null) {
    return false
  }

  const record = value as Record<string, unknown>
  return typeof record.label === 'string' && typeof record.url === 'string'
}

/**
 * Loads allowlist entries from the public `video-sources-whitelist.json` asset.
 *
 * Call this once during app startup, before player surfaces need to enforce the
 * allowlist. Subsequent calls are safe but re-fetch the asset.
 *
 * When the fetch fails or the payload is invalid, the allowlist is left empty so
 * the app still renders and falls back to the confirmation flow.
 *
 * @returns Promise resolving to the loaded allowlist entries.
 */
export async function loadVideoSourceAllowlist(): Promise<VideoSourceAllowlistEntry[]> {
  try {
    const response = await fetch(resolveAppPath('video-sources-whitelist.json'))
    if (!response.ok) {
      throw new Error(`Unable to load video source allowlist (${response.status}).`)
    }

    const payload: unknown = await response.json()
    const records =
      typeof payload === 'object' && payload !== null
        ? ((payload as Record<string, unknown>).sources ?? payload)
        : payload

    const candidates = Array.isArray(records) ? records : []
    videoSourcesAllowlist.length = 0
    for (const item of candidates) {
      if (isVideoSourceAllowlistEntry(item)) {
        videoSourcesAllowlist.push(item)
      }
    }
  } catch {
    videoSourcesAllowlist.length = 0
  }

  return videoSourcesAllowlist
}
