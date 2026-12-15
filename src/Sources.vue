<script setup lang="ts">
import { computed } from 'vue'
import { FolderPlus, Folder, X, Check, ListFilter } from '@lucide/vue'
import {
  addSources,
  removeSource,
  paths,
  sources,
  pretty,
  basename,
  root,
  dialog,
  exclusionCount,
} from './store'

const selected = computed({
  get: () => sources.value.selected,
  set(value: string[]) {
    // Changing the backup selection must keep every listed folder.
    sources.value.extra = paths.value
    sources.value.selected = value
  },
})
const all = computed(() => paths.value.every((p) => selected.value.includes(p)))
</script>

<template>
  <section>
    <div class="section-head">
      <h2>备份来源</h2>
      <span v-if="paths.length" class="muted">已选 {{ selected.length }} 项</span>
      <button
        v-if="root"
        class="button right"
        :class="{ filtered: exclusionCount }"
        aria-label="排除规则"
        @click="dialog = 'exclusions'"
      >
        <ListFilter />排除规则<span v-if="exclusionCount" class="count">{{ exclusionCount }}</span>
      </button>
      <button v-if="paths.length" class="button" :class="{ right: !root }" @click="addSources">
        <FolderPlus />添加文件夹
      </button>
    </div>
    <button
      v-if="!paths.length"
      class="card empty add-source"
      aria-label="添加文件夹"
      @click="addSources"
    >
      <FolderPlus />
      <strong class="accent">添加文件夹</strong>
      <span class="muted">选择一个或多个要备份的文件夹</span>
    </button>
    <div v-else class="card sources">
      <div class="source" v-for="path in paths" :key="path">
        <span class="source-icon blue"><Folder /></span>
        <span class="grow">
          <strong>{{ basename(path) }}</strong>
          <small :title="path">{{ pretty(path) }}</small>
        </span>
        <button type="button" class="icon-button" title="从列表移除" @click="removeSource(path)">
          <X />
        </button>
        <label class="source-toggle">
          <input type="checkbox" :aria-label="path" :value="path" v-model="selected" />
          <span class="tick"><Check /></span>
        </label>
      </div>
      <div class="source-foot">
        <button class="text" @click="selected = all ? [] : [...paths]">
          {{ all ? '取消全选' : '全选' }}
        </button>
        <span class="right">共 {{ paths.length }} 个文件夹</span>
      </div>
    </div>
  </section>
</template>
