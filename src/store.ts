import { computed, ref, watch } from 'vue'
import { invoke, Channel } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

export type Theme = 'light' | 'dark' | 'system'
export type Page = 'overview' | 'snapshots' | 'history' | 'settings'
export interface Snapshot {
  id: string
  short_id: string
  time: string
  hostname: string
  paths: string[]
  tags?: string[]
  summary?: { total_files_processed: number; total_bytes_processed: number; data_added_packed: number }
}
export interface Entry {
  path: string
  name: string
  type: string
  size?: number
  mtime: string
}
interface Progress {
  percent_done?: number
  bytes_done?: number
  total_bytes?: number
  files_done?: number
  current_files?: string[]
}
interface SourceList {
  extra: string[]
  selected: string[]
}
interface Activity {
  time: string
  repo: string
  repoId: string
  label: string
  detail: string
  success: boolean
}
interface Preferences {
  theme: Theme
  history: Activity[]
}
export interface Repository {
  id: string
  path: string
  name: string
  sources: SourceList
  exclusions: Exclusions
}
interface IdentityChange {
  root: string
  expected: string
  id: string
}

const { theme = 'system', history = [] } = JSON.parse(localStorage.getItem('preferences') || '{}')
export const prefs = ref<Preferences>({ theme, history })
export const repositories = ref<Repository[]>(JSON.parse(localStorage.getItem('repositories') || '[]'))
const activeId = ref('')
export const current = computed(() => repositories.value.find((repo) => repo.id === activeId.value))
export const root = computed(() => current.value?.path ?? '')
export const mismatch = ref<IdentityChange>()
export const page = ref<Page>('overview')
export const detecting = ref(false)
export const info = ref<{ version: string | null; home: string; windows: boolean }>({
  version: null,
  home: '',
  windows: false,
})
export const snapshots = ref<Snapshot[]>([])
export const job = ref('')
export const stopping = ref(false)
export async function cancel() {
  stopping.value = true
  try {
    await invoke('cancel')
  } catch (e) {
    stopping.value = false
    report(e)
  }
}
export const progress = ref<Progress>({})
export const notice = ref('')
export const error = ref('')
export const dialog = ref<
  'exclusions' | 'create' | 'rename' | 'open' | 'backup' | 'restore' | 'done' | 'clearHistory' | ''
>('')
export const restoring = ref({ id: '', path: '/', parent: '', target: '' })
const draft = ref<SourceList>({ extra: [], selected: [] })
export const sources = computed(() => current.value?.sources ?? draft.value)
export const paths = computed(() => [...new Set([...sources.value.extra, ...sources.value.selected])])
interface Rule {
  kind: 'file' | 'folder' | 'pattern'
  value: string
}
interface Exclusions {
  hidden: boolean
  rules: Rule[]
}

export const exclusions = computed<Exclusions>(
  () => current.value?.exclusions ?? { hidden: false, rules: [] },
)
export const exclusionCount = computed(
  () => exclusions.value.rules.length + Number(exclusions.value.hidden),
)
export function saveExclusions(settings: Exclusions) {
  if (current.value) current.value.exclusions = settings
}
export function insideSources(path: string, folders: string[]) {
  const separator = info.value.windows ? '\\' : '/'
  return folders.some((folder) =>
    path.startsWith(folder.endsWith(separator) ? folder : folder + separator),
  )
}
export const activeExclusions = computed(() => ({
  hidden: exclusions.value.hidden,
  rules: exclusions.value.rules.filter(
    (rule) => rule.kind === 'pattern' || insideSources(rule.value, sources.value.selected),
  ),
}))

const windowHandle = getCurrentWindow()
watch(
  repositories,
  (value) => {
    try {
      localStorage.setItem('repositories', JSON.stringify(value))
    } catch {
      report('无法在本机保存仓库 ID 和设置，请检查可用空间后重试。')
    }
  },
  { deep: true },
)
watch(prefs, (value) => localStorage.setItem('preferences', JSON.stringify(value)), { deep: true })
const appearance = matchMedia('(prefers-color-scheme: dark)')
function applyTheme() {
  const theme = prefs.value.theme
  document.documentElement.dataset.scheme =
    theme === 'system' ? (appearance.matches ? 'dark' : 'light') : theme
}
appearance.addEventListener('change', applyTheme)
watch(
  () => prefs.value.theme,
  (theme) => {
    applyTheme()
    void windowHandle.setTheme(theme === 'system' ? null : theme).catch(report)
  },
  { immediate: true },
)

export async function detectRestic(retry = false) {
  if (detecting.value) return
  detecting.value = true
  try {
    info.value = await invoke('info')
    if (retry)
      notify(
        info.value.version
          ? '已检测到 Restic ' + info.value.version
          : '仍未检测到 Restic，请确认安装已完成。',
      )
  } catch (e) {
    report(e)
  } finally {
    detecting.value = false
  }
}

export async function init() {
  void detectRestic()
  try {
    await windowHandle.onCloseRequested((e) => {
      if (job.value) {
        e.preventDefault()
        notify('请等待当前操作完成后再退出。')
      }
    })
  } catch (e) {
    report(e)
  }
}
export function pretty(path: string) {
  return info.value.home && path.startsWith(info.value.home + (info.value.windows ? '\\' : '/'))
    ? '~' + path.slice(info.value.home.length)
    : path
}
export function basename(path: string) {
  // Snapshot paths use '/' even on Windows. Local paths can include a drive or UNC share.
  const separator = path.includes('\\') && !path.startsWith('/') ? /[\\/]/ : '/'
  return path.split(separator).pop() || path
}
export function repositoryName(repo: Repository) {
  return repo.name || basename(repo.path)
}
export function activityName(item: Activity) {
  const repo = repositories.value.find((repo) => repo.id === item.repoId)
  return repo ? repositoryName(repo) : basename(item.repo)
}
export function setRepositoryName(repo: Repository, value: string) {
  const name = value.trim()
  repo.name = name === basename(repo.path) ? '' : name
}

export function date(time: string) {
  return new Date(time).toLocaleString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}
export function size(n?: number) {
  if (n == null) return '—'
  const i = Math.max(0, Math.min(5, Math.floor(Math.log(n) / Math.log(1024))))
  return (
    (n / 1024 ** i).toLocaleString('zh-CN', { maximumFractionDigits: 1 }) +
    ' ' +
    ['B', 'KB', 'MB', 'GB', 'TB', 'PB'][i]
  )
}
let timer: number
export function notify(message: string) {
  notice.value = message
  clearTimeout(timer)
  timer = window.setTimeout(() => (notice.value = ''), 3500)
}
function report(e: unknown) {
  error.value = String(e)
}
export function clearHistory() {
  prefs.value.history = []
  dialog.value = ''
  notify('日志已清空')
}
function log(label: string, detail: string, success = true, repo = current.value) {
  if (!repo) return
  const items = prefs.value.history
  items.unshift({
    time: new Date().toISOString(),
    repo: repo.path,
    repoId: repo.id,
    label,
    detail,
    success,
  })
  items.splice(100)
}
export async function pick(title: string, multiple = false, files = false) {
  try {
    return await invoke<string[]>('folders', { title, multiple, files })
  } catch (e) {
    report(e)
    return []
  }
}
export async function addSources() {
  for (const path of await pick('添加备份文件夹', true)) {
    if (!paths.value.includes(path)) sources.value.extra.push(path)
    if (!sources.value.selected.includes(path)) sources.value.selected.push(path)
  }
}
export function removeSource(path: string) {
  sources.value.extra = sources.value.extra.filter((p) => p !== path)
  sources.value.selected = sources.value.selected.filter((p) => p !== path)
}
function clearSession() {
  activeId.value = ''
  snapshots.value = []
  dialog.value = ''
  page.value = 'overview'
}
async function run<T>(action: Record<string, unknown>) {
  const channel = new Channel<Progress>((p) => (progress.value = p))
  const result = await invoke<T | { identityError: string }>('execute', { action, progress: channel })
  if (result && typeof result === 'object' && 'identityError' in result) {
    clearSession()
    throw result.identityError
  }
  return result as T
}
async function task(label: string, fn: () => Promise<void>, record = false) {
  if (job.value) return
  stopping.value = false
  const repo = current.value
  job.value = label
  progress.value = {}
  error.value = ''
  try {
    await fn()
  } catch (e) {
    report(e)
    if (record) log(label, String(e), false, repo)
  } finally {
    job.value = ''
  }
}
function setSnapshots(data: Snapshot[]) {
  snapshots.value = data.sort((a, b) => Date.parse(b.time) - Date.parse(a.time))
}
export function connect(folder: string, password: string, name: string, expected?: string) {
  const create = dialog.value === 'create'
  return task(create ? '新建仓库' : '打开仓库', async () => {
    const data = await run<IdentityChange | { id: string; root: string; snapshots: Snapshot[] }>({
      type: 'open',
      create,
      root: folder,
      password,
      expected,
      known: repositories.value.map((repo) => [repo.path, repo.id]),
    })
    if ('expected' in data) {
      mismatch.value = data
      return
    }
    const existing = repositories.value.find((repo) => repo.id === data.id)
    const repo: Repository = existing ?? {
      id: data.id,
      path: data.root,
      name: '',
      sources: { extra: [], selected: [] },
      exclusions: { hidden: false, rules: [] },
    }
    repo.path = data.root
    if (!mismatch.value && draft.value.selected.length) repo.sources = draft.value
    if (create) setRepositoryName(repo, name)
    repositories.value = [repo, ...repositories.value.filter((r) => r.id !== data.id)]
    draft.value = { extra: [], selected: [] }
    activeId.value = data.id
    setSnapshots(data.snapshots)
    dialog.value = ''
    page.value = 'overview'
    if (create) log('新建仓库', '已启用密码加密')
    notify(create ? '仓库已创建' : '仓库已解锁')
  })
}
export function lock() {
  return task('锁定仓库', async () => {
    await run({ type: 'lock' })
    clearSession()
    notify('仓库已锁定')
  })
}
async function loadSnapshots() {
  setSnapshots(await run<Snapshot[]>({ type: 'snapshots' }))
}
export function refresh() {
  return task('刷新快照', loadSnapshots)
}
export function backup() {
  dialog.value = ''
  return task(
    '备份文件',
    async () => {
      let data
      try {
        data = await run<{
          snapshot_id: string
          total_files_processed: number
          total_bytes_processed: number
        }>({ type: 'backup', paths: sources.value.selected, exclusions: activeExclusions.value })
      } catch (e) {
        // A partial backup can still leave a usable snapshot.
        if (current.value) {
          try {
            await loadSnapshots()
          } catch (refreshError) {
            if (!current.value) throw refreshError
          }
        }
        throw e
      }
      const detail =
        data.total_files_processed.toLocaleString() +
        ' 个文件 · ' +
        size(data.total_bytes_processed) +
        ' · ' +
        data.snapshot_id.slice(0, 8)
      log('备份文件', detail)
      notify('备份成功 · ' + detail)
      try {
        await loadSnapshots()
      } catch (e) {
        report('备份已完成，刷新快照失败。' + String(e))
      }
    },
    true,
  )
}
export function check() {
  return task(
    '检查仓库',
    async () => {
      await run({ type: 'check' })
      log('检查仓库', '索引与快照结构正常')
      notify('检查完成，索引与快照结构正常')
    },
    true,
  )
}
export async function list(id: string, path: string, done: (nodes: Entry[]) => void) {
  return task('读取文件', async () => done(await run<Entry[]>({ type: 'list', id, path })))
}
export function requestRestore(id: string, path = '/') {
  restoring.value = { id, path, parent: '', target: '' }
  dialog.value = 'restore'
}
export function restore() {
  return task(
    '恢复文件',
    async () => {
      const { id, path, parent } = restoring.value
      const { target } = await run<{ target: string }>({ type: 'restore', id, path, parent })
      restoring.value.target = target
      log('恢复文件', id.slice(0, 8) + ' → ' + target)
      dialog.value = 'done'
    },
    true,
  )
}
