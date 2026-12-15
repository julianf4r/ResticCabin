<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import ScrollArea from './ScrollArea.vue'
import ExclusionEditor from './ExclusionEditor.vue'
import {
  Eye,
  EyeOff,
  FolderOpen,
  X,
  LockKeyhole,
  ShieldCheck,
  CircleAlert,
  CircleCheck,
  LoaderCircle,
} from '@lucide/vue'
import {
  cancel,
  clearHistory,
  prefs,
  stopping,
  root,
  basename,
  pretty,
  dialog,
  job,
  connect,
  error,
  pick,
  restoring,
  sources,
  activeExclusions,
  backup,
  restore,
  progress,
  size,
} from './store'

const modal = ref<HTMLDialogElement>()
const folder = ref('')
const password = ref('')
const confirmation = ref('')
const visible = ref(false)
const creating = computed(() => dialog.value === 'create')
const connecting = computed(() => creating.value || dialog.value === 'open')
const titles = {
  create: '新建仓库',
  open: '打开仓库',
  backup: '确认备份',
  exclusions: '排除规则',
  restore: '恢复文件',
  done: '恢复完成',
  clearHistory: '清空日志？',
}
const pct = computed(() =>
  progress.value.percent_done == null
    ? null
    : Math.min(100, Math.round(progress.value.percent_done * 100)),
)
const waiting = ref(false)
watch(job, (v) => {
  waiting.value = false
  if (v)
    setTimeout(() => {
      if (job.value === v) waiting.value = true
    }, 200)
})
const shown = computed(() => !!(dialog.value || waiting.value || error.value))
watch(
  shown,
  async (active) => {
    await nextTick()
    if (active) modal.value?.showModal()
    else modal.value?.close()
  },
  { immediate: true },
)
watch(dialog, () => {
  password.value = ''
  confirmation.value = ''
  visible.value = false
  if (!dialog.value) folder.value = ''
})
function open(create: boolean, rootPath = '') {
  error.value = ''
  folder.value = rootPath
  dialog.value = create ? 'create' : 'open'
  if (rootPath) nextTick(() => modal.value?.querySelector<HTMLInputElement>('input')?.focus())
}
defineExpose({ open })
function dismiss() {
  if (job.value) return
  error.value = ''
  dialog.value = ''
}
async function choose() {
  const [path] = await pick(
    creating.value
      ? '选择空文件夹作为新仓库'
      : connecting.value
        ? '选择已有 Restic 仓库'
        : '选择恢复位置',
  )
  if (!path) return
  if (connecting.value) folder.value = path
  else restoring.value.parent = path
  error.value = ''
}
function submit() {
  if (job.value) return
  if (connecting.value) {
    if (!folder.value) return choose()
    if (!password.value.trim()) {
      error.value = '请输入仓库密码。'
      return
    }
    if (creating.value && password.value !== confirmation.value) {
      error.value = '两次输入的密码不一致。'
      return
    }
    connect(folder.value, password.value)
  } else if (dialog.value === 'backup') backup()
  else if (dialog.value === 'restore') {
    if (!restoring.value.parent) return choose()
    restore()
  } else dismiss()
}
</script>
<template>
  <dialog
    :class="{ 'rules-modal': dialog === 'exclusions' }"
    ref="modal"
    @cancel.prevent="dismiss"
    aria-labelledby="modal-title"
  >
    <ScrollArea class="dialog-scroll">
      <div v-if="job && !connecting" class="working">
        <h2 id="modal-title">
          <LoaderCircle class="spin" />{{ job }}中…
          <span class="right" v-if="pct != null">{{ pct }}%</span>
        </h2>
        <progress :value="pct ?? undefined" max="100" />
        <p v-if="progress.total_bytes">
          {{ size(progress.bytes_done ?? 0) }} / {{ size(progress.total_bytes) }}
        </p>
        <small v-if="progress.current_files?.length">{{ progress.current_files[0] }}</small>
        <button
          v-if="['备份文件', '恢复文件', '检查仓库'].includes(job)"
          :disabled="stopping"
          class="button right"
          @click="cancel"
        >
          {{ stopping ? '正在取消…' : '取消操作' }}
        </button>
      </div>
      <ExclusionEditor v-else-if="dialog === 'exclusions'" @close="dismiss" />
      <form v-else @submit.prevent="submit">
        <div class="dialog-title">
          <h2 id="modal-title">{{ dialog ? titles[dialog] : '操作未完成' }}</h2>
          <button
            type="button"
            class="right icon-button"
            @click="dismiss"
            :disabled="!!job"
            title="关闭"
          >
            <X />
          </button>
        </div>
        <fieldset :disabled="!!job">
          <template v-if="connecting">
            <div class="field">
              {{ creating ? '仓库位置 · 请选择空文件夹' : '仓库位置' }}
              <button type="button" class="picker" @click="choose">
                <FolderOpen /><span>{{ folder || '选择本机或外接硬盘上的文件夹' }}</span>
              </button>
            </div>
            <label class="field"
              >仓库密码
              <span class="input"
                ><LockKeyhole /><input
                  :type="visible ? 'text' : 'password'"
                  v-model="password"
                  :placeholder="creating ? '设置加密密码' : '输入密码以解锁'"
                  autocomplete="off"
                />
                <button
                  type="button"
                  class="icon-button"
                  :title="visible ? '隐藏密码' : '显示密码'"
                  @click.prevent="visible = !visible"
                >
                  <EyeOff v-if="visible" /><Eye v-else />
                </button>
              </span>
            </label>
            <label v-if="creating" class="field"
              >确认密码
              <span class="input"
                ><LockKeyhole /><input
                  :type="visible ? 'text' : 'password'"
                  v-model="confirmation"
                  placeholder="再次输入密码"
                  autocomplete="off"
              /></span>
            </label>
            <p class="hint">
              <ShieldCheck />{{
                creating
                  ? '请妥善保管密码。密码丢失后将无法恢复文件。'
                  : '密码仅用于本次解锁，锁定仓库或退出应用后清除。'
              }}
            </p>
          </template>
          <template v-else-if="dialog === 'backup'">
            <p>将以下 {{ sources.selected.length }} 个文件夹备份为新快照</p>
            <ScrollArea class="path-box">
              <div v-for="p in sources.selected" :key="p">{{ pretty(p) }}</div>
            </ScrollArea>
            <template v-if="activeExclusions.hidden || activeExclusions.rules.length">
              <div class="field">
                本次排除
                <ScrollArea class="path-box excluded-paths">
                  <div v-if="activeExclusions.hidden">隐藏文件和文件夹</div>
                  <div v-for="rule in activeExclusions.rules" :key="rule.value">
                    {{ rule.kind === 'pattern' ? '名称匹配 · ' + rule.value : pretty(rule.value) }}
                  </div>
                </ScrollArea>
              </div>
            </template>
            <p>保存到 {{ pretty(root) }}</p>
          </template>
          <template v-else-if="dialog === 'restore'">
            <p>
              快照 {{ restoring.id.slice(0, 8) }} ·
              {{ restoring.path === '/' ? '全部文件' : restoring.path }}
            </p>
            <div class="field">
              恢复位置
              <button class="picker" type="button" @click="choose">
                <FolderOpen /><span>{{ restoring.parent || '选择文件夹' }}</span>
              </button>
            </div>
            <p class="hint">
              <ShieldCheck />
              <span v-if="restoring.path === '/'"
                >将在所选位置新建独立文件夹，保留快照的完整目录结构并校验恢复结果。</span
              >
              <span v-else
                >将在所选位置直接恢复「{{
                  basename(restoring.path)
                }}」并校验，跳过上级目录。遇到同名文件或文件夹时会停止。</span
              >
            </p>
          </template>
          <p v-else-if="dialog === 'clearHistory'">
            将永久删除本机上所有仓库的
            {{ prefs.history.length }} 条活动记录。仓库、快照和备份文件不受影响。
          </p>
          <template v-else-if="dialog === 'done'">
            <p class="hint"><CircleCheck />文件已恢复并通过校验，保存在以下位置</p>
            <ScrollArea class="path-box">{{ restoring.target }}</ScrollArea>
          </template>
          <ScrollArea v-if="error" class="error" role="alert">
            <CircleAlert /><span>{{ error }}</span>
          </ScrollArea>
          <div class="actions">
            <button v-if="dialog && dialog !== 'done'" type="button" class="button" @click="dismiss">
              取消
            </button>
            <button
              v-if="dialog === 'clearHistory'"
              type="button"
              class="button destructive"
              @click="clearHistory"
            >
              确认清空
            </button>
            <button v-else class="button primary">
              <LoaderCircle v-if="job" class="spin" />{{
                job
                  ? '请稍候…'
                  : creating
                    ? '创建仓库'
                    : connecting
                      ? '解锁仓库'
                      : dialog === 'backup'
                        ? '开始备份'
                        : dialog === 'restore'
                          ? '开始恢复'
                          : '完成'
              }}
            </button>
          </div>
        </fieldset>
      </form>
    </ScrollArea>
  </dialog>
</template>
