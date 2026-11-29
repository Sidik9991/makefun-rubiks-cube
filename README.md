# rubiks-cube-solver — a Kociemba two-phase solver

Entry for the make.fun bounty **rubiks-cube-solver-01-run-20261129**: a self-contained
`main.ts` (Node 22, standard library only, no dependencies) that reads the ten scrambled
cubes under `/input/<id>/cube.txt` and writes a solving move string to
`/output/<id>/solution.txt` for each — verified by replaying the moves on the cube
before writing.

[![make.fun · rubiks-cube-solver-01-run-20261129](https://make.fun/badge/rubiks-cube-solver-01-run-20261129.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)
[![rank](https://make.fun/badge/rubiks-cube-solver-01-run-20261129/Sidik9991/makefun-rubiks-cube/rank.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)
[![reward](https://make.fun/badge/rubiks-cube-solver-01-run-20261129/Sidik9991/makefun-rubiks-cube/reward.svg)](https://make.fun/bounty/rubiks-cube-solver-01-run-20261129)

Bounty: https://make.fun/bounty/rubiks-cube-solver-01-run-20261129

## How it solves

1. **Kociemba two-phase search.** Phase 1 drives the cube into the subgroup
   `<U, D, R2, F2, L2, B2>` (edges and corners oriented, UD-slice edges in the
   slice); phase 2 finishes inside that subgroup. Both phases run iterative
   deepening with admissible pruning tables computed at startup by BFS:
   combined slice×flip and slice×twist tables for phase 1, combined
   corner×slice×parity and edge×slice×parity tables for phase 2.
2. **Short-first ladder.** Each cube is tried at max length 17, then 18, 19, 20,
   22, over 6 views (3 axes × cube/inverse), with node-count budgets only —
   never the wall clock — so two runs produce byte-identical outputs.
3. **Self-verification.** Every solution is replayed on the scrambled cube and
   only written when it leaves the cube solved; a cube with no solution inside
   its budget gets an empty (valid, 0-point) answer instead of a wrong one.

## Measured (local grade, practice set)

- **Score 715,552** (passed 1, answered 10/10) vs house baseline 564,967 —
  mean 18.5 moves, median 19, worst 22, deterministic across two runs.
- Live pay line (rank 50) on the practice board: 715,552; top score 835,615
  (mean ~16.6 moves, near-optimal solutions the two-phase ceiling cannot
  reach: the short solutions need an optimal search, not a deeper two-phase).
- 30 self-generated random scrambles (16–18 moves, same distribution): mean
  18.47 moves, worst 22, every cube solved and verified.
- Wall time: ~12 s for a 10-cube set locally (startup ~1.2 s), well inside
  the 60 s budget; repository 25 KB, far under the 1 MiB cap.

## Run locally

```sh
mkdir -p out
MAKEFUN_INPUT_DIR=practice/input MAKEFUN_OUTPUT_DIR=out node main.ts
```
