import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { homedir } from 'node:os'
import { join } from 'node:path'

// Keep generated Tauri permission files off exFAT volumes with AppleDouble sidecars.
if (process.platform === 'darwin') {
  process.env.CARGO_TARGET_DIR ??= join(homedir(), 'Library/Caches/ResticCabin/cargo-target')
}
const cli = import.meta.resolve('@tauri-apps/cli/tauri.js')
const result = spawnSync(process.execPath, [fileURLToPath(cli), ...process.argv.slice(2)], {
  stdio: 'inherit',
})
if (result.error) throw result.error
process.exit(result.status ?? 1)
