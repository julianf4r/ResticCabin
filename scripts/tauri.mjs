import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { join } from 'node:path'

// Keep generated Tauri permission files off exFAT volumes with AppleDouble sidecars.
process.env.CARGO_TARGET_DIR ??= join(homedir(), 'Library/Caches/ResticBrowser/cargo-target')
const result = spawnSync('tauri', process.argv.slice(2), { stdio: 'inherit' })
if (result.error) throw result.error
process.exit(result.status ?? 1)
