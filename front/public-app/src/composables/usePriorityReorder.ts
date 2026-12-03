import { nextTick, ref, type Ref } from 'vue'

/**
 * Reorders local priority rows using pointer handles or keyboard arrows.
 * @param container List whose rows expose their current data-priority-index.
 * @param count Current row count.
 * @param onMove Commits a move from one index to another.
 */
export function usePriorityReorder(
  container: Readonly<Ref<HTMLElement | null>>,
  count: () => number,
  onMove: (from: number, to: number) => void,
) {
  const sourceIndex = ref<number | null>(null)
  const targetIndex = ref<number | null>(null)
  let pointerId: number | null = null

  /** Clears a completed or cancelled pointer gesture. */
  function cancelDrag(): void {
    sourceIndex.value = null
    targetIndex.value = null
    pointerId = null
  }

  /** Starts a captured pointer gesture. @param event Pointer press. @param index Row being moved. */
  function startDrag(event: PointerEvent, index: number): void {
    if (event.button !== 0 || count() < 2) return
    const handle = event.currentTarget as HTMLButtonElement
    if (handle.matches(':disabled')) return
    event.preventDefault()
    handle.focus()
    handle.setPointerCapture(event.pointerId)
    pointerId = event.pointerId
    sourceIndex.value = index
    targetIndex.value = index
  }

  /** Tracks the row beneath the pointer within this list. @param event Captured pointer movement. */
  function updateDrag(event: PointerEvent): void {
    if (event.pointerId !== pointerId) return
    const row = document.elementFromPoint(event.clientX, event.clientY)
      ?.closest<HTMLElement>('[data-priority-index]')
    targetIndex.value = row && container.value?.contains(row)
      ? Number(row.dataset.priorityIndex) : null

    const body = container.value?.closest<HTMLElement>('.v-card-text')
    if (body) {
      const bounds = body.getBoundingClientRect()
      if (event.clientY < bounds.top + 40) body.scrollBy(0, -16)
      else if (event.clientY > bounds.bottom - 40) body.scrollBy(0, 16)
    }
  }

  /** Commits a valid move and keeps keyboard focus on its handle. @param from Original index. @param to Target index. */
  async function move(from: number, to: number): Promise<void> {
    if (from === to || to < 0 || to >= count() || from < 0 || from >= count()) return
    onMove(from, to)
    await nextTick()
    container.value?.querySelector<HTMLButtonElement>(`[data-priority-index="${to}"] [data-priority-handle]`)
      ?.focus({ preventScroll: true })
  }

  /** Commits a drop inside this list; dropping outside cancels. @param event Pointer release. */
  function finishDrag(event: PointerEvent): void {
    if (event.pointerId !== pointerId) return
    updateDrag(event)
    const from = sourceIndex.value
    const to = targetIndex.value
    cancelDrag()
    if (from !== null && to !== null) void move(from, to)
  }

  /** Offers the same ordering through a focused handle. @param event Keyboard input. @param index Focused row index. */
  function handleKeydown(event: KeyboardEvent, index: number): void {
    if (event.key === 'Escape') cancelDrag()
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
    event.preventDefault()
    void move(index, index + (event.key === 'ArrowUp' ? -1 : 1))
  }

  return { sourceIndex, targetIndex, startDrag, updateDrag, finishDrag, cancelDrag, handleKeydown }
}
