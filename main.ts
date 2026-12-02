// rubiks-cube-solver v3 — Kociemba two-phase in Rust/WASM + an improvement
// pass that v1's node budgets starved. main.ts is only glue: it reads the
// cubes, hands them to cube.wasm (committed beside this file, no imports),
// and writes the answers. All search budgets inside the WASM are node
// counts, never the wall clock, so two runs produce byte-identical outputs.
//
// Phase A is v1's solver unchanged (six views, short-first ladder, 60M
// nodes per cube), so no cube ever does worse than v1. Phase B then spends
// a shared 1.0B-node budget re-running the same two-phase attempt at total
// lengths below each cube's current best (80M-node scouting per view, then
// 300M deep rounds on capped views, d1max 13), worst cubes first. On the
// practice set that turns v1's two 20-move cubes into 15 and 16 moves:
// local score 768,091 vs v1's 715,552 (house baseline 564,967).

import { readFileSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

async function main() {
  const I = process.env.MAKEFUN_INPUT_DIR ?? '/input';
  const O = process.env.MAKEFUN_OUTPUT_DIR ?? '/output';
  const here = dirname(fileURLToPath(import.meta.url));
  const wasmBytes = readFileSync(join(here, 'cube.wasm'));
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const ex = instance.exports as any;
  const memory = ex.memory as WebAssembly.Memory;
  const ids = readdirSync(I).sort();
  const facelets = ids.map((id) => readFileSync(join(I, id, 'cube.txt'), 'utf8').trim());
  const input = facelets.join('\n') + '\n';
  const enc = new TextEncoder().encode(input);
  new Uint8Array(memory.buffer, ex.wasm_in_ptr(), enc.length).set(enc);
  const outLen = ex.wasm_solve(enc.length) as number;
  // memory may have grown during the solve: take a fresh view.
  const out = new TextDecoder().decode(new Uint8Array(memory.buffer, ex.wasm_out_ptr(), outLen));
  const lines = out.split('\n');
  ids.forEach((id, i) => {
    const moves = (lines[i] ?? '').trim();
    mkdirSync(join(O, id), { recursive: true });
    writeFileSync(join(O, id, 'solution.txt'), (moves === '' ? '' : moves) + '\n');
    process.stderr.write(id + ': ' + (moves === '' ? 0 : moves.split(/\s+/).length) + ' moves\n');
  });
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main();
}
