/**
 * Formats Unix seconds as a user-local date accepted by native date inputs.
 * @param timestamp Instant in Unix seconds.
 */
export function formatLiveGuideDate(timestamp: number): string {
  const date = new Date(timestamp * 1000)
  return `${String(date.getFullYear()).padStart(4, '0')}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
}

/**
 * Parses a native date input without interpreting its calendar date as UTC.
 * @param value Calendar date in YYYY-MM-DD format.
 * @returns Local midnight in Unix seconds, or null for an empty/invalid date.
 */
export function parseLiveGuideDate(value: string): number | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return null
  const timestamp = new Date(`${value}T00:00:00`).getTime() / 1000
  return Number.isFinite(timestamp) && formatLiveGuideDate(timestamp) === value ? timestamp : null
}
