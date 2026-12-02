# rubiks-cube-solver — a Kociemba two-phase solver (v3: WASM + improvement pass)

Entry for the make.fun bounty **rubiks-cube-solver-01-run-20261129**. `main.ts`
(Node 22, standard library only) is glue: it reads the ten scrambled cubes
under `/input/<id>/cube.txt`, hands them to `cube.wasm` — a Rust build of the
solver in `rust/src/lib.rs`, committed beside it, no imports — and writes each
answer to `/output/<id>/solution.txt`, verified by replaying the moves on the
cube before writing.

[![make.fun · rubiks-cube-solver-01-run-20261129](https://make.fun/badge/rubiks-cube-solver-01-run-20261129.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)
[![rank](https://make.fun/badge/rubiks-cube-solver-01-run-20261129/Sidik9991/makefun-rubiks-cube/rank.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)
[![reward](https://make.fun/badge/rubiks-cube-solver-01-run-20261129/Sidik9991/makefun-rubiks-cube/reward.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)

Bounty: https://make.fun/bounty/rubiks-cube-solver-01-run-20261129

## How it solves

1. **Kociemba two-phase search** (as v1). Phase 1 drives the cube into the
   subgroup `<U, D, R2, F2, L2, B2>` (edges and corners oriented, UD-slice
   edges in the slice); phase 2 finishes inside that subgroup. Both phases
   run iterative deepening with admissible pruning tables computed at startup
   by BFS: combined slice×flip and slice×twist tables for phase 1, combined
   corner×slice×parity and edge×slice×parity tables for phase 2.
2. **Phase A — v1's ladder, unchanged.** Each cube is tried at max length 17,
   then 18, 19, 20, 22, over 6 views (3 axes × cube/inverse), 60M nodes per
   cube — so no cube ever does worse than the v1 entry (715,552).
3. **Phase B — the improvement pass v1's budgets starved.** v1 gave each
   (length, view) attempt as little as 1–3M nodes; the shorter two-phase
   solutions were there, just past those caps. Phase B spends a shared
   1.0B-node budget re-running the same attempt at total lengths from
   best−4 up to best−1 (d1max 13), worst cubes first: an 80M-node scouting
   round per view, then 300M deep rounds only on views that hit the cap.
   The first improvement found per cube is banked. On the practice set this
   turns v1's two 20-move cubes into 15 and 16 moves — the same per-instance
   points as the board's top entries on those cubes.
4. **Node budgets only — never the wall clock** — so two runs produce
   byte-identical outputs. Every solution is replayed on the scrambled cube
   inside the solver and only then returned.

## Measured (kit scorer, practice set)

- **Score 768,091** (passed 1, answered 10/10) vs v1's 715,552 on the same
  set and the house baseline's 564,967. Move counts: 16, 19, 18, **15**, 17,
  19, **16**, 19, 20, 17 (mean 17.9; v1 mean 18.5) — improvements on i004
  (20 → 15) and i007 (20 → 16), all other cubes identical to v1.
- Work per set: 255M nodes (Phase A) + at most 1.0B nodes (Phase B),
  ≈ 40 s of CPU at the ~32M nodes/s the WASM build sustains under Node,
  inside the 60 s wall; tables build in ~1–3 s. Repository ≈ 152 KB, far
  under the 1 MiB cap.
- Honest ceiling: the live pay line is 843,270 — 1,408 entries post the
  identical, evidently optimal per-instance values. v3 closes a third of
  the gap from v1 but does not reach that line; it is a strictly-better
  fallback-safe revision, not an optimal solver.

## Run locally

```sh
mkdir -p out
MAKEFUN_INPUT_DIR=practice/input MAKEFUN_OUTPUT_DIR=out node main.ts
```

`cube.wasm` is built from `rust/` (`cargo build --release --lib --target
wasm32-unknown-unknown`); the committed binary is what the entry runs.
