<script setup lang="ts">
import { ref, onMounted, watch } from 'vue'
import {
  LayoutDashboard,
  Layers,
  Activity,
  Settings2,
  HardDrive,
  Pencil,
  Plus,
  Sun,
  Moon,
  Monitor,
  LockKeyhole,
  FolderOpen,
  RefreshCw,
  ShieldCheck,
  CircleCheck,
  CircleAlert,
  Clock3,
  Files,
  Database,
  ArrowUpFromLine,
  ChevronRight,
  Archive,
  Trash2,
  X,
  FolderLock,
} from '@lucide/vue'
import Landscape from './Landscape.vue'
import Sources from './Sources.vue'
import ScrollArea from './ScrollArea.vue'
import Snapshots from './Snapshots.vue'
import Dialogs from './Dialogs.vue'
import {
  init,
  detecting,
  detectRestic,
  page,
  info,
  prefs,
  repositories,
  current,
  activityName,
  root,
  dialog,
  job,
  snapshots,
  sources,
  paths,
  notice,
  notify,
  repositoryName,
  pretty,
  date,
  size,
  refresh,
  check,
  lock,
  type Page,
} from './store'

const nav = [
  ['overview', '备份概览', LayoutDashboard],
  ['snapshots', '快照浏览', Layers],
  ['history', '活动记录', Activity],
  ['settings', '设置', Settings2],
] as const
const themes = [
  ['light', '浅色', Sun],
  ['dark', '深色', Moon],
  ['system', '跟随系统', Monitor],
] as const
const dialogs = ref<InstanceType<typeof Dialogs>>()
const content = ref<InstanceType<typeof ScrollArea>>()
const snapshotKey = ref(0)
watch([page, root], () => content.value?.scrollTo(0, 0))
onMounted(init)
function navigate(to: Page) {
  page.value = to
  if (to === 'snapshots') snapshotKey.value++
}
function start() {
  if (!sources.value.selected.length) {
    notify(paths.value.length ? '请先勾选要备份的文件夹' : '请先添加要备份的文件夹')
    return
  }
  dialog.value = 'backup'
}
function forget(id: string) {
  repositories.value = repositories.value.filter((repo) => repo.id !== id)
  notify('已从列表移除，磁盘上的文件保持不变')
}
</script>

<template>
  <div class="shell" :class="{ windows: info.windows }" :inert="!!job">
    <aside data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region>
        <img src="./mark.svg" alt="" draggable="false" />ResticCabin
      </div>
      <nav>
        <button
          v-for="[id, name, icon] in nav.slice(0, 3)"
          :key="id"
          :class="{ active: page === id }"
          @click="navigate(id)"
        >
          <component :is="icon" />{{ name }}
          <span v-if="id === 'snapshots' && root" class="count right">{{ snapshots.length }}</span>
        </button>
      </nav>
      <ScrollArea v-if="info.version" class="repo-list">
        <div class="eyebrow">
          本地仓库
          <button
            v-if="repositories.length"
            class="icon-button right"
            title="新建仓库"
            @click="dialogs?.open(true)"
          >
            <Plus />
          </button>
        </div>
        <button
          v-for="repo in repositories"
          :key="repo.id"
          class="repo"
          :class="{ unlocked: repo.id === current?.id }"
          :title="repo.path"
          @click="repo.id === current?.id ? navigate('overview') : dialogs?.open(false, repo)"
        >
          <HardDrive /><span>{{ repositoryName(repo) }}</span
          ><span class="dot right" v-if="repo.id === current?.id" /><LockKeyhole v-else class="right" />
        </button>
        <button class="repo add" @click="dialogs?.open(false)"><Plus />打开仓库</button>
      </ScrollArea>
      <div class="side-bottom">
        <button v-if="root" class="repo" @click="lock"><LockKeyhole />锁定仓库</button>
        <button class="repo" :class="{ active: page === 'settings' }" @click="navigate('settings')">
          <Settings2 />设置
        </button>
        <div class="version">
          <span class="dot" v-if="info.version" />Restic
          {{ info.version || (detecting ? '检测中…' : '未检测到') }}
        </div>
      </div>
    </aside>
    <main>
      <header data-tauri-drag-region>
        <h1 data-tauri-drag-region>{{ nav.find((item) => item[0] === page)?.[1] }}</h1>
        <button
          v-if="root && page !== 'history' && page !== 'settings'"
          class="icon-button right"
          title="刷新快照"
          @click="refresh"
        >
          <RefreshCw />
        </button>
        <div
          class="themes"
          :class="{ right: !root || page === 'history' || page === 'settings' }"
          role="group"
          aria-label="外观"
        >
          <button
            v-for="[id, name, icon] in themes"
            :key="id"
            :title="name"
            :aria-label="name"
            :aria-pressed="prefs.theme === id"
            @click="prefs.theme = id"
          >
            <component :is="icon" />
          </button>
        </div>
      </header>
      <ScrollArea class="scroll" ref="content">
        <div class="content">
          <template v-if="!info.version && page !== 'history'">
            <section class="hero">
              <Landscape />
              <div class="intro install" aria-live="polite">
                <div class="badge"><ShieldCheck />本地加密备份</div>
                <h2>{{ detecting ? '正在检测 Restic…' : '请先安装 Restic' }}</h2>
                <p v-if="info.windows">在 PowerShell 中运行以下命令，安装后重新检测。</p>
                <p v-else>使用 Homebrew 时，在终端运行以下命令。</p>
                <div class="buttons">
                  <code v-if="info.windows">winget install -e --id restic.restic --scope machine</code>
                  <code v-else>brew install restic</code>
                  <button class="button primary" :disabled="detecting" @click="detectRestic(true)">
                    <RefreshCw :class="{ spin: detecting }" />重新检测
                  </button>
                </div>
              </div>
            </section>
          </template>
          <template v-if="page === 'overview' && info.version">
            <section class="hero">
              <Landscape />
              <div class="intro">
                <div class="badge"><ShieldCheck />{{ root ? '仓库已解锁' : '本地加密备份' }}</div>
                <div v-if="current" class="repo-heading">
                  <h2 :title="repositoryName(current)">{{ repositoryName(current) }}</h2>
                  <button
                    class="icon-button"
                    title="重命名仓库"
                    aria-label="重命名仓库"
                    @click="dialogs?.rename(current)"
                  >
                    <Pencil />
                  </button>
                </div>
                <h2 v-else>从第一个仓库开始</h2>
                <p :title="root">
                  {{ root ? pretty(root) : '将文件备份到本机或外接硬盘，随时从快照恢复。' }}
                </p>
                <div class="buttons" v-if="!root">
                  <button class="button primary" @click="dialogs?.open(true)"><Plus />新建仓库</button>
                  <button class="button" @click="dialogs?.open(false)">
                    <FolderOpen />打开已有仓库
                  </button>
                </div>
                <div class="buttons" v-else>
                  <button class="button primary" @click="start"><ArrowUpFromLine />立即备份</button>
                  <button class="button" @click="check"><ShieldCheck />检查仓库</button>
                </div>
              </div>
            </section>
            <button class="card stats" v-if="root" @click="navigate('snapshots')">
              <span
                ><small><Clock3 />最近备份</small
                ><b>{{ snapshots.length ? date(snapshots[0].time) : '尚未备份' }}</b></span
              >
              <span
                ><small><Layers />快照总数</small><b>{{ snapshots.length }}</b></span
              >
              <span
                ><small><Files />最近文件数</small
                ><b>{{ snapshots[0]?.summary?.total_files_processed?.toLocaleString() ?? '—' }}</b></span
              >
              <span
                ><small><Database />最近备份大小</small
                ><b>{{ size(snapshots[0]?.summary?.total_bytes_processed) }}</b></span
              >
              <ChevronRight />
            </button>
          </template>
          <Sources v-if="page === 'overview'" />
          <template v-else-if="page === 'snapshots' && info.version">
            <Snapshots
              v-if="current"
              :key="current.id + snapshotKey"
              @navigate="content?.scrollTo(0, 0)"
            />
            <div v-else class="empty card">
              <FolderLock />
              <h2>打开仓库以浏览快照</h2>
              <p>解锁本地仓库后，可以查看历史版本并恢复文件。</p>
              <button class="button primary" @click="dialogs?.open(false)">
                <FolderOpen />打开仓库
              </button>
            </div>
          </template>
          <template v-else-if="page === 'history'">
            <div class="empty card" v-if="!prefs.history.length">
              <Activity />
              <h2>暂无活动</h2>
              <p>备份、恢复和仓库检查的结果会显示在这里。</p>
            </div>
            <div class="card" v-else>
              <div class="row">
                <span class="muted">共 {{ prefs.history.length }} 条记录</span>
                <button class="button right" @click="dialog = 'clearHistory'"><Trash2 />清空日志</button>
              </div>
              <div class="row history" v-for="item in prefs.history" :key="item.time">
                <CircleCheck v-if="item.success" class="accent" /><CircleAlert v-else class="danger" />
                <div class="grow">
                  <strong :title="item.repo">{{ item.label }} · {{ activityName(item) }}</strong>
                  <p>{{ item.detail }}</p>
                </div>
                <small>{{ date(item.time) }}</small>
              </div>
            </div>
          </template>
          <template v-else-if="page === 'settings'">
            <section v-if="info.version">
              <div class="section-head">
                <h2>本地仓库</h2>
                <button class="button right" @click="dialogs?.open(true)"><Plus />新建仓库</button>
              </div>
              <div class="card">
                <div class="row" v-for="repo in repositories" :key="repo.id">
                  <HardDrive />
                  <div class="grow">
                    <strong :title="repositoryName(repo)">{{ repositoryName(repo) }}</strong
                    ><small :title="repo.id">{{ repo.id.slice(0, 12) }} · {{ pretty(repo.path) }}</small>
                  </div>
                  <button
                    class="text"
                    :aria-label="'重命名仓库 ' + repositoryName(repo)"
                    @click="dialogs?.rename(repo)"
                  >
                    <Pencil />重命名
                  </button>
                  <button v-if="repo.id === current?.id" class="text" @click="lock">锁定仓库</button>
                  <button v-else class="text" @click="forget(repo.id)"><X />从列表移除</button>
                </div>
                <button class="row option accent" @click="dialogs?.open(false)">
                  <FolderOpen />打开已有仓库
                </button>
              </div>
            </section>
            <div class="card row">
              <Archive />
              <div class="grow">
                <strong>ResticCabin 0.1.0</strong
                ><small
                  >{{ info.version ? '系统 Restic ' + info.version : '未检测到 Restic' }} ·
                  密码仅在解锁期间保留</small
                >
              </div>
            </div>
          </template>
        </div>
      </ScrollArea>
    </main>
  </div>
  <Dialogs ref="dialogs" />
  <Transition
    ><div v-if="notice" class="toast" role="status">{{ notice }}</div></Transition
  >
</template>
