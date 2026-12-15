<script setup lang="ts">
import { ref, computed } from 'vue'
import {
  Search,
  Folder,
  File,
  ChevronRight,
  ArrowLeft,
  RotateCcw,
  Layers,
  Archive,
  FolderOpen,
  Link2,
} from '@lucide/vue'
import {
  snapshots,
  list,
  requestRestore,
  date,
  size,
  page,
  basename,
  type Snapshot,
  type Entry,
} from './store'

const query = ref('')
const current = ref<Snapshot>()
const directory = ref('')
const entries = ref<Entry[]>([])
const match = (text: string) => text.toLowerCase().includes(query.value.trim().toLowerCase())
const results = computed(() =>
  snapshots.value.filter((s) =>
    match([s.id, s.hostname, ...s.paths, ...(s.tags ?? []), date(s.time)].join(' ')),
  ),
)
const files = computed(() => entries.value.filter((entry) => match(entry.name)))
const crumbs = computed(() => directory.value.split('/').filter(Boolean))
function browse(s: Snapshot, path = '/') {
  list(s.id, path, (data) => {
    query.value = ''
    current.value = s
    directory.value = path
    entries.value = data.sort(
      (a, b) => Number(b.type === 'dir') - Number(a.type === 'dir') || a.name.localeCompare(b.name),
    )
  })
}
function showSnapshot(s: Snapshot) {
  // Start from the actual root. Existing repositories may also contain single-file backups.
  browse(s)
}
function backToList() {
  current.value = undefined
  query.value = ''
}
function go(level: number) {
  if (current.value) browse(current.value, '/' + crumbs.value.slice(0, level).join('/'))
}
</script>
<template>
  <section v-if="current">
    <div class="section-head">
      <button class="button" @click="backToList"><ArrowLeft />全部快照</button>
      <code>{{ current.short_id }}</code
      ><span>{{ date(current.time) }}</span>
      <button class="button primary right" @click="requestRestore(current.id, directory)">
        <RotateCcw />{{ directory === '/' ? '恢复整个快照' : '恢复此文件夹' }}
      </button>
    </div>
    <div class="card">
      <div class="row crumbs">
        <div class="grow trail">
          <button class="text" @click="go(0)">根目录</button>
          <template v-for="(c, i) in crumbs" :key="i"
            ><ChevronRight /><button @click="go(i + 1)">{{ c }}</button></template
          >
        </div>
        <label class="search"
          ><Search /><input type="search" v-model="query" placeholder="搜索当前目录"
        /></label>
      </div>
      <div class="row" v-for="file in files" :key="file.path">
        <button v-if="file.type === 'dir'" class="grow row-link" @click="browse(current, file.path)">
          <Folder class="accent" /><strong>{{ file.name }}</strong
          ><ChevronRight />
        </button>
        <div v-else class="grow row-link">
          <component :is="file.type === 'symlink' ? Link2 : File" /><strong>{{ file.name }}</strong>
        </div>
        <span class="muted">{{ size(file.size) }}</span>
        <span class="muted">{{ date(file.mtime) }}</span>
        <button class="icon-button" title="恢复此项" @click="requestRestore(current.id, file.path)">
          <RotateCcw />
        </button>
      </div>
      <div v-if="!files.length" class="empty">{{ query ? '未找到匹配项' : '此文件夹为空' }}</div>
    </div>
  </section>
  <section v-else-if="snapshots.length">
    <div class="section-head">
      <h2>全部快照</h2>
      <span class="muted">{{ results.length }} 个</span>
      <label class="search right"
        ><Search /><input type="search" v-model="query" placeholder="搜索路径、主机或快照 ID"
      /></label>
    </div>
    <div class="card">
      <div v-for="s in results" :key="s.id" class="row snapshot">
        <button class="grow row-link" @click="showSnapshot(s)">
          <span class="source-icon teal"><Layers /></span>
          <span class="grow"
            ><strong
              >{{ date(s.time) }} <code>{{ s.short_id }}</code></strong
            >
            <small :title="s.paths.join('\n')"
              >{{ s.hostname }} · {{ s.paths.map(basename).join('、') }}</small
            ></span
          >
        </button>
        <span class="muted">{{ size(s.summary?.total_bytes_processed) }}</span>
        <button class="text" @click="showSnapshot(s)"><FolderOpen />浏览</button>
        <button class="button" @click="requestRestore(s.id)"><RotateCcw />恢复</button>
      </div>
      <div v-if="!results.length" class="empty">未找到匹配的快照</div>
    </div>
  </section>
  <div v-else class="empty card">
    <Archive />
    <h2>还没有快照</h2>
    <p>完成首次备份后，就可以在这里浏览和恢复文件。</p>
    <button class="button primary" @click="page = 'overview'">选择备份来源</button>
  </div>
</template>
