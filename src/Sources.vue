<script setup lang="ts">
import { computed } from 'vue'
import { FolderPlus, Monitor, FileText, Image, ArrowDownToLine, Folder, X, Check } from '@lucide/vue'
import { addSources, removeSource, paths, sources, pretty, basename, info } from './store'

const all = computed(
  () => paths.value.length > 0 && paths.value.every((p) => sources.value.selected.includes(p)),
)
const icons = {
  Desktop: [Monitor, '桌面', 'blue'],
  Documents: [FileText, '文稿', 'purple'],
  Pictures: [Image, '图片', 'amber'],
  Downloads: [ArrowDownToLine, '下载', 'teal'],
} as const
function details(path: string) {
  const name = basename(path)
  return info.value.sources.includes(path) && name in icons
    ? icons[name as keyof typeof icons]
    : ([Folder, name, 'blue'] as const)
}
</script>

<template>
  <section>
    <div class="section-head">
      <h2>备份来源</h2>
      <span class="muted">已选 {{ sources.selected.length }} 项</span>
      <button class="button right" @click="addSources"><FolderPlus />添加文件夹</button>
    </div>
    <div class="card sources">
      <label class="source" v-for="path in paths" :key="path">
        <span class="source-icon" :class="details(path)[2]"><component :is="details(path)[0]" /></span>
        <span class="grow">
          <strong>{{ details(path)[1] }}</strong>
          <small :title="path">{{ pretty(path) }}</small>
        </span>
        <button
          v-if="sources.extra.includes(path)"
          class="icon-button"
          title="从列表移除"
          @click.prevent="removeSource(path)"
        >
          <X />
        </button>
        <input type="checkbox" :value="path" v-model="sources.selected" />
        <span class="tick"><Check /></span>
      </label>
      <div v-if="!paths.length" class="empty">添加要备份的文件夹</div>
      <div v-else class="source-foot">
        <button class="text" @click="sources.selected = all ? [] : [...paths]">
          {{ all ? '取消全选' : '全选' }}
        </button>
        <span class="right">共 {{ paths.length }} 个文件夹</span>
      </div>
    </div>
  </section>
</template>
