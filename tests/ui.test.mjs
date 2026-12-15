import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'

test('desktop workflow from local build', async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true })
  try {
    const page = await browser.newPage({ viewport: { width: 1130, height: 760 }, colorScheme: 'light' })
    const errors = []
    page.on('pageerror', (e) => errors.push(e.message))
    page.setDefaultTimeout(4000)
    // Serve only the compiled files in memory. No listening socket or development server.
    await page.route('**/*', async (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/' || /^\/assets\/index-[\w-]+\.(js|css)$/.test(path)) {
        return route.fulfill({
          body: readFileSync('dist' + (path === '/' ? '/index.html' : path)),
          contentType: path === '/' ? 'text/html' : path.endsWith('js') ? 'text/javascript' : 'text/css',
        })
      }
      return route.abort()
    })
    const levels = [
      'Users',
      'test',
      'Documents',
      'ChatGPT',
      '查找耳机',
      'outputs',
      'samsung-phones-2026-1',
      '项目'.repeat(32),
    ]
    await page.addInitScript((levels) => {
      const windows = location.search === '?windows'
      const home = windows ? 'C:\\Users\\test' : '/Users/test'
      window.diskId = 'b'.repeat(64)
      window.mount = '/Volumes/Backup/Archive'
      if (windows) {
        localStorage.repositories = JSON.stringify([
          {
            id: window.diskId,
            path: 'D:\\Backups\\Archive',
            name: '',
            sources: { extra: [], selected: [] },
            exclusions: { hidden: false, rules: [] },
          },
        ])
      }
      let unlocked
      let backups = []
      let checks = 0
      let restoreCount = 0
      window.restoredPaths = []
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: 'main' } },
        transformCallback: () => 1,
        invoke: async (cmd, { action, multiple, title, files } = {}) => {
          if (cmd === 'info')
            return {
              version: ++checks > 2 ? '0.20.0' : null,
              home,
              windows,
            }
          if (cmd === 'folders' && files)
            return ['/Volumes/Work/Projects/private [1].txt', '/Volumes/Work/Photos/debug.txt']
          if (cmd === 'folders' && title === '选择要排除的文件夹')
            return ['/Volumes/Work/Projects/cache']
          if (cmd === 'folders' && title === '选择恢复位置')
            return [restoreCount++ === 0 ? '/Existing' : '/Recovered']
          if (cmd === 'folders')
            return multiple ? ['/Volumes/Work/Projects', '/Volumes/Work/Photos'] : [window.mount]
          if (cmd !== 'execute') return
          if (action.type === 'open') {
            const expected = action.expected ?? action.known.find(([path]) => path === action.root)?.[1]
            const id = window.diskId
            if (!action.create && expected && expected !== id) return { root: action.root, expected, id }
            unlocked = id
            return { root: action.root, id, snapshots: id === 'b'.repeat(64) ? backups : [] }
          }
          if (action.type === 'lock') {
            unlocked = undefined
            return
          }
          if (unlocked !== window.diskId) {
            unlocked = undefined
            return { identityError: '仓库 ID 已变化，操作已停止，仓库已锁定。' }
          }
          if (action.type === 'backup') {
            window.backupExclusions = action.exclusions
            const summary = {
              snapshot_id: 'a'.repeat(64),
              total_files_processed: 1,
              total_bytes_processed: 12,
            }
            backups = [
              {
                id: summary.snapshot_id,
                short_id: 'aaaaaaaa',
                summary,
                hostname: 'Mac',
                paths: action.paths,
                time: new Date().toISOString(),
              },
            ]
            return summary
          }
          if (action.type === 'snapshots') return backups
          if (action.type === 'list') {
            const level = action.path.split('/').filter(Boolean).length
            const prefix = action.path === '/' ? '' : action.path
            const mtime = new Date().toISOString()
            const name = levels[level]
            const rows = name ? [{ name, path: prefix + '/' + name, type: 'dir', mtime }] : []
            for (let i = 0; i < (level >= 7 ? 24 : 1); i++) {
              const file = 'notes-' + i + '.txt'
              rows.push({ name: file, path: prefix + '/' + file, type: 'file', size: 12, mtime })
            }
            return rows
          }
          if (action.type === 'restore') {
            if (action.parent === '/Existing') throw '恢复位置中已存在「Documents」，请选择其他文件夹。'
            window.restoredPaths.push(action.path)
            const name =
              action.path === '/' ? 'Restic-' + action.id.slice(0, 8) : action.path.split('/').pop()
            return { target: action.parent + '/' + name }
          }
        },
      }
    }, levels)
    await page.goto('https://app.localhost/?windows')
    await page.getByText(/winget install .*restic\.restic/).waitFor()
    assert.equal(await page.getByText('brew install restic').count(), 0)
    await page.getByRole('button', { name: '重新检测' }).click()
    await page.getByRole('button', { name: '重新检测' }).click()
    await page.locator('.repo-list').getByText('Archive', { exact: true }).waitFor()
    await page.evaluate(() => {
      localStorage.removeItem('repositories')
      localStorage.preferences = JSON.stringify({
        recent: [window.mount],
        folders: { [window.mount]: { selected: ['old'], extra: ['old'] } },
      })
      localStorage.repositoryNames = JSON.stringify({ [window.mount]: '旧仓库' })
      localStorage.backupExclusions = JSON.stringify({ [window.mount]: { hidden: true, rules: [] } })
    })
    await page.goto('https://app.localhost/')
    const click = (name) => page.getByRole('button', { name, exact: true }).first().click()
    const shot = async (name) => {
      if (process.env.PREVIEW)
        await page.screenshot({
          animations: 'disabled',
          path: process.env.PREVIEW + '/' + name + '.png',
        })
    }
    await page.getByRole('button', { name: '添加文件夹' }).waitFor()
    assert.equal(await page.locator('.source').count(), 0)
    assert.equal(await page.title(), 'ResticCabin')
    assert.equal(await page.locator('.brand').innerText(), 'ResticCabin')
    await page.getByText('请先安装 Restic').waitFor()
    await page.getByText('brew install restic').waitFor()
    await shot('install')
    assert.equal(await page.getByRole('button', { name: '新建仓库' }).count(), 0)
    await click('快照浏览')
    await click('重新检测')
    await page.getByText('仍未检测到 Restic，请确认安装已完成。').waitFor()
    await click('备份概览')
    await click('重新检测')
    await page.getByText('从第一个仓库开始').waitFor()
    await page.locator('.toast').waitFor({ state: 'hidden', timeout: 6000 })
    assert.equal(await page.locator('.repo-list').getByText('旧仓库').count(), 0)
    await shot('light')
    await page.emulateMedia({ colorScheme: 'dark' })
    await page.locator('html[data-scheme=dark]').waitFor()
    assert.equal(await page.locator('html').getAttribute('data-scheme'), 'dark')
    await shot('dark')
    await click('浅色')
    assert.equal(await page.locator('html').getAttribute('data-scheme'), 'light')
    await page.setViewportSize({ width: 880, height: 628 })
    assert.equal(await page.locator('.source').count(), 0)
    await click('添加文件夹')
    await page.getByText('已选 2 项').waitFor()
    await click('添加文件夹')
    assert.equal(await page.locator('.source').count(), 2)
    const projects = page.locator('.source').filter({ hasText: 'Projects' })
    for (const part of ['.source-icon', 'strong', 'small']) {
      await projects.locator(part).click()
      assert.equal(await projects.getByRole('checkbox').isChecked(), true)
    }
    await projects.click({ position: { x: 8, y: 16 } })
    assert.equal(await page.locator('.source').count(), 2)
    assert.equal(await projects.getByRole('checkbox').isChecked(), true)
    await click('取消全选')
    assert.equal(await page.locator('.source').count(), 2)
    await click('全选')
    await projects.getByTitle('从列表移除').click()
    assert.equal(await projects.count(), 0)
    assert.equal(await page.locator('.source').count(), 1)
    await page.getByTitle('从列表移除').click()
    await page.locator('.add-source').waitFor()
    await click('添加文件夹')
    await page.getByRole('checkbox', { name: '/Volumes/Work/Photos' }).uncheck()
    assert.equal(await page.locator('.source').count(), 2)
    await page.getByText('已选 1 项').waitFor()
    await shot('compact')
    await click('新建仓库')
    await click('选择本机或外接硬盘上的文件夹')
    const repoName = page.getByLabel('仓库名称')
    const repoPath = '/Volumes/Backup/Archive'
    assert.equal(await repoName.getAttribute('placeholder'), 'Archive')
    await repoName.fill('  工作资料  ')
    await page.getByPlaceholder('设置加密密码').fill('test-secret')
    await page.getByPlaceholder('再次输入密码').fill('bad')
    await click('创建仓库')
    await page.getByText('两次输入的密码不一致。').waitFor()
    await page.getByPlaceholder('再次输入密码').fill('test-secret')
    await click('创建仓库')
    await page.locator('.repo-heading').getByText('工作资料', { exact: true }).waitFor()
    await click('重命名仓库')
    assert.equal(await repoName.inputValue(), '工作资料')
    await repoName.fill('取消这个名称')
    await click('取消')
    assert.equal(await page.locator('.repo-heading h2').innerText(), '工作资料')
    await click('重命名仓库')
    await repoName.fill('项目与文档')
    await shot('rename')
    await repoName.press('Enter')
    assert.equal(await page.locator('.repo-heading h2').innerText(), '项目与文档')
    assert.equal(await page.locator('.repo-list .unlocked').getAttribute('title'), repoPath)
    await page.locator('.repo-list').getByText('项目与文档', { exact: true }).waitFor()
    await click('排除规则')
    const toggle = page.getByRole('switch', { name: '排除隐藏文件和文件夹' })
    const pattern = page.getByLabel('按名称排除')
    assert.equal(await toggle.isChecked(), false)
    await toggle.click()
    await pattern.fill('*')
    await click('添加')
    await page
      .getByRole('alert')
      .getByText(/请输入文件/)
      .waitFor()
    await pattern.fill('*.log')
    await pattern.press('Enter')
    await click('选择文件')
    await click('选择文件夹')
    await click('选择文件夹')
    assert.equal(await page.locator('.rule-item').count(), 4)
    await page.getByText('本次未选').waitFor()
    await click('移除规则 /Volumes/Work/Photos/debug.txt')
    await shot('exclusions')
    await click('保存规则')
    await click('排除规则')
    assert.equal(await toggle.isChecked(), true)
    await toggle.click()
    await click('移除规则 *.log')
    await click('取消')
    await click('立即备份')
    assert.equal(await page.locator('.path-box').first().innerText(), '/Volumes/Work/Projects')
    assert.equal(
      await page.locator('.excluded-paths').innerText(),
      '隐藏文件和文件夹\n名称匹配 · *.log\n/Volumes/Work/Projects/private [1].txt\n/Volumes/Work/Projects/cache',
    )
    await page.getByText('保存到 项目与文档', { exact: true }).waitFor()
    await page.locator('dialog').getByText(repoPath, { exact: true }).waitFor()
    await shot('exclusions-confirm')
    await click('开始备份')
    assert.deepEqual(await page.evaluate(() => window.backupExclusions), {
      hidden: true,
      rules: [
        { kind: 'pattern', value: '*.log' },
        { kind: 'file', value: '/Volumes/Work/Projects/private [1].txt' },
        { kind: 'folder', value: '/Volumes/Work/Projects/cache' },
      ],
    })
    await page.locator('.stats').getByText('12 B').waitFor()
    await shot('connected')
    await page.locator('nav button').nth(1).click()
    const snapshotRow = page.locator('.snapshot .row-link')
    await snapshotRow.getByText('aaaaaaaa', { exact: true }).waitFor()
    assert.doesNotMatch(await snapshotRow.innerText(), /Mac|Projects/)
    const centers = await snapshotRow.locator('.source-icon, strong, code').evaluateAll((items) =>
      items.map((item) => {
        const { top, height } = item.getBoundingClientRect()
        return top + height / 2
      }),
    )
    assert.equal(centers.length, 3)
    assert.ok(Math.max(...centers) - Math.min(...centers) < 1)
    await shot('snapshots')
    await click('浏览')
    for (const name of levels.slice(0, -1)) {
      await page.locator('.row-link').getByText(name, { exact: true }).click()
    }
    const trail = page.getByRole('navigation', { name: '快照路径' })
    const more = trail.getByRole('button', { name: '显示上级目录' })
    const current = trail.locator('[aria-current=location]')
    await more.waitFor()
    assert.equal(await current.innerText(), levels.at(-2))
    const assertFit = async () => {
      assert.equal(await trail.evaluate((el) => el.scrollWidth <= el.clientWidth + 1), true)
      assert.equal(await page.locator('.scroll > .scroll-track.x').count(), 0)
      assert.equal(await page.locator('.crumbs .search').evaluate((el) => el.clientWidth), 228)
    }
    await assertFit()
    await page.locator('.scroll > .scroll-track.y').waitFor()
    await click('深色')
    await page.locator('.toast').waitFor({ state: 'hidden', timeout: 6000 })
    await shot('breadcrumbs')
    await more.click()
    await trail.locator('.ancestors').waitFor()
    assert.equal(
      await trail
        .locator('.ancestors .scroll-viewport')
        .evaluate((el) => el.scrollWidth === el.clientWidth),
      true,
    )
    assert.ok(await trail.locator('.ancestors').evaluate((el) => el.clientHeight > 150))
    await shot('ancestors')
    await page.keyboard.press('Escape')
    await trail.locator('.ancestors').waitFor({ state: 'hidden' })
    await page.setViewportSize({ width: 1470, height: 800 })
    await more.waitFor({ state: 'hidden' })
    await assertFit()
    await page.setViewportSize({ width: 880, height: 628 })
    await more.waitFor()
    await page.locator('.row-link').getByText(levels.at(-1), { exact: true }).click()
    assert.equal(await current.getAttribute('title'), '/' + levels.join('/'))
    await assertFit()
    await shot('long-name')
    await more.click()
    await trail.locator('.ancestors .scroll-track.y').waitFor()
    await page.getByPlaceholder('搜索当前目录').click()
    assert.equal(await more.getAttribute('aria-expanded'), 'false')
    const viewport = page.locator('.scroll > .scroll-viewport')
    // Exercise both rails with a wide document, even though the path never scrolls.
    const body = viewport.locator(':scope > .scroll-body')
    await body.evaluate((el) => {
      el.style.width = '160%'
    })
    for (const axis of ['x', 'y']) {
      const thumb = page.locator('.scroll > .scroll-track.' + axis + ' .scroll-thumb')
      const box = await thumb.boundingBox()
      const x = box.x + box.width / 2,
        y = box.y + box.height / 2
      await page.mouse.move(x, y)
      await page.mouse.down()
      await page.mouse.move(x + (axis === 'x' ? 70 : 0), y + (axis === 'y' ? 70 : 0), { steps: 4 })
      await page.mouse.up()
      assert.ok(
        await viewport.evaluate(
          (el, axis) => (axis === 'x' ? el.scrollLeft > 0 : el.scrollTop > 0),
          axis,
        ),
      )
    }
    await body.evaluate((el) => {
      el.style.width = ''
    })
    await viewport.evaluate((el) => el.scrollTo(0, 0))
    await more.click()
    await trail.locator('.ancestors').getByText('Documents', { exact: true }).click()
    assert.equal(await current.innerText(), 'Documents')
    const finishRestore = async (name) => {
      await click('开始恢复')
      await page.getByText('恢复完成', { exact: true }).waitFor()
      assert.equal(await page.locator('.path-box').innerText(), '/Recovered/' + name)
      await click('完成')
    }
    await click('恢复此文件夹')
    await click('选择文件夹')
    await click('开始恢复')
    await page
      .getByRole('alert')
      .getByText(/已存在/)
      .waitFor()
    await click('/Existing')
    await finishRestore('Documents')
    await page.getByTitle('恢复此项').first().click()
    await click('选择文件夹')
    await finishRestore('ChatGPT')
    await page.getByTitle('恢复此项').last().click()
    await click('选择文件夹')
    await finishRestore('notes-0.txt')
    await click('根目录')
    await page.locator('.row-link').getByText('Users', { exact: true }).waitFor()
    await click('恢复整个快照')
    await click('选择文件夹')
    await finishRestore('Restic-aaaaaaaa')
    assert.deepEqual(await page.evaluate(() => window.restoredPaths), [
      '/Users/test/Documents',
      '/Users/test/Documents/ChatGPT',
      '/Users/test/Documents/notes-0.txt',
      '/',
    ])
    await click('活动记录')
    const preferences = () => page.evaluate(() => JSON.parse(localStorage.preferences))
    await page.getByText('新建仓库 · 项目与文档', { exact: true }).waitFor()
    const beforeClear = await preferences()
    const repositories = () => page.evaluate(() => JSON.parse(localStorage.repositories))
    assert.deepEqual(
      (await repositories()).map((repo) => repo.path),
      [repoPath],
    )
    assert.ok(beforeClear.history.every((item) => item.repoId === 'b'.repeat(64)))
    assert.ok(beforeClear.history.every((item) => item.repo === repoPath))
    assert.equal(beforeClear.history.length, 7)
    await click('清空日志')
    await click('取消')
    assert.deepEqual(await preferences(), beforeClear)
    await click('清空日志')
    await click('确认清空')
    await page.getByText('暂无活动').waitFor()
    assert.equal(await page.getByRole('button', { name: '清空日志' }).count(), 0)
    assert.deepEqual(await preferences(), { ...beforeClear, history: [] })
    await page.locator('nav button').nth(1).click()
    await page.getByRole('button', { name: '浏览', exact: true }).waitFor()
    await click('锁定仓库')
    await click('快照浏览')
    await page.getByText('打开仓库以浏览快照').waitFor()
    assert.equal(await page.evaluate(() => localStorage.preferences.includes('test-secret')), false)
    await click('设置')
    await page.getByText(/^ResticCabin \d+\.\d+\.\d+$/).waitFor()
    assert.equal(await page.getByRole('heading', { name: '外观' }).count(), 0)
    for (const name of ['浅色', '深色', '跟随系统']) {
      assert.equal(await page.getByRole('button', { name, exact: true }).count(), 1)
    }
    await click('重命名仓库 项目与文档')
    await repoName.fill('外接硬盘 · 工作')
    await click('保存名称')
    await page.locator('.repo-list').getByText('外接硬盘 · 工作', { exact: true }).waitFor()
    const unlock = async () => {
      await page.getByPlaceholder('输入密码以解锁').fill('test-secret')
      await click('解锁仓库')
    }
    const openWork = async () => {
      await page.locator('.repo-list').getByText('外接硬盘 · 工作', { exact: true }).click()
      await unlock()
    }
    const original = (await repositories())[0]
    await page.evaluate(() => (window.diskId = 'c'.repeat(64)))
    await openWork()
    await page.getByText('仓库身份已变化').waitFor()
    await shot('identity')
    await page.keyboard.press('Enter')
    await click('取消')
    assert.deepEqual(await repositories(), [original])
    assert.equal(await page.locator('.repo-list .unlocked').count(), 0)
    await click('打开已有仓库')
    await click('选择本机或外接硬盘上的文件夹')
    await unlock()
    await page.getByText('仓库身份已变化').waitFor()
    await page.evaluate(() => (window.diskId = 'd'.repeat(64)))
    await click('打开当前仓库')
    await page.getByText('d'.repeat(64)).waitFor()
    assert.deepEqual(await repositories(), [original])
    await click('打开当前仓库')
    await page.locator('.repo-heading').getByText('Archive').waitFor()
    const [other, kept] = await repositories()
    assert.deepEqual(kept, original)
    assert.equal(other.id, 'd'.repeat(64))
    assert.deepEqual(other.sources.selected, [])
    assert.deepEqual(other.exclusions, { hidden: false, rules: [] })
    await openWork()
    await click('取消')
    assert.equal(await page.locator('.repo-heading h2').innerText(), 'Archive')
    await page.evaluate(() => (window.diskId = 'b'.repeat(64)))
    await openWork()
    await page.getByText('已选 1 项').waitFor()
    assert.deepEqual((await repositories())[0], original)
    await click('立即备份')
    await page.evaluate(() => (window.diskId = 'd'.repeat(64)))
    await click('开始备份')
    await page
      .getByRole('alert')
      .getByText(/仓库 ID 已变化/)
      .waitFor()
    await click('完成')
    assert.equal(await page.locator('.repo-list .unlocked').count(), 0)
    assert.equal(await page.locator('.source').count(), 0)
    assert.equal((await preferences()).history[0].repoId, original.id)
    await click('活动记录')
    await click('清空日志')
    await click('确认清空')
    await page.evaluate(() => {
      window.diskId = 'b'.repeat(64)
      window.mount = '/Volumes/Moved/Archive'
    })
    await click('打开仓库')
    await click('选择本机或外接硬盘上的文件夹')
    await unlock()
    await page.getByText('已选 1 项').waitFor()
    assert.deepEqual(await repositories(), [{ ...original, path: '/Volumes/Moved/Archive' }, other])
    await click('锁定仓库')
    // Verify nested scrolling stays local when many repositories and backup sources are present.
    await page.evaluate(() => {
      const repos = JSON.parse(localStorage.repositories)
      const folders = Array.from({ length: 30 }, (_, i) => '/Volumes/Work/Project-' + i)
      repos[0].sources = { selected: folders, extra: folders }
      repos.push(
        ...folders.map((_, i) => ({
          id: (i + 1).toString(16).padStart(64, '0'),
          path: '/Volumes/Backup/Archive-' + i,
          name: '',
          sources: { extra: [], selected: [] },
          exclusions: { hidden: false, rules: [] },
        })),
      )
      localStorage.repositories = JSON.stringify(repos)
    })
    await page.reload()
    await click('活动记录')
    await page.getByText('暂无活动').waitFor()
    await click('备份概览')
    await click('重新检测')
    await page.locator('.toast').waitFor()
    await click('重新检测')
    await page.locator('.repo-list .scroll-track.y').waitFor()
    await click('浅色')
    await page.locator('.repo-list').getByText('外接硬盘 · 工作', { exact: true }).click()
    await page.locator('dialog').getByText('外接硬盘 · 工作', { exact: true }).waitFor()
    await page.getByPlaceholder('输入密码以解锁').fill('test-secret')
    await click('解锁仓库')
    await click('重命名仓库')
    await repoName.fill('  ')
    await click('保存名称')
    assert.equal(await page.locator('.repo-heading h2').innerText(), 'Archive')
    assert.equal((await repositories())[0].name, '')
    await click('深色')
    await click('排除规则')
    await shot('exclusions-dark')
    assert.equal(await toggle.isChecked(), true)
    assert.equal(await page.locator('.rule-item').count(), 3)
    await toggle.click()
    for (let i = 0; i < 3; i++) await page.getByTitle('移除规则').first().click()
    await click('保存规则')
    await click('浅色')
    await click('立即备份')
    assert.equal(await page.locator('.excluded-paths').count(), 0)
    await page.locator('.path-box .scroll-track.y').waitFor()
    await shot('scroll-areas')
    const dialogList = page.locator('.path-box .scroll-viewport')
    await dialogList.focus()
    await page.keyboard.press('End')
    await page.waitForFunction(() => document.querySelector('.path-box .scroll-viewport').scrollTop > 0)
    assert.equal(await viewport.evaluate((el) => el.scrollTop), 0)
    await click('取消')
    assert.deepEqual(errors, [])
  } finally {
    await browser.close()
  }
})
