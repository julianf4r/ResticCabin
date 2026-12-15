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
    await page.addInitScript(() => {
      const home = '/Users/test'
      let backups = []
      let checks = 0
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: 'main' } },
        transformCallback: () => 1,
        invoke: async (cmd, { action, multiple } = {}) => {
          if (cmd === 'info')
            return {
              version: ++checks > 2 ? '0.20.0' : null,
              home,
            }
          if (cmd === 'folders')
            return multiple
              ? ['/Volumes/Work/Projects', '/Volumes/Work/Photos']
              : ['/Volumes/Backup/Archive']
          if (cmd !== 'execute') return
          if (action.type === 'open') return { root: action.root, snapshots: backups }
          if (action.type === 'backup') {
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
          if (action.type === 'list')
            return [
              {
                name: 'test.txt',
                path: '/test.txt',
                type: 'file',
                size: 12,
                mtime: new Date().toISOString(),
              },
            ]
          if (action.type === 'restore') return { target: '/tmp/Restic-aaaaaaaa' }
        },
      }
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
    await page.getByTitle('从列表移除').first().click()
    await page.getByTitle('从列表移除').click()
    await page.locator('.add-source').waitFor()
    await click('添加文件夹')
    await page.getByText('Photos', { exact: true }).click()
    await page.getByText('已选 1 项').waitFor()
    await shot('compact')
    await click('新建仓库')
    await click('选择本机或外接硬盘上的文件夹')
    await page.getByPlaceholder('设置加密密码').fill('test-secret')
    await page.getByPlaceholder('再次输入密码').fill('bad')
    await click('创建仓库')
    await page.getByText('两次输入的密码不一致。').waitFor()
    await page.getByPlaceholder('再次输入密码').fill('test-secret')
    await click('创建仓库')
    await click('立即备份')
    assert.equal(await page.locator('.path-box').innerText(), '/Volumes/Work/Projects')
    await click('开始备份')
    await page.locator('.stats').getByText('12 B').waitFor()
    await shot('connected')
    await page.locator('nav button').nth(1).click()
    await click('浏览')
    await page.getByTitle('恢复此项').click()
    await click('选择文件夹')
    await click('开始恢复')
    await click('完成')
    await click('锁定仓库')
    await click('快照浏览')
    await page.getByText('打开仓库以浏览快照').waitFor()
    assert.equal(await page.evaluate(() => localStorage.preferences.includes('test-secret')), false)
    await click('设置')
    await page.getByText(/^ResticCabin \d+\.\d+\.\d+$/).waitFor()
    assert.deepEqual(errors, [])
  } finally {
    await browser.close()
  }
})
