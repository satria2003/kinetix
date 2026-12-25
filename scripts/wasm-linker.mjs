import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname } from 'node:path';
import { commands } from '@yowasp/clang';

function parseResponseFile(filePath) {
  const buf = readFileSync(filePath);
  let text;
  if (buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe) {
    text = buf.subarray(2).toString('utf16le');
  } else {
    text = buf.toString('utf8');
  }
  const tokens = [];
  let i = 0;
  while (i < text.length) {
    while (i < text.length && /\s/.test(text[i])) i++;
    if (i >= text.length) break;
    if (text[i] === '"') {
      i++;
      let tok = '';
      while (i < text.length && text[i] !== '"') {
        if (text[i] === '\\' && i + 1 < text.length) {
          i++;
        }
        tok += text[i++];
      }
      i++; // closing quote
      tokens.push(tok);
    } else {
      let tok = '';
      while (i < text.length && !/\s/.test(text[i])) {
        tok += text[i++];
      }
      tokens.push(tok);
    }
  }
  return tokens;
}

const rawArgs = [];
for (const arg of process.argv.slice(2)) {
  if (arg.startsWith('@') && existsSync(arg.slice(1))) {
    rawArgs.push(...parseResponseFile(arg.slice(1)));
  } else {
    rawArgs.push(arg);
  }
}

const filesTree = { in: {} };
const mappedArgs = [];
let hostOutputPath = null;
let fileIdx = 0;
let libIdx = 0;

for (let i = 0; i < rawArgs.length; i++) {
  const arg = rawArgs[i];

  // rustc passes `-flavor wasm` when invoking `lld`, whereas `wasm-ld` already implies wasm flavor
  if (arg === '-flavor' && rawArgs[i + 1] === 'wasm') {
    i++;
    continue;
  }

  if (arg === '-o' && i + 1 < rawArgs.length) {
    hostOutputPath = rawArgs[++i];
    mappedArgs.push('-o', 'out.wasm');
    continue;
  }

  if (arg === '-L' && i + 1 < rawArgs.length) {
    const dir = rawArgs[++i];
    const vdir = `lib_${libIdx++}`;
    const dirObj = {};
    if (existsSync(dir) && statSync(dir).isDirectory()) {
      for (const entry of readdirSync(dir)) {
        const full = `${dir}/${entry}`;
        if (statSync(full).isFile()) {
          dirObj[entry] = new Uint8Array(readFileSync(full));
        }
      }
    }
    filesTree[vdir] = dirObj;
    mappedArgs.push('-L', vdir);
    continue;
  }

  if (!arg.startsWith('-') && existsSync(arg) && statSync(arg).isFile()) {
    const vname = `f${fileIdx++}_${basename(arg).replace(/[^a-zA-Z0-9._-]/g, '_')}`;
    filesTree.in[vname] = new Uint8Array(readFileSync(arg));
    mappedArgs.push(`in/${vname}`);
    continue;
  }

  mappedArgs.push(arg);
}

try {
  const resultTree = await commands['wasm-ld'](mappedArgs, filesTree, {
    fetchProgress: () => {}
  });
  if (!hostOutputPath) {
    console.error('[wasm-linker] Missing -o output argument');
    process.exit(1);
  }
  const wasmBytes = resultTree?.['out.wasm'];
  if (!wasmBytes) {
    console.error('[wasm-linker] wasm-ld did not produce out.wasm');
    process.exit(1);
  }
  mkdirSync(dirname(hostOutputPath), { recursive: true });
  writeFileSync(hostOutputPath, wasmBytes);
} catch (err) {
  console.error('[wasm-linker] Link error:', err?.message ?? err);
  process.exit(err?.code || 1);
}
