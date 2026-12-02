import type { EntryPlayerVideoStoryboard } from '@/types/entry'
import type { VideoJsPlayer } from './types'
import { STORYBOARD_TOOLTIP_GAP } from './storyboard'

interface VideoStoryboardOptions {
  getPlayer: () => VideoJsPlayer | null
  getPreviewSize: () => { displayWidth: number; displayHeight: number } | null
  onDimensions: (value: { width: number; height: number } | null) => void
}

/**
 * Owns a muted, seek-only preview video and paints its latest requested frame in the existing tooltip.
 * @param options Player readers, shared preview geometry and source dimension publisher.
 * @returns Source configuration, attachment and resource cleanup operations.
 */
export function createVideoStoryboardController(options: VideoStoryboardOptions) {
  let preview: EntryPlayerVideoStoryboard | null = null
  let video: HTMLVideoElement | null = null
  let canvas: HTMLCanvasElement | null = null
  let tooltip: HTMLElement | null = null
  let events: AbortController | null = null
  let labelObserver: MutationObserver | null = null
  let detach: (() => void) | null = null
  let hovered = false
  let targetTime = 0
  let pointerX = 0
  let frameReady = false
  let generation = 0

  /** Removes the video canvas without touching the time label owned by Video.js. */
  function hide() {
    canvas?.remove()
    tooltip?.classList.remove('vjs-video-storyboard-tooltip')
    if (tooltip) {
      for (const property of ['left', 'right', 'top', 'width', 'height']) tooltip.style.removeProperty(property)
    }
    tooltip = null
  }

  /** Cancels pending loads and clears resources associated with the previous source. */
  function reset() {
    ++generation
    hovered = false
    hide()
    events?.abort()
    events = null
    labelObserver?.disconnect()
    labelObserver = null
    const previous = video
    video = null
    if (previous) {
      previous.pause()
      previous.removeAttribute('src')
      previous.load()
    }
    preview = null
    canvas = null
    frameReady = false
    options.onDimensions(null)
  }

  /**
   * Publishes frame dimensions, inferring missing values from the actual media aspect ratio.
   * @param element Preview video with loaded metadata.
   */
  function publishDimensions(element: HTMLVideoElement) {
    if (!preview || !(element.videoWidth > 0) || !(element.videoHeight > 0)) return
    const ratio = element.videoWidth / element.videoHeight
    const width = preview.width ?? (preview.height ? preview.height * ratio : element.videoWidth)
    const height = preview.height ?? (preview.width ? preview.width / ratio : element.videoHeight)
    options.onDimensions({ width, height })
  }

  /** Positions the latest decoded frame, including while the next seek is pending. */
  function render() {
    const player = options.getPlayer()
    const size = options.getPreviewSize()
    const element = player?.el()
    if (!hovered || !video || !size || !element || !frameReady) return
    const nextTooltip = element.querySelector<HTMLElement>('.vjs-mouse-display .vjs-time-tooltip')
    const mouseDisplay = nextTooltip?.parentElement
    if (!nextTooltip || !mouseDisplay || !canvas) return
    if (tooltip !== nextTooltip) {
      labelObserver?.disconnect()
      tooltip = nextTooltip
      labelObserver = new MutationObserver(() => {
        // Video.js writes its time label in an animation frame after the pointer event.
        if (hovered && frameReady && canvas?.parentElement !== tooltip) render()
      })
      labelObserver.observe(tooltip, { childList: true })
    }
    const { displayWidth: width, displayHeight: height } = size
    tooltip.classList.add('vjs-video-storyboard-tooltip')
    tooltip.style.top = `${-(height + STORYBOARD_TOOLTIP_GAP)}px`
    tooltip.style.width = `${width}px`
    tooltip.style.height = `${height}px`
    // Clamp the measured layout box at both player edges, including after a resize.
    const bounds = element.getBoundingClientRect()
    const left = Math.max(bounds.left, Math.min(pointerX - width / 2, bounds.right - width))
    tooltip.style.left = `${left - mouseDisplay.getBoundingClientRect().left}px`
    tooltip.style.right = 'auto'
    // Video.js replaces the label's contents during mouse movement; restore only our canvas.
    tooltip.prepend(canvas)
  }

  /** Captures a completed seek without discarding the previous frame during the next one. */
  function captureFrame() {
    const size = options.getPreviewSize()
    if (!video || !canvas || !size || video.seeking || video.readyState < 2) return
    const { displayWidth: width, displayHeight: height } = size
    canvas.width = Math.max(1, Math.round(width))
    canvas.height = Math.max(1, Math.round(height))
    const context = canvas.getContext('2d')
    if (!context) return
    const scale = Math.min(canvas.width / video.videoWidth, canvas.height / video.videoHeight)
    const frameWidth = video.videoWidth * scale
    const frameHeight = video.videoHeight * scale
    context.clearRect(0, 0, canvas.width, canvas.height)
    context.fillStyle = '#000'
    context.fillRect(0, 0, canvas.width, canvas.height)
    try {
      context.drawImage(video, (canvas.width - frameWidth) / 2, (canvas.height - frameHeight) / 2, frameWidth, frameHeight)
    } catch {
      frameReady = false
      hide()
      return
    }
    frameReady = true
    render()
  }

  /** Seeks to the most recent hover position, coalescing requests while a seek is in progress. */
  function seek() {
    const element = video
    if (!element || element.readyState < 1 || !Number.isFinite(element.duration) || element.duration <= 0) return
    const time = Math.min(targetTime, Math.max(0, element.duration - 0.001))
    if (element.seeking) return
    if (Math.abs(element.currentTime - time) > 0.02) {
      element.currentTime = time
    } else if (element.readyState >= 2) {
      captureFrame()
    }
  }

  /** Creates the preview element lazily on the first hover; it is never played or unmuted. */
  function load() {
    if (video || !preview) return
    const element = document.createElement('video')
    const controller = new AbortController()
    video = element
    events = controller
    canvas = document.createElement('canvas')
    canvas.className = 'vjs-video-storyboard-frame'
    canvas.setAttribute('aria-hidden', 'true')
    element.muted = true
    element.playsInline = true
    element.preload = 'metadata'
    const loaded = () => {
      if (video !== element) return
      publishDimensions(element)
      captureFrame()
      seek()
    }
    element.addEventListener('loadedmetadata', loaded, { signal: controller.signal })
    element.addEventListener('loadeddata', loaded, { signal: controller.signal })
    element.addEventListener('seeked', () => {
      if (video !== element) return
      captureFrame()
      seek()
    }, { signal: controller.signal })
    element.addEventListener('error', () => {
      if (video !== element) return
      frameReady = false
      hide()
      options.onDimensions(null)
    }, { signal: controller.signal })
    element.src = preview.url
    element.load()
  }

  /**
   * Registers hover events once per player, leaving playback and seeking to Video.js.
   * @param player Player owning the progress bar and time tooltip.
   */
  function attach(player: VideoJsPlayer) {
    detach?.()
    const element = player.el()
    const progress = element?.querySelector<HTMLElement>('.vjs-progress-control')
    if (!element || !progress) return
    const move = (event: MouseEvent) => {
      if (!preview) return
      const bounds = element.querySelector('.vjs-progress-holder')?.getBoundingClientRect()
      const duration = player.duration()
      if (!bounds || bounds.width <= 0 || !Number.isFinite(duration) || !duration || duration <= 0) return
      hovered = true
      pointerX = event.clientX
      targetTime = Math.max(0, Math.min(1, (event.clientX - bounds.left) / bounds.width)) * duration
      load()
      const current = generation
      queueMicrotask(() => {
        if (current === generation && hovered) {
          render()
          seek()
        }
      })
    }
    const leave = () => { hovered = false; hide() }
    progress.addEventListener('mousemove', move)
    progress.addEventListener('mouseleave', leave)
    detach = () => {
      progress.removeEventListener('mousemove', move)
      progress.removeEventListener('mouseleave', leave)
    }
  }

  /**
   * Replaces source metadata after the caller has resolved image storyboard precedence.
   * @param value Seekable preview metadata, or null when an image storyboard is available.
   */
  function configure(value: EntryPlayerVideoStoryboard | null) {
    reset()
    preview = value
  }

  /** Releases all media resources and event listeners when the player is disposed. */
  function dispose() {
    reset()
    detach?.()
    detach = null
  }

  return { attach, configure, reset, render, dispose }
}
