import type { TimelineHeatmap, TimelineHeatmapMetric } from '@/types/entry'
import type { VideoJsPlayer } from './types'

/** SVG namespace used to create graphics without inserting markup. */
const SVG_NAMESPACE = 'http://www.w3.org/2000/svg'
/** Minimum filled thickness in CSS pixels for a zero-intensity sample. */
const HEATMAP_MIN_FILL_HEIGHT = 5
/** Monotonic counter keeping each player's gradient reference unique in the document. */
let gradientSequence = 0

interface TimelineHeatmapOptions {
  hasControls: () => boolean
  getLabel: (metric: TimelineHeatmapMetric) => string
}

interface HeatmapPoint {
  x: number
  y: number
}

/**
 * Rounds sample centers with a cubic B-spline bounded by its control points.
 * @param points Ordered points for one continuous known range.
 * @returns An open, smoothly joined SVG path preserving the range endpoints.
 */
function smoothPath(points: HeatmapPoint[]): string {
  const first = points[0]
  if (!first) return ''
  const last = points[points.length - 1]!
  const controls = [first, first, ...points, last, last]
  const commands = [`M${first.x.toFixed(3)} ${first.y.toFixed(3)}`]
  for (let index = 0; index + 3 < controls.length; index++) {
    const left = controls[index + 1]!, right = controls[index + 2]!, next = controls[index + 3]!
    const firstX = (2 * left.x + right.x) / 3
    const firstY = (2 * left.y + right.y) / 3
    const secondX = (left.x + 2 * right.x) / 3
    const secondY = (left.y + 2 * right.y) / 3
    const endX = (left.x + 4 * right.x + next.x) / 6
    const endY = (left.y + 4 * right.y + next.y) / 6
    commands.push(`C${firstX.toFixed(3)} ${firstY.toFixed(3)} ${secondX.toFixed(3)} ${secondY.toFixed(3)} ${endX.toFixed(3)} ${endY.toFixed(3)}`)
  }
  return commands.join(' ')
}

/**
 * Builds separate filled areas and upper contours without bridging missing data.
 * @param heatmap Validated shared intervals and their relative intensity.
 * @param duration Real media duration in seconds.
 * @param width Seek bar width in CSS pixels.
 * @param height Actual SVG height in CSS pixels, including the minimum filled base.
 * @returns Filled and open SVG paths clipped to the media timeline without rescaling scores.
 */
function buildPaths(heatmap: TimelineHeatmap, duration: number, width: number, height: number): { area: string; outline: string } {
  const areas: string[] = [], outlines: string[] = []
  let points: HeatmapPoint[] = []
  let previousEnd: number | null = null
  let last: HeatmapPoint | null = null

  /** Closes one known range along its baseline while keeping its upper contour open. */
  function closeRange() {
    if (!last || !points.length) return
    if (last.x > points[points.length - 1]!.x) points.push(last)
    const outline = smoothPath(points)
    outlines.push(outline)
    areas.push(`${outline} L${last.x.toFixed(3)} ${height.toFixed(3)} H${points[0]!.x.toFixed(3)} Z`)
    points = []
    last = null
  }

  for (const segment of heatmap.segments) {
    const start = Math.max(0, segment.start)
    const end = Math.min(duration, segment.end)
    if (end <= start) continue
    const x = (start / duration) * width
    const right = (end / duration) * width
    const y = (1 - segment.value) * Math.max(0, height - HEATMAP_MIN_FILL_HEIGHT)
    if (previousEnd === null || start > previousEnd) {
      closeRange()
      points.push({ x, y })
    }
    const center = x + (right - x) / 2
    if (center > points[points.length - 1]!.x) points.push({ x: center, y })
    last = { x: right, y }
    previousEnd = end
  }
  closeRange()
  return { area: areas.join(' '), outline: outlines.join(' ') }
}

/**
 * Owns one player's passive timeline graphic, metadata readiness and cleanup.
 * @param options Current control visibility and localized metric labels.
 * @returns Operations called by the renderer and its existing source controller.
 */
export function createTimelineHeatmapController(options: TimelineHeatmapOptions) {
  let owner: VideoJsPlayer | null = null
  let heatmap: TimelineHeatmap | null = null
  let metadataReady = false
  let svg: SVGSVGElement | null = null
  let path: SVGPathElement | null = null
  let outline: SVGPathElement | null = null
  let resizeObserver: ResizeObserver | null = null
  let frame: number | null = null
  const gradientId = `vjs-timeline-heatmap-gradient-${++gradientSequence}`

  /** Removes the current graphic without changing its source metadata. */
  function removeGraphic() {
    if (svg) resizeObserver?.unobserve(svg)
    svg?.parentElement?.classList.remove('vjs-has-timeline-heatmap')
    svg?.remove()
    svg = null
    path = null
    outline = null
  }

  /** Renders the latest source only when controls and real media duration are available. */
  function render() {
    const duration = owner?.duration()
    const seekBar = owner?.el()?.querySelector<HTMLElement>('.vjs-progress-holder')
    const width = seekBar?.getBoundingClientRect().width ?? 0
    if (!heatmap || !metadataReady || !options.hasControls() || !owner?.controls() ||
      typeof duration !== 'number' || !Number.isFinite(duration) || duration <= 0 || !seekBar || width <= 0) {
      removeGraphic()
      return
    }
    if (!svg || svg.parentElement !== seekBar) {
      removeGraphic()
      svg = document.createElementNS(SVG_NAMESPACE, 'svg')
      svg.classList.add('vjs-timeline-heatmap')
      svg.setAttribute('role', 'img')
      svg.setAttribute('focusable', 'false')
      svg.setAttribute('preserveAspectRatio', 'none')
      const defs = document.createElementNS(SVG_NAMESPACE, 'defs')
      const gradient = document.createElementNS(SVG_NAMESPACE, 'linearGradient')
      gradient.setAttribute('id', gradientId)
      gradient.setAttribute('x1', '0')
      gradient.setAttribute('y1', '0')
      gradient.setAttribute('x2', '0')
      gradient.setAttribute('y2', '1')
      const topStop = document.createElementNS(SVG_NAMESPACE, 'stop')
      topStop.classList.add('vjs-timeline-heatmap-stop')
      topStop.setAttribute('offset', '0%')
      topStop.setAttribute('stop-opacity', '0.80')
      const bottomStop = document.createElementNS(SVG_NAMESPACE, 'stop')
      bottomStop.classList.add('vjs-timeline-heatmap-stop')
      bottomStop.setAttribute('offset', '100%')
      bottomStop.setAttribute('stop-opacity', '0')
      gradient.append(topStop, bottomStop)
      defs.appendChild(gradient)
      svg.appendChild(defs)
      path = document.createElementNS(SVG_NAMESPACE, 'path')
      path.classList.add('vjs-timeline-heatmap-path')
      path.setAttribute('fill', `url(#${gradientId})`)
      svg.appendChild(path)
      outline = document.createElementNS(SVG_NAMESPACE, 'path')
      outline.classList.add('vjs-timeline-heatmap-outline')
      svg.appendChild(outline)
      seekBar.appendChild(svg)
      seekBar.classList.add('vjs-has-timeline-heatmap')
      resizeObserver?.observe(svg)
    }
    const height = svg.getBoundingClientRect().height
    const commands = buildPaths(heatmap, duration, width, height)
    if (height <= 0 || !commands.area) {
      removeGraphic()
      return
    }
    svg.setAttribute('aria-label', options.getLabel(heatmap.metric))
    svg.setAttribute('viewBox', `0 0 ${width} ${height}`)
    path?.setAttribute('d', commands.area)
    outline?.setAttribute('d', commands.outline)
  }

  /** Coalesces source, duration and geometry updates without observing playback progress. */
  function refresh() {
    if (frame !== null || !owner) return
    frame = window.requestAnimationFrame(() => {
      frame = null
      render()
    })
  }

  /** Accepts loaded metadata before drawing against the media's duration. */
  function metadataLoaded() {
    metadataReady = true
    refresh()
  }

  /** Hides the previous duration while the next media resource is loading. */
  function metadataCleared() {
    metadataReady = false
    removeGraphic()
  }

  /** Clears source-owned data and cancels any queued draw. */
  function reset() {
    if (frame !== null) window.cancelAnimationFrame(frame)
    frame = null
    heatmap = null
    metadataCleared()
  }

  /** Releases the graphic, player listeners and geometry observers. */
  function dispose() {
    reset()
    resizeObserver?.disconnect()
    resizeObserver = null
    owner?.off('loadedmetadata', metadataLoaded)
    owner?.off('durationchange', refresh)
    owner?.off('emptied', metadataCleared)
    owner?.off('loadstart', metadataCleared)
    owner?.off('controlsenabled', refresh)
    owner?.off('controlsdisabled', refresh)
    owner?.off('playerresize', refresh)
    owner?.off('fullscreenchange', refresh)
    owner?.off('dispose', dispose)
    window.removeEventListener('resize', refresh)
    owner = null
  }

  /**
   * Attaches one ready player's controls and metadata events.
   * @param player Video.js instance whose seek bar hosts the graphic.
   */
  function attach(player: VideoJsPlayer) {
    dispose()
    owner = player
    metadataReady = player.readyState() >= 1
    player.on('loadedmetadata', metadataLoaded)
    player.on('durationchange', refresh)
    player.on('emptied', metadataCleared)
    player.on('loadstart', metadataCleared)
    player.on('controlsenabled', refresh)
    player.on('controlsdisabled', refresh)
    player.on('playerresize', refresh)
    player.on('fullscreenchange', refresh)
    player.on('dispose', dispose)
    window.addEventListener('resize', refresh)
    const seekBar = player.el()?.querySelector('.vjs-progress-holder')
    if (seekBar && typeof ResizeObserver !== 'undefined') {
      resizeObserver = new ResizeObserver(refresh)
      resizeObserver.observe(seekBar)
    }
  }

  /**
   * Replaces shared metadata without copying it into the technical variants.
   * @param value Validated curve for the current content, or null when unavailable.
   */
  function configure(value: TimelineHeatmap | null) {
    if (value !== heatmap) removeGraphic()
    heatmap = value
    refresh()
  }

  return { attach, configure, refresh, reset, dispose }
}

export type TimelineHeatmapController = ReturnType<typeof createTimelineHeatmapController>
