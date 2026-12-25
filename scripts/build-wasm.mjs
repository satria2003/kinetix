import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const fallbackCargo = join(homedir(), '.cargo', 'bin', process.platform === 'win32' ? 'cargo.exe' : 'cargo');
const cargoBin = existsSync(fallbackCargo) ? fallbackCargo : 'cargo';

const args = ['build', '-p', 'wasm-bridge', '--target', 'wasm32-unknown-unknown', '--release'];
// Gunakan toolchain MSVC di Windows jika tersedia
if (process.platform === 'win32') {
  args.unshift('+stable-x86_64-pc-windows-msvc');
}

const res = spawnSync(cargoBin, args, {
  cwd: root,
  stdio: 'inherit'
});

if (res.status !== 0) {
  process.exit(res.status ?? 1);
}

const src = resolve(root, 'target/wasm32-unknown-unknown/release/wasm_bridge.wasm');
const destDir = resolve(root, 'apps/web/public');
const dest = resolve(destDir, 'wasm_bridge.wasm');

mkdirSync(destDir, { recursive: true });
copyFileSync(src, dest);
const sizeKb = (statSync(dest).size / 1024).toFixed(1);
console.log(`[SimpleDesain] Built & copied wasm_bridge.wasm (${sizeKb} KB) -> apps/web/public/wasm_bridge.wasm`);
