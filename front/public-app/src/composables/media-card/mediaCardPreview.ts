import { onBeforeUnmount, ref, watch } from 'vue'

/**
 * Options accepted by the media card preview boundary composable.
 */
interface UseMediaCardPreviewOptions {
  /**
   * Callback invoked when the current card should expose its preview.
   */
  onOpen: () => void
  /**
   * Callback invoked when the current card should hide its preview.
   */
  onClose: () => void
  /**
   * Callback invoked whenever the current card root element changes.
   *
   * @param element - The card root element, or null when unmounted.
   */
  onRootChange?: (element: HTMLElement | null) => void
}

/**
 * Handles the transient preview state for one interactive media card.
 *
 * @param options Preview lifecycle callbacks forwarded to the parent collection controller.
 * @returns Preview state and DOM event handlers bound to the card root.
 */
export function mediaCardPreview(options: UseMediaCardPreviewOptions) {
  /** Reference to the card root element. */
  const cardRef = ref<HTMLElement | null>(null)
  let openTimer: ReturnType<typeof setTimeout> | null = null
  let isOpen = false

  /** Cancels an opening that has not reached the shared one-second delay. */
  function cancelPendingOpen(): void {
    if (openTimer !== null) {
      clearTimeout(openTimer)
      openTimer = null
    }
  }

  watch(cardRef, (element) => {
    options.onRootChange?.(element)
  }, { immediate: true })

  onBeforeUnmount(() => {
    cancelPendingOpen()
    options.onRootChange?.(null)
  })

  /**
   * Opens the hover and focus preview after one second of sustained interaction.
   */
  function openPreview(): void {
    if (openTimer !== null || isOpen) return
    openTimer = setTimeout(() => {
      openTimer = null
      isOpen = true
      options.onOpen()
    }, 1000)
  }

  /**
   * Closes the hover preview as soon as the pointer leaves the card.
   */
  function closePreview(): void {
    cancelPendingOpen()
    isOpen = false
    options.onClose()
  }

  /**
   * Keeps the preview open while focus stays inside the current card.
   *
   * @param event - Focus transition emitted by the card container.
   */
  function handleFocusOut(event: FocusEvent): void {
    const nextTarget = event.relatedTarget as Node | null

    if (nextTarget && cardRef.value?.contains(nextTarget)) {
      return
    }

    closePreview()
  }

  return {
    cardRef,
    openPreview,
    closePreview,
    handleFocusOut,
  }
}
