// Runs the digest, or another tool, in WebAssembly. Usage: wasm.mjs ROM SAVE [TOOL [ARGUMENTS]]
import fs from 'node:fs';
import path from 'node:path';
import { WASI } from 'node:wasi';

const [rom, save, tool = 'digest', ...others] = process.argv.slice(2);
const program = new URL(`target/new/wasm32-wasip1/release/${tool}.wasm`, import.meta.url);
const wasi = new WASI({
  version: 'preview1',
  args: ['digest', '/rom/' + path.basename(rom), '/save/' + path.basename(save), ...others],
  preopens: { '/rom': path.dirname(rom), '/save': path.dirname(save) },
});

const module = await WebAssembly.compile(fs.readFileSync(program));
wasi.start(await WebAssembly.instantiate(module, wasi.getImportObject()));
