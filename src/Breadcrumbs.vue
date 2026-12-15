<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ChevronRight, Ellipsis, Folder } from '@lucide/vue'
import ScrollArea from './ScrollArea.vue'

const props = defineProps<{ path: string }>()
const emit = defineEmits<{ select: [path: string] }>()
const parts = computed(() => {
  let path = ''
  return props.path
    .split('/')
    .filter(Boolean)
    .map((name) => {
      path += '/' + name
      return { name, path }
    })
})
const trail = ref<HTMLElement>()
const measure = ref<HTMLElement>()
const toggle = ref<HTMLButtonElement>()
const expanded = ref(false)
const hidden = ref(0)
let observer: ResizeObserver

// Measure full labels independently of the truncated row, keeping as much of the tail as fits.
function fit() {
  if (!trail.value || !measure.value) return
  const [root, more, ...widths] = Array.from(
    measure.value.children,
    (element) => element.getBoundingClientRect().width,
  )
  const available = trail.value.getBoundingClientRect().width - root
  let total = widths.reduce((sum, width) => sum + width, 0)
  let count = 0
  if (total > available) {
    while (total + more > available && count < widths.length - 1) {
      total -= widths[count++]
    }
  }
  hidden.value = count
  if (!count) expanded.value = false
}
function select(path: string) {
  expanded.value = false
  emit('select', path)
}
function outside(e: Event) {
  if (!trail.value?.contains(e.target as Node)) expanded.value = false
}
function close() {
  expanded.value = false
  toggle.value?.focus()
}
watch(
  () => props.path,
  () => {
    expanded.value = false
    fit()
  },
  { flush: 'post' },
)
onMounted(() => {
  observer = new ResizeObserver(fit)
  observer.observe(trail.value!)
  observer.observe(measure.value!)
  document.addEventListener('pointerdown', outside)
  document.addEventListener('focusin', outside)
  fit()
})
onBeforeUnmount(() => {
  observer.disconnect()
  document.removeEventListener('pointerdown', outside)
  document.removeEventListener('focusin', outside)
})
</script>

<template>
  <div ref="trail" role="navigation" aria-label="快照路径" class="grow trail" @keydown.esc="close">
    <button
      class="text root"
      :aria-current="!parts.length ? 'location' : undefined"
      @click="select('/')"
    >
      根目录
    </button>
    <div v-if="hidden" class="segment">
      <ChevronRight />
      <button
        ref="toggle"
        class="more"
        aria-label="显示上级目录"
        :aria-expanded="expanded"
        @click="expanded = !expanded"
      >
        <Ellipsis />
      </button>
    </div>
    <ScrollArea v-if="expanded" class="ancestors">
      <button
        v-for="part in parts.slice(0, hidden)"
        :key="part.path"
        :title="part.path"
        @click="select(part.path)"
      >
        <Folder /><span>{{ part.name }}</span>
      </button>
    </ScrollArea>
    <div
      v-for="part in parts.slice(hidden)"
      :key="part.path"
      class="segment"
      :class="{ current: part.path === path }"
    >
      <ChevronRight />
      <button
        :title="part.path"
        :aria-current="part.path === path ? 'location' : undefined"
        @click="select(part.path)"
      >
        <span>{{ part.name }}</span>
      </button>
    </div>
    <div class="sizer" aria-hidden="true">
      <div ref="measure">
        <span class="text root">根目录</span>
        <span class="segment"><ChevronRight /><span class="more" /></span>
        <span
          v-for="part in parts"
          :key="part.path"
          class="segment"
          :class="{ current: part.path === path }"
          ><ChevronRight />{{ part.name }}</span
        >
      </div>
    </div>
  </div>
</template>

<style scoped>
.trail,
.sizer > div,
.segment {
  display: flex;
  align-items: center;
  white-space: nowrap;
}
.trail {
  position: relative;
  color: var(--secondary);
}
.sizer {
  position: absolute;
  overflow: hidden;
  visibility: hidden;
  width: 0;
  height: 0;
}
.sizer > div {
  width: max-content;
}
.segment,
.root {
  flex: none;
}
.sizer .segment {
  white-space: pre;
}
.segment > svg {
  width: 14px;
  color: var(--muted);
  margin: 0 5px;
}
.current {
  flex: 0 1 auto;
  min-width: 0;
  font-weight: 550;
  color: var(--fg);
}
.trail button {
  height: 28px;
}
.trail button:hover {
  color: var(--accent);
}
.trail button span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: pre;
}
.more {
  width: 30px;
  border-radius: 7px;
  background: var(--hover);
}
.more[aria-expanded='true'] {
  background: var(--soft);
  color: var(--accent);
}
.ancestors {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  width: min(330px, 100%);
  max-height: min(36vh, 280px);
  z-index: 2;
  white-space: normal;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
  box-shadow: 0 8px 28px #07162126;
}
.ancestors :deep(.scroll-body) {
  padding: 5px;
}
.ancestors button {
  display: flex;
  height: 34px;
  width: 100%;
  justify-content: flex-start;
  padding: 0 16px 0 12px;
  border-radius: 6px;
}
.ancestors button:hover,
.ancestors button:focus-visible {
  background: var(--soft);
  outline-offset: -2px;
}
.ancestors svg {
  width: 16px;
  color: var(--accent);
}
</style>
