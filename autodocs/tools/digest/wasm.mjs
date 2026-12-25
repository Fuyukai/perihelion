// Runs the digest in WebAssembly. Usage: wasm.mjs ROM SAVE
import fs from 'node:fs';
import path from 'node:path';
import { WASI } from 'node:wasi';

const [rom, save] = process.argv.slice(2);
const program = new URL('target/new/wasm32-wasip1/release/digest.wasm', import.meta.url);
const wasi = new WASI({
  version: 'preview1',
  args: ['digest', '/rom/' + path.basename(rom), '/save/' + path.basename(save)],
  preopens: { '/rom': path.dirname(rom), '/save': path.dirname(save) },
});

const module = await WebAssembly.compile(fs.readFileSync(program));
wasi.start(await WebAssembly.instantiate(module, wasi.getImportObject()));
