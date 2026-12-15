<script setup lang="ts">
import { computed } from 'vue'
import { FolderPlus, Folder, X, Check } from '@lucide/vue'
import { addSources, removeSource, paths, sources, pretty, basename } from './store'

const all = computed(() => paths.value.every((p) => sources.value.selected.includes(p)))
</script>

<template>
  <section>
    <div class="section-head">
      <h2>备份来源</h2>
      <template v-if="paths.length">
        <span class="muted">已选 {{ sources.selected.length }} 项</span>
        <button class="button right" @click="addSources"><FolderPlus />添加文件夹</button>
      </template>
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
      <label class="source" v-for="path in paths" :key="path">
        <span class="source-icon blue"><Folder /></span>
        <span class="grow">
          <strong>{{ basename(path) }}</strong>
          <small :title="path">{{ pretty(path) }}</small>
        </span>
        <button class="icon-button" title="从列表移除" @click.prevent="removeSource(path)">
          <X />
        </button>
        <input type="checkbox" :value="path" v-model="sources.selected" />
        <span class="tick"><Check /></span>
      </label>
      <div class="source-foot">
        <button class="text" @click="sources.selected = all ? [] : [...paths]">
          {{ all ? '取消全选' : '全选' }}
        </button>
        <span class="right">共 {{ paths.length }} 个文件夹</span>
      </div>
    </div>
  </section>
</template>
