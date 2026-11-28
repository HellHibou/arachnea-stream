import type { EntryPlayerServerLanguage, EntryPlayerServerOption } from '@/composables/entry-details/entryVideoPlayer'
import { t } from '@/i18n'
import { positionControlBarMenu } from './controls'
import type { VideoJsPlayer } from './types'

/** Column headers of the server list. */
const AUDIO_HEADER = '🎧'
const SUBTITLE_HEADER = '⌨'
/** Placeholder used when a server declares no language for a column. */
const NO_LANGUAGE = '—'

/**
 * Formats one compact flag/code language value shown in the server list.
 *
 * @param language Language value prepared by the entry player selection.
 * @returns Flag followed by the two-letter code, or the code alone.
 */
function formatLanguageValue(language: EntryPlayerServerLanguage): string {
  return language.flag ? `${language.flag} ${language.code}` : language.code
}

/**
 * Creates a table cell with the given text content.
 *
 * @param className Class identifying the column.
 * @param text Text displayed in the cell.
 * @returns The created cell.
 */
function createCell(className: string, text: string): HTMLSpanElement {
  const cell = document.createElement('span')
  cell.className = className
  cell.textContent = text
  return cell
}

/**
 * Adds a server picker popup to the Video.js control bar for this player instance.
 *
 * @param player Video.js player owning the control bar.
 * @param getOptions Reader for the sorted server rows.
 * @param getActiveId Reader for the currently active server identifier.
 * @param onSelect Invoked with the identifier of the server chosen by the user.
 * @returns Refresh handle, or null when the control bar is unavailable.
 */
export function installServerMenu(
  player: VideoJsPlayer,
  getOptions: () => EntryPlayerServerOption[],
  getActiveId: () => string | null,
  onSelect: (playerId: string) => void,
): { refresh: () => void } | null {
  const rawPlayerElement = player.el()
  const rawControlBar = rawPlayerElement?.querySelector('.vjs-control-bar')
  if (!(rawPlayerElement instanceof HTMLElement) || !(rawControlBar instanceof HTMLElement)) return null
  const playerElement: HTMLElement = rawPlayerElement
  const controlBar: HTMLElement = rawControlBar

  const wrapper = document.createElement('div')
  wrapper.className = 'vjs-menu-button vjs-menu-button-popup vjs-server-menu'
  wrapper.dataset.menuAlignment = 'right'
  const toggle = document.createElement('button')
  toggle.type = 'button'
  toggle.className = 'vjs-control vjs-button vjs-server-toggle'
  toggle.setAttribute('aria-haspopup', 'menu')
  toggle.setAttribute('aria-expanded', 'false')
  const icon = document.createElement('span')
  icon.className = 'mdi mdi-server'
  icon.setAttribute('aria-hidden', 'true')
  toggle.append(icon)

  const popup = document.createElement('div')
  popup.className = 'vjs-menu'
  const content = document.createElement('div')
  content.className = 'vjs-menu-content'
  content.setAttribute('role', 'menu')
  popup.append(content)
  wrapper.append(toggle, popup)
  controlBar.insertBefore(
    wrapper,
    controlBar.querySelector('.vjs-download-menu, .vjs-cinema-control, .vjs-picture-in-picture-control, .vjs-fullscreen-control'),
  )

  const listeners = new AbortController()
  const listenerOptions = { signal: listeners.signal }
  let rendering = false

  /** Updates the localized accessible name of the control and its menu. */
  function refreshLabel() {
    const label = t('player.serverMenu.label')
    toggle.title = label
    toggle.setAttribute('aria-label', label)
    content.setAttribute('aria-label', label)
  }

  /**
   * Hides the popup and optionally returns focus to its toggle.
   *
   * @param restoreFocus Whether focus should return to the control.
   */
  function close(restoreFocus = false) {
    popup.classList.remove('vjs-lock-showing')
    toggle.setAttribute('aria-expanded', 'false')
    if (restoreFocus) toggle.focus()
  }

  /**
   * Renders the server list and focuses the requested row.
   *
   * @param options Server rows to display.
   * @param focusIndex Index of the row to focus first.
   */
  function render(options: EntryPlayerServerOption[], focusIndex: number) {
    rendering = true
    content.replaceChildren()

    const header = document.createElement('div')
    header.className = 'vjs-server-menu-header'
    header.setAttribute('aria-hidden', 'true')
    header.append(
      createCell('vjs-server-menu-header__name', t('player.serverMenu.name')),
      createCell('vjs-server-menu-header__audio', AUDIO_HEADER),
      createCell('vjs-server-menu-header__subtitles', SUBTITLE_HEADER),
    )
    content.append(header)

    const activeId = getActiveId()
    options.forEach((option) => {
      const button = document.createElement('button')
      button.type = 'button'
      button.className = 'vjs-server-item'
      button.setAttribute('role', 'menuitemradio')
      button.tabIndex = -1
      if (option.id === activeId) {
        button.classList.add('vjs-selected')
        button.setAttribute('aria-checked', 'true')
      } else {
        button.setAttribute('aria-checked', 'false')
      }
      button.append(
        createCell('vjs-server-item__name', option.label),
        createCell('vjs-server-item__audio', formatLanguageValue(option.audio)),
        createCell(
          'vjs-server-item__subtitles',
          option.subtitles.length ? option.subtitles.map(formatLanguageValue).join(' · ') : NO_LANGUAGE,
        ),
      )
      button.addEventListener('click', () => {
        onSelect(option.id)
        close(true)
      })
      content.append(button)
    })

    content.style.maxHeight = `${Math.max(0, playerElement.clientHeight - controlBar.clientHeight - 8)}px`
    content.style.maxWidth = `${Math.max(0, playerElement.clientWidth - 16)}px`
    popup.classList.add('vjs-lock-showing')
    toggle.setAttribute('aria-expanded', 'true')
    positionControlBarMenu(playerElement, wrapper, 'right')

    const rows = [...content.querySelectorAll<HTMLButtonElement>('.vjs-server-item')]
    ;(rows[focusIndex < 0 ? rows.length - 1 : focusIndex] ?? rows[0])?.focus()
    rendering = false
  }

  /** Synchronizes button visibility and refreshes an open menu. */
  function refresh() {
    if (listeners.signal.aborted) return
    const options = getOptions()
    wrapper.hidden = options.length < 2
    if (wrapper.hidden) {
      close()
      return
    }
    if (toggle.getAttribute('aria-expanded') === 'true') {
      render(options, Math.max(0, options.findIndex((option) => option.id === getActiveId())))
    }
  }

  /**
   * Opens the popup, focusing the active row or the last row on upward navigation.
   *
   * @param last Whether to focus the last row first.
   */
  function open(last = false) {
    const options = getOptions()
    if (options.length < 2) return
    const activeIndex = options.findIndex((option) => option.id === getActiveId())
    render(options, last ? -1 : Math.max(0, activeIndex))
  }

  toggle.addEventListener('click', () => {
    if (toggle.getAttribute('aria-expanded') === 'true') close(true)
    else open()
  })
  wrapper.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && toggle.getAttribute('aria-expanded') === 'true') {
      event.preventDefault()
      event.stopPropagation()
      close(true)
      return
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
    const rows = [...content.querySelectorAll<HTMLButtonElement>('.vjs-server-item')]
    const current = rows.indexOf(document.activeElement as HTMLButtonElement)
    if (current < 0 && event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
    event.preventDefault()
    event.stopPropagation()
    if (current < 0) {
      open(event.key === 'ArrowUp')
      return
    }
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? rows.length - 1
      : (current + (event.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length
    rows[next]?.focus()
  })
  wrapper.addEventListener('focusout', (event) => {
    if (!rendering && !wrapper.contains(event.relatedTarget as Node | null)) close()
  })
  document.addEventListener('pointerdown', (event) => {
    if (!wrapper.contains(event.target as Node)) close()
  }, listenerOptions)
  player.on('dispose', () => {
    listeners.abort()
    wrapper.remove()
  })
  refreshLabel()
  refresh()
  return { refresh }
}
