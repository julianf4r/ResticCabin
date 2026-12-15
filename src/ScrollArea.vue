<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

type Axis = 'x' | 'y'
type Bar = { axis: Axis; length: number; position: number; ratio: number }
const viewport = ref<HTMLElement>()
const body = ref<HTMLElement>()
const bars = ref<Bar[]>([])
let observer: ResizeObserver
let drag: { id: number; offset: number } | undefined

// Keep browser scrolling for wheel, trackpad and keyboard. Only the rails are custom.
function update() {
  const el = viewport.value
  if (!el) return
  const { clientWidth: w, clientHeight: h, scrollWidth: sw, scrollHeight: sh } = el
  const next: Bar[] = []
  function add(axis: Axis, visible: number, total: number, offset: number, corner: boolean) {
    if (total <= visible || !visible) return
    const rail = visible - 8 - (corner ? 10 : 0)
    if (rail <= 8) return
    const length = Math.min(rail - 6, Math.max(26, (rail * visible) / total))
    const ratio = (rail - length) / (total - visible)
    const position = Math.max(0, Math.min(rail - length, offset * ratio))
    next.push({ axis, length, position, ratio })
  }
  add('x', w, sw, el.scrollLeft, sh > h)
  add('y', h, sh, el.scrollTop, sw > w)
  bars.value = next
}
function coordinate(e: PointerEvent, axis: Axis) {
  const track = (e.currentTarget as HTMLElement).getBoundingClientRect()
  return axis === 'y' ? e.clientY - track.top : e.clientX - track.left
}
function start(e: PointerEvent, bar: Bar) {
  if (e.button !== 0 || !e.isPrimary) return
  const track = e.currentTarget as HTMLElement
  track.setPointerCapture(e.pointerId)
  const point = coordinate(e, bar.axis)
  drag = {
    id: e.pointerId,
    offset:
      point >= bar.position && point <= bar.position + bar.length
        ? point - bar.position
        : bar.length / 2,
  }
  move(e, bar)
}
function move(e: PointerEvent, bar: Bar) {
  if (drag?.id !== e.pointerId || !viewport.value) return
  const value = (coordinate(e, bar.axis) - drag.offset) / bar.ratio
  if (bar.axis === 'y') viewport.value.scrollTop = value
  else viewport.value.scrollLeft = value
}
onMounted(() => {
  observer = new ResizeObserver(update)
  observer.observe(viewport.value!)
  observer.observe(body.value!)
})
onBeforeUnmount(() => observer.disconnect())
defineExpose({ scrollTo: (x: number, y: number) => viewport.value?.scrollTo(x, y) })
</script>

<template>
  <div class="scroll-area">
    <div
      ref="viewport"
      class="scroll-viewport"
      :tabindex="bars.length ? 0 : undefined"
      @scroll.passive="update"
    >
      <div ref="body" class="scroll-body"><slot /></div>
    </div>
    <div
      v-for="bar in bars"
      :key="bar.axis"
      aria-hidden="true"
      class="scroll-track"
      :class="[bar.axis, { both: bars.length === 2 }]"
      @pointerdown.prevent="start($event, bar)"
      @pointermove="move($event, bar)"
      @lostpointercapture="drag = undefined"
    >
      <div
        class="scroll-thumb"
        :style="
          bar.axis === 'y'
            ? { height: bar.length + 'px', transform: 'translateY(' + bar.position + 'px)' }
            : { width: bar.length + 'px', transform: 'translateX(' + bar.position + 'px)' }
        "
      />
    </div>
  </div>
</template>

<style scoped>
.scroll-area {
  display: flex;
  flex-direction: column;
  position: relative;
  min-height: 0;
  min-width: 0;
}
.scroll-viewport {
  overflow: auto;
  min-height: 0;
  flex: 1 1 auto;
  scrollbar-width: none;
}
.scroll-viewport::-webkit-scrollbar {
  display: none;
  height: 0;
  width: 0;
}
.scroll-viewport:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
.scroll-body {
  display: flow-root;
  min-width: 100%;
}
.scroll-track {
  position: absolute;
  z-index: 3;
  user-select: none;
  touch-action: none;
  border-radius: 10px;
}
.y {
  inset: 4px 0 4px auto;
  width: 12px;
}
.x {
  inset: auto 4px 0 4px;
  height: 12px;
}
.y.both {
  bottom: 14px;
}
.x.both {
  right: 14px;
}
.scroll-thumb {
  background: var(--scroll-thumb);
  border: 3px solid transparent;
  border-radius: 10px;
  background-clip: padding-box;
  height: 100%;
  width: 100%;
  transition: background-color 0.15s;
}
.scroll-track:hover .scroll-thumb {
  background-color: var(--accent);
  opacity: 0.72;
}
.scroll-track:active .scroll-thumb {
  opacity: 1;
}
</style>
