import { t } from '@/i18n'
import {
  CONTROL_BAR_MENU_EDGE_PADDING_PX,
  OVERFLOW_COMPACT_CLASS,
  OVERFLOW_MENU_CLASS,
  OVERFLOW_REVEALED_CLASS,
} from './constants'
import { positionControlBarMenu } from './controls'
import type { VideoJsPlayer } from './types'

/** Secondary control exposed by the overflow menu when the control bar is too narrow. */
interface OverflowTool {
  /** Selector resolving the control inside the control bar. */
  selector: string
  /** Translation key used as the menu item label. */
  labelKey: string
  /** Material Design Icons glyph shown next to the label. */
  icon?: string
  /** Class replacing the icon font with the toolbar's own glyph or SVG. */
  iconClass?: string
  /** Whether the entry mirrors the toolbar button's label, icon and pressed state. */
  syncFromControl?: boolean
}

/** Safety margin keeping the first toolbar control fully visible before collapsing. */
const OVERFLOW_TRIGGER_MARGIN_PX = 150

/** Player events after which the toolbar must be re-measured. */
const OVERFLOW_SYNC_EVENTS = ['loadstart', 'loadedmetadata', 'loadeddata', 'durationchange', 'play']

/** Secondary controls, in the same order as their visual counterparts. */
const OVERFLOW_TOOLS: OverflowTool[] = [
  { selector: ':scope > .vjs-episode-autoplay-menu', labelKey: 'player.autoplayMenu.autoplay', icon: 'play' },
  { selector: ':scope > .vjs-chapter-menu', labelKey: 'player.chapterMenu.label', icon: 'bookmark-outline' },
  { selector: ':scope > .vjs-playback-rate', labelKey: 'player.playbackRate.label', icon: 'speedometer' },
  {
    selector: ':scope > .vjs-audio-button',
    labelKey: 'player.controls.audioTrack',
    iconClass: 'vjs-icon-audio',
  },
  {
    selector: ':scope > .vjs-variant-menu:not(.vjs-quality-menu-button)',
    labelKey: 'player.streamLanguage',
    iconClass: 'vjs-icon-audio',
  },
  {
    selector: ':scope > .vjs-subs-caps-button',
    labelKey: 'player.controls.subtitles',
    iconClass: 'vjs-overflow-icon-subtitles',
  },
  {
    selector: ':scope > .vjs-quality-menu-wrapper, :scope > .vjs-quality-menu-button',
    labelKey: 'player.streamQuality',
    iconClass: 'vjs-icon-cog',
  },
  { selector: ':scope > .vjs-server-menu', labelKey: 'player.serverMenu.label', icon: 'server' },
  { selector: ':scope > .vjs-download-menu', labelKey: 'player.downloadMenu.label', icon: 'download' },
  {
    selector: ':scope > .vjs-cinema-control',
    labelKey: 'player.controls.cinema',
    icon: 'arrow-expand-horizontal',
    syncFromControl: true,
  },
  {
    selector: ':scope > .vjs-picture-in-picture-control',
    labelKey: 'player.controls.pictureInPicture',
    icon: 'picture-in-picture-bottom-right',
  },
]

/** Controls that stay visible in the toolbar next to the overflow button. */
const ALWAYS_VISIBLE_CONTROLS = ['.vjs-fullscreen-control']

/**
 * Creates a decorative icon, reusing the toolbar glyph when one is declared.
 * @param name Material Design Icons glyph name.
 * @param iconClass Class replacing the icon font with a toolbar glyph or SVG.
 */
function createIcon(name?: string, iconClass?: string): HTMLSpanElement {
  const icon = document.createElement('span')
  icon.className = iconClass ?? `mdi mdi-${name ?? ''}`
  icon.setAttribute('aria-hidden', 'true')
  return icon
}

/**
 * Installs the responsive overflow menu for the secondary control-bar group.
 *
 * When the expanded controls no longer fit, the secondary group is hidden and a
 * single vertical-dots button takes its place. Each menu entry temporarily
 * reveals its control so native and custom popups keep their own behavior.
 *
 * @param player Video.js player owning the control bar.
 * @returns A label refresher, or null when the player has no control bar.
 */
export function installOverflowMenu(player: VideoJsPlayer): (() => void) | null {
  const candidatePlayer = player.el()
  const candidateBar = candidatePlayer?.querySelector<HTMLElement>('.vjs-control-bar')
  if (!(candidatePlayer instanceof HTMLElement) || !(candidateBar instanceof HTMLElement)) return null
  const playerRoot: HTMLElement = candidatePlayer
  const controlBar: HTMLElement = candidateBar

  const wrapper = document.createElement('div')
  wrapper.className = `vjs-menu-button vjs-menu-button-popup ${OVERFLOW_MENU_CLASS}`
  wrapper.dataset.menuAlignment = 'right'
  wrapper.dataset.menuEdgePadding = String(CONTROL_BAR_MENU_EDGE_PADDING_PX)
  const toggle = document.createElement('button')
  toggle.type = 'button'
  toggle.className = 'vjs-control vjs-button vjs-overflow-toggle'
  toggle.setAttribute('aria-haspopup', 'menu')
  toggle.setAttribute('aria-expanded', 'false')
  toggle.append(createIcon('dots-vertical'))

  const popup = document.createElement('div')
  popup.className = 'vjs-menu'
  const content = document.createElement('div')
  content.className = 'vjs-menu-content'
  content.setAttribute('role', 'menu')
  popup.append(content)
  wrapper.append(toggle, popup)
  controlBar.append(wrapper)

  const listeners = new AbortController()
  const listenerOptions = { signal: listeners.signal }
  const nativeDisplays = new WeakMap<HTMLElement, string>()
  const revealedInlines = new WeakMap<HTMLElement, string>()
  const revealedButtons = new WeakMap<HTMLElement, { opacity: string; pointerEvents: string }>()
  let revealed: HTMLElement | null = null
  let revealedButton: HTMLElement | null = null
  let revealFrame: number | null = null
  let syncFrame: number | null = null
  let compact = false
  let rendering = false

  /** Updates the localized name of the trigger and of its menu. */
  function refreshLabel() {
    const label = t('player.overflowMenu.label')
    toggle.title = label
    toggle.setAttribute('aria-label', label)
    content.setAttribute('aria-label', label)
  }

  /**
   * Resolves controls visible in the expanded toolbar, using the same
   * conditions as the toolbar itself (hidden attribute, Video.js state and
   * display rules). The caller must have removed the compact class first.
   * @returns Descriptor/element pairs for the visible secondary controls.
   */
  function readTools(): Array<{ tool: OverflowTool; element: HTMLElement }> {
    const found: Array<{ tool: OverflowTool; element: HTMLElement }> = []
    const seen = new Set<HTMLElement>()
    for (const tool of OVERFLOW_TOOLS) {
      const elements = Array.from(controlBar.querySelectorAll<HTMLElement>(tool.selector))
      const element = elements.find((candidate) => {
        if (seen.has(candidate) || candidate.hidden || candidate.style.display === 'none') return false
        if (candidate.classList.contains('vjs-hidden')) return false
        const button = candidate.querySelector<HTMLElement>(':scope > button') ?? candidate
        if (button.hidden || button.style.display === 'none' || button.classList.contains('vjs-hidden')) return false
        const wrapperStyle = window.getComputedStyle(candidate)
        const buttonStyle = window.getComputedStyle(button)
        return wrapperStyle.display !== 'none' && wrapperStyle.visibility !== 'hidden'
          && buttonStyle.display !== 'none' && buttonStyle.visibility !== 'hidden'
      })
      if (!element) continue
      seen.add(element)
      found.push({ tool, element })
    }
    return found
  }

  /**
   * Resolves the tools available for the overflow menu, measuring their
   * visibility with the compact layout temporarily lifted.
   * @returns Descriptor/element pairs for the visible secondary controls.
   */
  function findTools(): Array<{ tool: OverflowTool; element: HTMLElement }> {
    if (!compact) return readTools()
    playerRoot.classList.remove(OVERFLOW_COMPACT_CLASS)
    const tools = readTools()
    playerRoot.classList.add(OVERFLOW_COMPACT_CLASS)
    return tools
  }

  /**
   * Closes the popup, optionally returning keyboard focus to its button.
   * @param restoreFocus Whether focus should return to the trigger.
   */
  function close(restoreFocus = false) {
    popup.classList.remove('vjs-lock-showing')
    toggle.setAttribute('aria-expanded', 'false')
    if (restoreFocus) toggle.focus()
  }

  /**
   * Restores a saved inline property on an element.
   * @param element Element whose inline value should be restored.
   * @param property CSS property name.
   * @param values Map holding the saved inline values.
   */
  function restoreInline(element: HTMLElement, property: string, values: WeakMap<HTMLElement, string>) {
    const previous = values.get(element) ?? ''
    if (previous) element.style.setProperty(property, previous)
    else element.style.removeProperty(property)
    values.delete(element)
  }

  /** Restores a revealed control to its compact visibility. */
  function clearReveal() {
    if (revealFrame !== null) {
      window.cancelAnimationFrame(revealFrame)
      revealFrame = null
    }
    if (!revealed) return
    if (revealedButton) {
      const previous = revealedButtons.get(revealedButton)
      if (previous) {
        if (previous.opacity) revealedButton.style.setProperty('opacity', previous.opacity)
        else revealedButton.style.removeProperty('opacity')
        if (previous.pointerEvents) revealedButton.style.setProperty('pointer-events', previous.pointerEvents)
        else revealedButton.style.removeProperty('pointer-events')
      }
      revealedButtons.delete(revealedButton)
      revealedButton = null
    }
    restoreInline(revealed, 'display', revealedInlines)
    revealed.classList.remove(OVERFLOW_REVEALED_CLASS)
    revealed = null
  }

  /**
   * Shows a compacted control's menu without exposing its button in the bar.
   * The control stays laid out for popup positioning; only its toggle fades out.
   * @param element ControlBar control backing the activated menu entry.
   */
  function reveal(element: HTMLElement) {
    clearReveal()
    revealedInlines.set(element, element.style.getPropertyValue('display'))
    element.style.setProperty('display', nativeDisplays.get(element) ?? 'flex', 'important')
    const button = element.querySelector<HTMLElement>(':scope > button')
    if (button) {
      revealedButtons.set(button, {
        opacity: button.style.getPropertyValue('opacity'),
        pointerEvents: button.style.getPropertyValue('pointer-events'),
      })
      button.style.setProperty('opacity', '0', 'important')
      button.style.setProperty('pointer-events', 'none', 'important')
      revealedButton = button
    }
    element.classList.add(OVERFLOW_REVEALED_CLASS)
    revealed = element
  }

  /**
   * Re-times the reveal cleanup after the revealed control's popup closes.
   * @param element Revealed control owning the popup.
   */
  function watchRevealedMenu(element: HTMLElement) {
    if (element.querySelector('.vjs-lock-showing')) {
      revealFrame = window.requestAnimationFrame(() => watchRevealedMenu(element))
      return
    }
    clearReveal()
  }

  /**
   * Activates the control behind a menu entry, then restores compact layout.
   *
   * The originating click is stopped before it reaches the document: the
   * chapter and episode autoplay menus register an outside-click listener
   * while opening, and would otherwise close themselves on that same click.
   *
   * @param element ControlBar control backing the activated menu entry.
   * @param event Click that activated the menu entry.
   */
  function activate(element: HTMLElement, event: MouseEvent) {
    event.stopPropagation()
    close()
    reveal(element)
    const button = element.querySelector<HTMLElement>(':scope > button')
      ?? element.querySelector<HTMLElement>('button')
      ?? element
    button.click()
    revealFrame = window.requestAnimationFrame(() => watchRevealedMenu(element))
  }

  /**
   * Renders the visible secondary controls and focuses the requested entry.
   * @param focus Index of the entry to focus, negative for the last one.
   */
  function render(focus: number) {
    rendering = true
    content.replaceChildren()
    for (const { tool, element } of findTools()) {
      const item = document.createElement('button')
      item.type = 'button'
      item.className = 'vjs-overflow-item'
      item.setAttribute('role', 'menuitem')
      item.tabIndex = -1
      const label = document.createElement('span')
      let labelText = t(tool.labelKey)
      let iconClass = tool.iconClass
      if (tool.syncFromControl) {
        const controlButton = element.querySelector<HTMLElement>(':scope > button') ?? element
        labelText = controlButton.getAttribute('aria-label') ?? labelText
        iconClass = controlButton.firstElementChild?.className || iconClass
        const pressed = controlButton.getAttribute('aria-pressed')
        if (pressed !== null) {
          item.setAttribute('role', 'menuitemcheckbox')
          item.setAttribute('aria-checked', pressed)
        }
      }
      label.textContent = labelText
      item.append(createIcon(tool.icon, iconClass), label)
      item.addEventListener('click', (event) => activate(element, event))
      content.append(item)
    }
    popup.classList.add('vjs-lock-showing')
    toggle.setAttribute('aria-expanded', 'true')
    content.style.maxWidth = `${Math.max(0, playerRoot.clientWidth - (CONTROL_BAR_MENU_EDGE_PADDING_PX * 2))}px`
    content.style.width = ''
    positionControlBarMenu(playerRoot, wrapper, 'right', CONTROL_BAR_MENU_EDGE_PADDING_PX)
    const buttons = [...content.querySelectorAll<HTMLButtonElement>('button')]
    buttons[focus < 0 ? buttons.length - 1 : focus]?.focus()
    rendering = false
  }

  /** Opens the overflow menu with the first or last entry focused. */
  function open(last = false) {
    if (findTools().length === 0) return
    render(last ? -1 : 0)
  }

  /**
   * Compares the width of the in-flow toolbar controls with the available bar
   * width. Popups and absolutely positioned overlays are excluded so only real
   * controls can trigger the compact layout.
   * @returns Whether the expanded toolbar needs to be collapsed.
   */
  function needsCompactLayout(): boolean {
    const barStyles = window.getComputedStyle(controlBar)
    const availableWidth = controlBar.clientWidth
      - Number.parseFloat(barStyles.paddingLeft)
      - Number.parseFloat(barStyles.paddingRight)
    const gap = Number.parseFloat(barStyles.columnGap) || 0
    const controls = Array.from(controlBar.children).filter((child) => {
      if (child === wrapper || child.classList.contains('arachnea-videojs-div-control')) return false
      if (ALWAYS_VISIBLE_CONTROLS.some((selector) => child.matches(selector))) return false
      const style = window.getComputedStyle(child)
      return style.position !== 'absolute' && style.display !== 'none'
    })
    const requiredWidth = controls.reduce((total, child) =>
      total + child.getBoundingClientRect().width, 0)
      + (Math.max(0, controls.length - 1) * gap)
    return requiredWidth + OVERFLOW_TRIGGER_MARGIN_PX > availableWidth + 1
  }

  /** Measures the expanded toolbar and switches to compact layout on overflow. */
  function syncCompactState() {
    if (listeners.signal.aborted) return
    clearReveal()
    playerRoot.classList.remove(OVERFLOW_COMPACT_CLASS)
    const tools = readTools()
    const overflows = needsCompactLayout()
    compact = overflows
    playerRoot.classList.toggle(OVERFLOW_COMPACT_CLASS, overflows)
    wrapper.hidden = !overflows || tools.length === 0
    if (!overflows) {
      close()
      clearReveal()
    }
  }

  /** Schedules an overflow measurement after the next layout pass. */
  function scheduleSync() {
    if (syncFrame !== null) window.cancelAnimationFrame(syncFrame)
    syncFrame = window.requestAnimationFrame(() => {
      syncFrame = null
      syncCompactState()
    })
  }

  for (const tool of OVERFLOW_TOOLS) {
    for (const element of Array.from(controlBar.querySelectorAll<HTMLElement>(tool.selector))) {
      const display = window.getComputedStyle(element).display
      if (display !== 'none') nativeDisplays.set(element, display)
    }
  }

  toggle.addEventListener('click', () => {
    if (toggle.getAttribute('aria-expanded') === 'true') close(true)
    else open()
  })
  /** Refreshes an open menu so a toggled layout switch shows its current state. */
  function refreshOpenMenu() {
    if (toggle.getAttribute('aria-expanded') === 'true') render(0)
  }

  player.on('modechange', refreshOpenMenu)
  wrapper.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && toggle.getAttribute('aria-expanded') === 'true') {
      event.preventDefault()
      event.stopPropagation()
      close(true)
      return
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
    const items = [...content.querySelectorAll<HTMLButtonElement>('button')]
    const current = items.indexOf(document.activeElement as HTMLButtonElement)
    if (current < 0 && event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
    event.preventDefault()
    event.stopPropagation()
    if (current < 0) {
      open(event.key === 'ArrowUp')
      return
    }
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1
      : (current + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length
    items[next]?.focus()
  })
  wrapper.addEventListener('focusout', (event) => {
    if (!rendering && !wrapper.contains(event.relatedTarget as Node | null)) close()
  })
  document.addEventListener('pointerdown', (event) => {
    const target = event.target as Node
    if (!wrapper.contains(target)) close()
    if (revealed && !revealed.contains(target)) clearReveal()
  }, listenerOptions)
  player.on('userinactive', () => {
    close()
    clearReveal()
  })
  player.on(OVERFLOW_SYNC_EVENTS, scheduleSync)

  const resizeObserver = typeof ResizeObserver !== 'undefined'
    ? new ResizeObserver(scheduleSync)
    : null
  resizeObserver?.observe(playerRoot)

  player.on('dispose', () => {
    listeners.abort()
    player.off(OVERFLOW_SYNC_EVENTS, scheduleSync)
    player.off('modechange', refreshOpenMenu)
    if (syncFrame !== null) window.cancelAnimationFrame(syncFrame)
    resizeObserver?.disconnect()
    clearReveal()
    playerRoot.classList.remove(OVERFLOW_COMPACT_CLASS)
    wrapper.remove()
  })

  refreshLabel()
  syncCompactState()
  return refreshLabel
}
