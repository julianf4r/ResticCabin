<script setup lang="ts">
import { ref } from 'vue'
import { Asterisk, EyeOff, File, FilePlus, Folder, FolderPlus, Plus, X } from '@lucide/vue'
import ScrollArea from './ScrollArea.vue'
import {
  root,
  paths,
  sources,
  exclusions,
  insideSources,
  pick,
  pretty,
  saveExclusions,
  error,
} from './store'

const emit = defineEmits<{ close: [] }>()
const hidden = ref(exclusions.value.hidden)
const rules = ref([...exclusions.value.rules])
const name = ref('')
const icons = { file: File, folder: Folder, pattern: Asterisk }

async function choose(kind: 'file' | 'folder') {
  error.value = ''
  const picked = await pick(
    kind === 'folder' ? '选择要排除的文件夹' : '选择要排除的文件',
    true,
    kind === 'file',
  )
  for (const value of picked) {
    if (!insideSources(value, paths.value)) {
      error.value = '只能排除备份来源内的文件或子文件夹。'
      continue
    }
    if (!rules.value.some((r) => r.value === value)) rules.value.push({ kind, value })
  }
}

function onEnter(event: KeyboardEvent) {
  if (event.isComposing) return
  event.preventDefault()
  addName()
}
function addName() {
  const value = name.value.trim()
  if (!value) return
  if (['.', '..', '*'].includes(value) || value.includes('**') || /[\\/\[\]]/.test(value)) {
    error.value = '请输入文件或文件夹名称，可使用 * 和 ?。指定路径请用下方按钮选择。'
    return
  }
  if (!rules.value.some((r) => r.value === value)) rules.value.push({ kind: 'pattern', value })
  name.value = ''
  error.value = ''
}
function removeRule(index: number) {
  rules.value.splice(index, 1)
  error.value = ''
}
function save() {
  if (name.value.trim()) {
    addName()
    if (error.value) return
  }
  try {
    saveExclusions(root.value, { hidden: hidden.value, rules: rules.value })
    emit('close')
  } catch {
    error.value = '无法在本机保存排除规则，请检查可用空间后重试。'
  }
}
</script>

<template>
  <form class="rule-editor" @submit.prevent="save">
    <div class="dialog-title">
      <h2 id="modal-title">排除规则</h2>
      <button type="button" class="right icon-button" title="关闭" @click="emit('close')"><X /></button>
    </div>
    <p class="muted">仅用于当前仓库的新备份，已有快照不受影响。</p>
    <button
      type="button"
      class="hidden-toggle"
      role="switch"
      aria-label="排除隐藏文件和文件夹"
      :aria-checked="hidden"
      @click="hidden = !hidden"
    >
      <EyeOff class="accent" />
      <span class="grow">
        <strong>排除隐藏文件和文件夹</strong>
        <small>包括名称以点开头或被系统标记为隐藏的项目</small>
      </span>
      <span class="switch-track" aria-hidden="true"></span>
    </button>
    <div class="field">
      <label for="rule">按名称排除</label>
      <div class="rule-entry">
        <span class="input grow">
          <Asterisk />
          <input
            id="rule"
            v-model="name"
            placeholder="例如 *.log 或 node_modules"
            autocomplete="off"
            @input="error = ''"
            @keydown.enter="onEnter"
          />
        </span>
        <button type="button" class="button" @click="addName" :disabled="!name.trim()">
          <Plus />添加
        </button>
      </div>
      <p class="muted">适用于所有来源，区分大小写。* 匹配任意字符，? 匹配单个字符。</p>
    </div>
    <div class="rule-heading">
      <strong
        >自定义规则 <span class="muted">{{ rules.length }}</span></strong
      >
      <button type="button" class="text right" @click="choose('file')" :disabled="!paths.length">
        <FilePlus />选择文件
      </button>
      <button type="button" class="text" @click="choose('folder')" :disabled="!paths.length">
        <FolderPlus />选择文件夹
      </button>
    </div>
    <ScrollArea v-if="rules.length" class="rule-list">
      <div v-for="(rule, index) in rules" :key="rule.value" class="rule-item">
        <component :is="icons[rule.kind]" class="muted" />
        <span class="grow" :title="rule.value">{{
          rule.kind === 'pattern' ? rule.value : pretty(rule.value)
        }}</span>
        <span
          v-if="rule.kind !== 'pattern' && !insideSources(rule.value, sources.selected)"
          class="muted"
          title="仅在勾选对应备份来源时生效"
          >本次未选</span
        >
        <button
          type="button"
          class="icon-button"
          :aria-label="'移除规则 ' + rule.value"
          title="移除规则"
          @click="removeRule(index)"
        >
          <X />
        </button>
      </div>
    </ScrollArea>
    <p v-else class="rule-empty muted">
      {{
        paths.length
          ? '可选择来源内的文件或文件夹，仅排除指定路径。'
          : '添加备份来源后，还可选择具体文件和文件夹。'
      }}
    </p>
    <p v-if="error" role="alert" class="danger">{{ error }}</p>
    <div class="actions">
      <button type="button" class="button" @click="emit('close')">取消</button>
      <button class="button primary">保存规则</button>
    </div>
  </form>
</template>

<style scoped>
.rule-editor .dialog-title {
  margin-bottom: 4px;
}
.rule-editor .actions {
  margin-top: 22px;
}
.hidden-toggle,
.rule-heading,
.rule-entry,
.rule-item {
  display: flex;
  align-items: center;
  gap: 12px;
}
.hidden-toggle {
  width: 100%;
  padding: 15px 16px;
  margin: 18px 0;
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: 12px;
}
.hidden-toggle small {
  margin-top: 3px;
  white-space: normal;
}
.switch-track {
  width: 36px;
  border-radius: 20px;
  background: var(--muted);
  padding: 3px;
}
.switch-track::before {
  content: '';
  display: block;
  width: 15px;
  height: 15px;
  background: white;
  border-radius: 50%;
  transition: transform 0.16s;
}
[aria-checked='true'] .switch-track {
  background: var(--brand);
}
[aria-checked='true'] .switch-track::before {
  transform: translateX(15px);
}
.field p {
  font-weight: 400;
}
.rule-entry .button {
  height: 42px;
}
.rule-heading {
  margin: 20px 0 9px;
  gap: 16px;
}
.rule-empty,
.rule-list {
  border-radius: 10px;
  border: 1px solid var(--line);
}
.rule-empty {
  text-align: center;
  border-style: dashed;
  padding: 21px 8px;
}
.rule-list {
  max-height: 156px;
}
.rule-item {
  padding: 7px 13px;
  font-size: 13px;
}
.rule-item + .rule-item {
  border-top: 1px solid var(--line);
}
.rule-item .grow {
  overflow-wrap: anywhere;
  user-select: text;
  -webkit-user-select: text;
}
.rule-item .lucide {
  width: 16px;
  height: 16px;
}
[role='alert'] {
  margin-top: 10px;
  font-size: 13px;
}
</style>
