// Rubik's Cube solver — Kociemba two-phase, written from scratch for
// rubiks-cube-solver-01-run-20261129 (make.fun).
//
// Architecture: cubie-level cube -> Kociemba coordinates (twist / flip /
// slice for phase 1; corner-perm / edge-perm / slice-perm for phase 2),
// move + pruning tables computed at startup by BFS (deterministic, no
// clock reads), IDA* two-phase search over 6 views (3 axes x cube/inverse)
// with node-count budgets only, so two runs produce identical bytes.
// Every solution is replayed on the cube and verified before it is written.
//
// Instance format: cube.txt is Kociemba's 54-letter facelet string, faces
// U R F D L B, nine facelets each, row by row as seen from outside.
// Moves: U R F D L B, each alone (quarter), with 2 (half) or ' (counter),
// one move in the half-turn metric. Score per instance:
// 200 + 800 * min(1, par/moves)^2, par = scramble length - 2 (14..16).
// 10 instances per set, one 60 s wall budget for the whole set.

import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const FACES = 'URFDLB';

// The six face turns as cubie permutations + orientation changes.
// Corners URF UFL ULB UBR DFR DLF DBL DRB (0..7); edges UR UF UL UB DR DF
// DL DB FR FL BL BR (0..11). A turn is applied as: new[to] = old[perm[to]].
const BASIC = [
  { cp: [3, 0, 1, 2, 4, 5, 6, 7], co: [0, 0, 0, 0, 0, 0, 0, 0], ep: [3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11], eo: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }, // U
  { cp: [4, 1, 2, 0, 7, 5, 6, 3], co: [2, 0, 0, 1, 1, 0, 0, 2], ep: [8, 1, 2, 3, 11, 5, 6, 7, 4, 9, 10, 0], eo: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }, // R
  { cp: [1, 5, 2, 3, 0, 4, 6, 7], co: [1, 2, 0, 0, 2, 1, 0, 0], ep: [0, 9, 2, 3, 4, 8, 6, 7, 1, 5, 10, 11], eo: [0, 1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0] }, // F
  { cp: [0, 1, 2, 3, 5, 6, 7, 4], co: [0, 0, 0, 0, 0, 0, 0, 0], ep: [0, 1, 2, 3, 5, 6, 7, 4, 8, 9, 10, 11], eo: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }, // D
  { cp: [0, 2, 6, 3, 4, 1, 5, 7], co: [0, 1, 2, 0, 0, 2, 1, 0], ep: [0, 1, 10, 3, 4, 5, 9, 7, 8, 2, 6, 11], eo: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }, // L
  { cp: [0, 1, 3, 7, 4, 5, 2, 6], co: [0, 0, 1, 2, 0, 0, 2, 1], ep: [0, 1, 2, 11, 4, 5, 6, 10, 8, 9, 3, 7], eo: [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 1] }, // B
];

const f = (face, n) => 9 * FACES.indexOf(face) + n - 1;
const CORNER_FACELET = [
  [f('U', 9), f('R', 1), f('F', 3)], [f('U', 7), f('F', 1), f('L', 3)],
  [f('U', 1), f('L', 1), f('B', 3)], [f('U', 3), f('B', 1), f('R', 3)],
  [f('D', 3), f('F', 9), f('R', 7)], [f('D', 1), f('L', 9), f('F', 7)],
  [f('D', 7), f('B', 9), f('L', 7)], [f('D', 9), f('R', 9), f('B', 7)],
];
const EDGE_FACELET = [
  [f('U', 6), f('R', 2)], [f('U', 8), f('F', 2)], [f('U', 4), f('L', 2)], [f('U', 2), f('B', 2)],
  [f('D', 6), f('R', 8)], [f('D', 2), f('F', 8)], [f('D', 4), f('L', 8)], [f('D', 8), f('B', 8)],
  [f('F', 6), f('R', 4)], [f('F', 4), f('L', 6)], [f('B', 6), f('L', 4)], [f('B', 4), f('R', 6)],
];
const CORNER_COLOR = ['URF', 'UFL', 'ULB', 'UBR', 'DFR', 'DLF', 'DBL', 'DRB'];
const EDGE_COLOR = ['UR', 'UF', 'UL', 'UB', 'DR', 'DF', 'DL', 'DB', 'FR', 'FL', 'BL', 'BR'];

const moveName = (m) => FACES[(m / 3) | 0] + ['', '2', "'"][m % 3];
// Inverse of a move number: quarter <-> counter-quarter, half stays.
const moveInv = (m) => (m % 3 === 1 ? m : m + (m % 3 === 0 ? 2 : -2));

// ---- cubie cube -----------------------------------------------------------
function solvedCubies() {
  return {
    cp: [0, 1, 2, 3, 4, 5, 6, 7], co: [0, 0, 0, 0, 0, 0, 0, 0],
    ep: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], eo: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  };
}
function cloneCubies(c) {
  return { cp: c.cp.slice(), co: c.co.slice(), ep: c.ep.slice(), eo: c.eo.slice() };
}
// Apply one BASIC face turn to cubies (state * turn).
function applyBasic(c, b) {
  const cp = new Array(8), co = new Array(8), ep = new Array(12), eo = new Array(12);
  for (let to = 0; to < 8; to++) { cp[to] = c.cp[b.cp[to]]; co[to] = (c.co[b.cp[to]] + b.co[to]) % 3; }
  for (let to = 0; to < 12; to++) { ep[to] = c.ep[b.ep[to]]; eo[to] = (c.eo[b.ep[to]] + b.eo[to]) % 2; }
  c.cp = cp; c.co = co; c.ep = ep; c.eo = eo;
}
// Apply move number m (face*3+power: 0 quarter, 1 half, 2 counter-quarter).
function applyMove(c, m) {
  const b = BASIC[(m / 3) | 0];
  const times = (m % 3) + 1;
  for (let k = 0; k < times; k++) applyBasic(c, b);
}
function isSolved(c) {
  for (let i = 0; i < 8; i++) if (c.cp[i] !== i || c.co[i] !== 0) return false;
  for (let i = 0; i < 12; i++) if (c.ep[i] !== i || c.eo[i] !== 0) return false;
  return true;
}
function toFacelets(c) {
  const out = new Array(54);
  for (let i = 0; i < 6; i++) out[9 * i + 4] = FACES[i];
  for (let i = 0; i < 8; i++) for (let n = 0; n < 3; n++) out[CORNER_FACELET[i][(n + c.co[i]) % 3]] = CORNER_COLOR[c.cp[i]][n];
  for (let i = 0; i < 12; i++) for (let n = 0; n < 2; n++) out[EDGE_FACELET[i][(n + c.eo[i]) % 2]] = EDGE_COLOR[c.ep[i]][n];
  return out.join('');
}
// Parse a 54-letter facelet string into cubies, or null when invalid.
function fromFacelets(s) {
  if (typeof s !== 'string' || !/^[URFDLB]{54}$/.test(s)) return null;
  for (let i = 0; i < 6; i++) if (s[9 * i + 4] !== FACES[i]) return null;
  const c = solvedCubies();
  const seenC = new Set();
  for (let i = 0; i < 8; i++) {
    let ori = 0;
    while (ori < 3 && s[CORNER_FACELET[i][ori]] !== 'U' && s[CORNER_FACELET[i][ori]] !== 'D') ori++;
    if (ori === 3) return null;
    const col1 = s[CORNER_FACELET[i][(ori + 1) % 3]];
    const col2 = s[CORNER_FACELET[i][(ori + 2) % 3]];
    const j = CORNER_COLOR.findIndex((cc) => cc[0] === s[CORNER_FACELET[i][ori]] && cc[1] === col1 && cc[2] === col2);
    if (j < 0 || seenC.has(j)) return null;
    seenC.add(j);
    c.cp[i] = j; c.co[i] = ori;
  }
  const seenE = new Set();
  for (let i = 0; i < 12; i++) {
    const a = s[EDGE_FACELET[i][0]], b = s[EDGE_FACELET[i][1]];
    let j = EDGE_COLOR.findIndex((ec) => ec[0] === a && ec[1] === b);
    let o = 0;
    if (j < 0) { j = EDGE_COLOR.findIndex((ec) => ec[0] === b && ec[1] === a); o = 1; }
    if (j < 0 || seenE.has(j)) return null;
    seenE.add(j);
    c.ep[i] = j; c.eo[i] = o;
  }
  if (toFacelets(c) !== s) return null;
  return c;
}
// Inverse of a cubie state: undo every move.
function invertCubies(c) {
  const inv = solvedCubies();
  for (let i = 0; i < 8; i++) { inv.cp[c.cp[i]] = i; inv.co[c.cp[i]] = (3 - c.co[i]) % 3; }
  for (let i = 0; i < 12; i++) { inv.ep[c.ep[i]] = i; inv.eo[c.ep[i]] = c.eo[i]; }
  return inv;
}

// ---- Kociemba coordinates -------------------------------------------------
// twist T in 0..2186 (co[0..6] base 3; co[7] follows from sum % 3 == 0)
// flip  F in 0..2047 (eo[0..10] base 2; eo[11] follows from even parity)
// slice S in 0..494  (combination index of the 4 UD-slice edge slots)
// corner perm CP in 0..40319, edge perm EP in 0..40319 (Lehmer code of the
// 8 U/D edges), slice perm SP in 0..23 (Lehmer code of the 4 slice edges).

const POW3 = [1, 3, 9, 27, 81, 243, 729];
const FACT = [1, 1, 2, 6, 24, 120, 720, 5040];
// C(n,k) for n<=12, k<=4.
const CNK = [];
for (let n = 0; n <= 12; n++) {
  CNK[n] = [];
  for (let k = 0; k <= 4; k++) {
    if (k > n) CNK[n][k] = 0;
    else if (k === 0) CNK[n][k] = 1;
    else { let v = 1; for (let i = 0; i < k; i++) v = (v * (n - i)) / (i + 1); CNK[n][k] = v; }
  }
}

function twistEncode(co) { let t = 0; for (let i = 0; i < 7; i++) t += co[i] * POW3[6 - i]; return t; }
function twistDecode(t, co) {
  let s = 0;
  for (let i = 6; i >= 0; i--) { co[i] = t % 3; t = (t / 3) | 0; s += co[i]; }
  co[7] = (3 - (s % 3)) % 3;
}
function flipEncode(eo) { let v = 0; for (let i = 0; i < 11; i++) v = (v << 1) | eo[i]; return v; }
function flipDecode(v, eo) {
  let s = 0;
  for (let i = 10; i >= 0; i--) { eo[i] = v & 1; v >>= 1; s += eo[i]; }
  eo[11] = s % 2;
}
// Slice: sorted slots p0<p1<p2<p3 holding a slice edge (ep in 8..11).
// Ranked so the solved state (slice edges in slots 8..11) is 0: the raw
// combination rank is subtracted from 494 = C(11,4)-1's complement base.
function sliceEncode(ep) {
  const p = [];
  for (let i = 0; i < 12; i++) if (ep[i] >= 8) p.push(i);
  return 494 - (CNK[p[0]][1] + CNK[p[1]][2] + CNK[p[2]][3] + CNK[p[3]][4]);
}
function sliceDecode(s, ep) {
  const p = [0, 0, 0, 0];
  let rem = 494 - s;
  for (let k = 3; k >= 0; k--) {
    let q = k; // smallest possible slot for this rank
    while (CNK[q + 1][k + 1] <= rem) q++;
    p[k] = q; rem -= CNK[q][k + 1];
  }
  // Canonical fill: slice edges 8,9,10,11 into p[0..3]; other edges 0..7
  // into the remaining slots in order.
  let si = 0, oi = 0;
  for (let i = 0; i < 12; i++) {
    if (si < 4 && p[si] === i) { ep[i] = 8 + si; si++; }
    else { ep[i] = oi; oi++; }
  }
}
// Lehmer code (factorial number system) over a permutation of 0..n-1.
function permEncode(a, n) {
  let v = 0;
  for (let i = 0; i < n - 1; i++) {
    let smaller = 0;
    for (let j = i + 1; j < n; j++) if (a[j] < a[i]) smaller++;
    v += smaller * FACT[n - 1 - i];
  }
  return v;
}
function permDecode(v, n, a) {
  const avail = [];
  for (let i = 0; i < n; i++) avail.push(i);
  for (let i = 0; i < n; i++) {
    const f = FACT[n - 1 - i];
    const d = (v / f) | 0;
    v -= d * f;
    a[i] = avail.splice(d, 1)[0];
  }
}
function cpEncode(cp) { return permEncode(cp, 8); }
function cpDecode(v, cp) { permDecode(v, 8, cp); }
// EP: Lehmer code of ep[0..7] (U/D edges, identities 0..7).
function epEncode(ep) { return permEncode(ep.slice(0, 8), 8); }
function epDecode(v, ep) {
  const a = new Array(8);
  permDecode(v, 8, a);
  for (let i = 0; i < 8; i++) ep[i] = a[i];
  for (let i = 8; i < 12; i++) ep[i] = i;
}
// SP: Lehmer code of the slice edges' order among slots 8..11.
function spEncode(ep) {
  const a = [ep[8] - 8, ep[9] - 8, ep[10] - 8, ep[11] - 8];
  return permEncode(a, 4);
}
function spDecode(v, ep) {
  for (let i = 0; i < 8; i++) ep[i] = i;
  const a = new Array(4);
  permDecode(v, 4, a);
  for (let i = 0; i < 4; i++) ep[8 + i] = 8 + a[i];
}

// ---- move tables (computed once at startup from the cubie model) ---------
// twistMove[T*18+m], flipMove[F*18+m], sliceMove[S*18+m],
// cpMove[CP*18+m], epMove[EP*18+m], spMove[SP*18+m].
let twistMove, flipMove, sliceMove, cpMove, epMove, spMove;
function buildMoveTables() {
  twistMove = new Uint16Array(2187 * 18);
  flipMove = new Uint16Array(2048 * 18);
  sliceMove = new Uint16Array(495 * 18);
  cpMove = new Uint16Array(40320 * 18);
  epMove = new Uint16Array(40320 * 18);
  spMove = new Uint16Array(24 * 18);
  let c;
  for (let t = 0; t < 2187; t++) {
    c = solvedCubies(); twistDecode(t, c.co);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); twistMove[t * 18 + m] = twistEncode(d.co); }
  }
  for (let v = 0; v < 2048; v++) {
    c = solvedCubies(); flipDecode(v, c.eo);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); flipMove[v * 18 + m] = flipEncode(d.eo); }
  }
  for (let s = 0; s < 495; s++) {
    c = solvedCubies(); sliceDecode(s, c.ep);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); sliceMove[s * 18 + m] = sliceEncode(d.ep); }
  }
  for (let v = 0; v < 40320; v++) {
    c = solvedCubies(); cpDecode(v, c.cp);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); cpMove[v * 18 + m] = cpEncode(d.cp); }
  }
  for (let v = 0; v < 40320; v++) {
    c = solvedCubies(); epDecode(v, c.ep);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); epMove[v * 18 + m] = epEncode(d.ep); }
  }
  for (let v = 0; v < 24; v++) {
    c = solvedCubies(); spDecode(v, c.ep);
    for (let m = 0; m < 18; m++) { const d = cloneCubies(c); applyMove(d, m); spMove[v * 18 + m] = spEncode(d.ep); }
  }
}

// Phase-2 moves only: U U2 U' D D2 D' R2 L2 F2 B2.
const P2MOVES = [0, 1, 2, 4, 7, 9, 10, 11, 13, 16];
const IN_P2 = new Uint8Array(18);
for (const m of P2MOVES) IN_P2[m] = 1;
// ---- pruning tables (combined coordinates, BFS from solved) -------------
// dist1 = max(sliceFlip[flip*495+slice], sliceTwist[twist*495+slice]):
//   how far the cube is from G1, in the slice+flip and slice+twist projections.
// dist2 = max(cpSpParity[(cp*24+sp)*2+parity], epSpParity[(ep*24+sp)*2+parity]):
//   how far a G1 state is from solved, in the corner/slice+parity and
//   edge/slice+parity projections. Combined tables prune far harder than
//   separate ones, which is what makes the search fast enough.
let sliceFlipPrun, sliceTwistPrun, cpSpParityPrun, epSpParityPrun;
function bfsSlice(moveA, nA) {
  const S = 495, size = nA * S;
  const depth = new Int8Array(size).fill(-1);
  const q = new Uint32Array(size);
  depth[0] = 0; q[0] = 0;
  let head = 0, tail = 1;
  while (head < tail) {
    const s = q[head++];
    const a = (s / S) | 0, b = s % S;
    const d = depth[s];
    const ba = a * 18, bb = b * 18;
    for (let m = 0; m < 18; m++) {
      const ns = moveA[ba + m] * S + sliceMove[bb + m];
      if (depth[ns] < 0) { depth[ns] = d + 1; q[tail++] = ns; }
    }
  }
  return depth;
}
function bfsParity(moveA) {
  const size = 40320 * 24 * 2;
  const depth = new Int8Array(size).fill(-1);
  const q = new Uint32Array(size);
  depth[0] = 0; q[0] = 0;
  let head = 0, tail = 1;
  while (head < tail) {
    const s = q[head++];
    const a = (s / 48) | 0, r = s % 48, b = (r / 2) | 0, p = r % 2;
    const d = depth[s];
    const ba = a * 18, bb = b * 18;
    for (let k = 0; k < P2MOVES.length; k++) {
      const m = P2MOVES[k];
      const ns = (moveA[ba + m] * 24 + spMove[bb + m]) * 2 + (p ^ (m % 3 === 1 ? 0 : 1));
      if (depth[ns] < 0) { depth[ns] = d + 1; q[tail++] = ns; }
    }
  }
  return depth;
}
function buildPruningTables() {
  sliceFlipPrun = bfsSlice(flipMove, 2048);
  sliceTwistPrun = bfsSlice(twistMove, 2187);
  cpSpParityPrun = bfsParity(cpMove);
  epSpParityPrun = bfsParity(epMove);
}

// ---- whole-cube views (3 axes x cube/inverse) ------------------------------
// Facelet 3D coordinates: for facelet (face, row, col), position + outward
// normal, with x right, y up, z toward the viewer (F). Rows/cols as the face
// is seen from outside, U up, F at the bottom of U's picture / top of D's.
function faceletGeom(face, r, c) {
  switch (face) {
    case 0: return { p: [c - 1, 1, r - 1], n: [0, 1, 0] };   // U
    case 1: return { p: [1, 1 - r, 1 - c], n: [1, 0, 0] };   // R
    case 2: return { p: [c - 1, 1 - r, 1], n: [0, 0, 1] };   // F
    case 3: return { p: [c - 1, -1, 1 - r], n: [0, -1, 0] }; // D
    case 4: return { p: [-1, 1 - r, c - 1], n: [-1, 0, 0] }; // L
    default: return { p: [1 - c, 1 - r, -1], n: [0, 0, -1] }; // B
  }
}
function rotVec(v, kind) {
  const [x, y, z] = v;
  if (kind === 1) return [x, -z, y];   // +90 deg about x (U -> F)
  return [-y, x, z];                   // +90 deg about z (R -> U)
}
function buildRotPerm(kind) {
  const geom = [];
  const byKey = new Map();
  for (let i = 0; i < 54; i++) {
    const face = (i / 9) | 0, r = ((i % 9) / 3) | 0, c = i % 3;
    const g = faceletGeom(face, r, c);
    geom.push(g);
    byKey.set(g.p.join(',') + '|' + g.n.join(','), i);
  }
  const perm = new Array(54);
  for (let i = 0; i < 54; i++) {
    const p = rotVec(geom[i].p, kind), n = rotVec(geom[i].n, kind);
    perm[i] = byKey.get(p.join(',') + '|' + n.join(','));
  }
  return perm;
}
// All 24 whole-cube rotations, generated from rotX90 and rotZ90 by
// composition (they generate the rotation group). Each entry: the facelet
// permutation, the face map (old face -> new face) and its inverse.
let ROTATIONS = [];
function composeRot(a, b) {
  // Apply a, then b: facelet i -> b.perm[a.perm[i]]; faces compose likewise.
  const perm = new Array(54);
  for (let i = 0; i < 54; i++) perm[i] = b.perm[a.perm[i]];
  const faceMap = [0, 0, 0, 0, 0, 0];
  for (let f = 0; f < 6; f++) faceMap[f] = b.faceMap[a.faceMap[f]];
  const faceInv = [0, 0, 0, 0, 0, 0];
  for (let f = 0; f < 6; f++) faceInv[faceMap[f]] = f;
  return { perm, faceMap, faceInv };
}
function buildViews() {
  const mk = (perm) => {
    const faceMap = [0, 0, 0, 0, 0, 0];
    for (let f = 0; f < 6; f++) faceMap[f] = (perm[9 * f + 4] / 9) | 0;
    const faceInv = [0, 0, 0, 0, 0, 0];
    for (let f = 0; f < 6; f++) faceInv[faceMap[f]] = f;
    return { perm, faceMap, faceInv };
  };
  const id = Array.from({ length: 54 }, (_, i) => i);
  const seen = new Map();
  const queue = [mk(id)];
  seen.set(id.join(','), 0);
  ROTATIONS = [queue[0]];
  const gens = [mk(buildRotPerm(1)), mk(buildRotPerm(2))];
  for (let h = 0; h < queue.length; h++) {
    for (const g of gens) {
      const c = composeRot(queue[h], g);
      const key = c.perm.join(',');
      if (!seen.has(key)) {
        seen.set(key, ROTATIONS.length);
        ROTATIONS.push(c);
        queue.push(c);
      }
    }
  }
  // 48 views: 24 rotations x {cube, inverse}.
  VIEWS = [];
  for (let r = 0; r < ROTATIONS.length; r++) {
    VIEWS.push({ rot: r, inv: false });
    VIEWS.push({ rot: r, inv: true });
  }
}
// Rotate a facelet string: move each facelet geometrically, and rename its
// colour letter by the face map (a rotated cube is re-expressed in the
// standard frame, where the centre at each face is that face's own letter).
function applyFaceletPerm(s, perm, faceMap) {
  const out = new Array(54);
  for (let i = 0; i < 54; i++) out[perm[i]] = FACES[faceMap[FACES.indexOf(s[i])]];
  return out.join('');
}
// View: {rot: index into ROTATIONS, inv: boolean}. Returns cubies of the
// transformed cube, or null when the transform fails to parse.
function viewCube(cube, view) {
  let s = toFacelets(cube);
  if (view.rot !== 0) s = applyFaceletPerm(s, ROTATIONS[view.rot].perm, ROTATIONS[view.rot].faceMap);
  let c = fromFacelets(s);
  if (c === null) return null;
  if (view.inv) c = invertCubies(c);
  return c;
}
// Map a solution of the view cube back to moves on the original cube.
function unmapMoves(moves, view) {
  let out = moves.slice();
  if (view.inv) out = out.reverse().map(moveInv);
  if (view.rot !== 0) {
    const inv = ROTATIONS[view.rot].faceInv;
    out = out.map((m) => inv[(m / 3) | 0] * 3 + (m % 3));
  }
  return out;
}
let VIEWS = [];

// ---- two-phase search -----------------------------------------------------
// Kociemba's control flow: phase 1 by iterative deepening on its depth d1
// (phase 2 is tried only when a prefix of exactly length d1 lands in G1,
// never at intermediate G1 nodes); phase 2 by iterative deepening on d2
// from its lower bound up. The first solution found at a given maxLen is
// kept (first=true); shorter lengths are tried first via the attempt ladder.
// One shared node counter bounds the whole attempt; budgets are node counts
// only, never the wall clock, so two runs produce identical bytes.
const OPP = [3, 4, 5, 0, 1, 2];
let spent = 0, nodeCap = 0, stopSearch = false;
let bestMoves = null, bestLen = 0;
let searchCube = null;
const path = new Int8Array(32);

function dist1Of(T, F, S) {
  const a = sliceFlipPrun[F * 495 + S];
  const b = sliceTwistPrun[T * 495 + S];
  return a > b ? a : b;
}
function dist2Of(cp, ep, sp, parity) {
  const a = cpSpParityPrun[(cp * 24 + sp) * 2 + parity];
  const b = epSpParityPrun[(ep * 24 + sp) * 2 + parity];
  return a > b ? a : b;
}
function cornerParityOf(cp) {
  let inv = 0;
  for (let i = 0; i < 8; i++) for (let j = i + 1; j < 8; j++) if (cp[j] < cp[i]) inv++;
  return inv % 2;
}

function phase2(depth, togo, cp, ep, sp, parity, last) {
  if (++spent > nodeCap) { stopSearch = true; return false; }
  if (togo === 0) return dist2Of(cp, ep, sp, parity) === 0;
  if (dist2Of(cp, ep, sp, parity) > togo) return false;
  for (let k = 0; k < P2MOVES.length; k++) {
    const m = P2MOVES[k];
    const face = (m / 3) | 0;
    if (last < 6) {
      if (face === last) continue;
      if (face === OPP[last] && face < last) continue;
    }
    path[depth] = m;
    if (phase2(depth + 1, togo - 1, cpMove[cp * 18 + m], epMove[ep * 18 + m],
      spMove[sp * 18 + m], parity ^ (m % 3 === 1 ? 0 : 1), face)) return true;
    if (stopSearch) return false;
  }
  return false;
}

// Try phase 2 after a phase-1 prefix of exactly length d1.
function startPhase2(d1) {
  const c = cloneCubies(searchCube);
  for (let i = 0; i < d1; i++) applyMove(c, path[i]);
  const cp = cpEncode(c.cp), ep = epEncode(c.ep), sp = spEncode(c.ep);
  const parity = cornerParityOf(c.cp);
  const d2min = dist2Of(cp, ep, sp, parity);
  const last = d1 === 0 ? 6 : (path[d1 - 1] / 3) | 0;
  for (let d2 = d2min; d1 + d2 < bestLen; d2++) {
    if (phase2(d1, d2, cp, ep, sp, parity, last)) {
      bestMoves = Array.from(path.slice(0, d1 + d2));
      bestLen = d1 + d2;
      return true;
    }
    if (stopSearch) return false;
  }
  return false;
}

function phase1(depth, togo, T, F, S, last) {
  if (++spent > nodeCap) { stopSearch = true; return; }
  if (togo === 0) {
    // Only at exactly depth d1, and only when the last phase-1 move is not
    // itself a phase-2 move (that move belongs in phase 2 instead).
    if (dist1Of(T, F, S) === 0 && (depth === 0 || !IN_P2[path[depth - 1]])) {
      if (startPhase2(depth)) stopSearch = true;
    }
    return;
  }
  if (dist1Of(T, F, S) > togo) return;
  for (let m = 0; m < 18; m++) {
    const face = (m / 3) | 0;
    if (last < 6) {
      if (face === last) continue;
      if (face === OPP[last] && face < last) continue;
    }
    path[depth] = m;
    phase1(depth + 1, togo - 1, twistMove[T * 18 + m], flipMove[F * 18 + m],
      sliceMove[S * 18 + m], face);
    if (stopSearch) return;
  }
}

// One bounded attempt: two-phase search up to maxLen moves on one view.
// `spent` is the per-cube counter (reset by solveCube, never here); the
// attempt stops at the earlier of its per-view cap and the step deadline.
function attempt(cube, maxLen, viewCap, stepDeadline, d1max = 12) {
  stopSearch = false;
  bestMoves = null; bestLen = maxLen + 1;
  searchCube = cube;
  nodeCap = stepDeadline === undefined ? spent + viewCap : Math.min(spent + viewCap, stepDeadline);
  const T = twistEncode(cube.co), F = flipEncode(cube.eo), S = sliceEncode(cube.ep);
  for (let d1 = 0; d1 < bestLen && d1 <= d1max && !stopSearch; d1++) {
    phase1(0, d1, T, F, S, 6);
  }
  return { found: bestMoves, nodes: spent };
}

// Per-cube budget: 60M nodes shared across the ladder (node-count budgets
// only, never the wall clock). Shares: short lengths first (a 17 found
// cheaply beats an 18), with the 22-move fallback always reserved.
const CUBE_CAP = 60000000;
const LADDER = [
  { maxLen: 17, share: 0.10 },
  { maxLen: 18, share: 0.30 },
  { maxLen: 19, share: 0.30 },
  { maxLen: 20, share: 0.15 },
  { maxLen: 22, share: 0.15 },
];
// 6 views: 3 axes x {cube, inverse}. (All 48 rotations were tested on the
// stubborn practice cubes at L18/L19 and found nothing the 6 do not.)
const SOLVE_VIEWS = [
  { rot: 0, inv: false }, { rot: 1, inv: false }, { rot: 2, inv: false },
  { rot: 0, inv: true }, { rot: 1, inv: true }, { rot: 2, inv: true },
];

function solveCube(cube) {
  spent = 0;
  let cum = 0;
  for (const step of LADDER) {
    cum += step.share * CUBE_CAP;
    const stepDeadline = cum;
    const viewCap = (step.share * CUBE_CAP) / SOLVE_VIEWS.length;
    for (const view of SOLVE_VIEWS) {
      if (spent >= stepDeadline) break;
      const vc = viewCube(cube, view);
      if (vc === null) continue;
      const r = attempt(vc, step.maxLen, viewCap, stepDeadline);
      if (r.found) {
        const moves = unmapMoves(r.found, view);
        const chk = cloneCubies(cube);
        for (const m of moves) applyMove(chk, m);
        if (isSolved(chk)) return { moves, maxLen: step.maxLen, view, nodes: spent };
      }
    }
  }
  return null;
}

// ---- entry point ----------------------------------------------------------
function main() {
  const I = process.env.MAKEFUN_INPUT_DIR ?? '/input';
  const O = process.env.MAKEFUN_OUTPUT_DIR ?? '/output';
  buildMoveTables();
  buildPruningTables();
  buildViews();
  for (const id of readdirSync(I).sort()) {
    const cube = fromFacelets(readFileSync(join(I, id, 'cube.txt'), 'utf8').trim());
    let moves = [];
    if (cube !== null) {
      const r = solveCube(cube);
      if (r !== null) moves = r.moves;
    }
    mkdirSync(join(O, id), { recursive: true });
    writeFileSync(join(O, id, 'solution.txt'), moves.map(moveName).join(' ') + '\n');
    process.stderr.write(id + ': ' + moves.length + ' moves\n');
  }
}

import { pathToFileURL } from 'node:url';
if (import.meta.url === pathToFileURL(process.argv[1]).href) main();

function getTables() {
  return { twistMove, flipMove, sliceMove, cpMove, epMove, spMove,
    sliceFlipPrun, sliceTwistPrun, cpSpParityPrun, epSpParityPrun };
}
export {
  fromFacelets, toFacelets, applyMove, applyBasic, cloneCubies, invertCubies,
  isSolved, solvedCubies, moveName, moveInv,
  twistEncode, twistDecode, flipEncode, flipDecode, sliceEncode, sliceDecode,
  cpEncode, cpDecode, epEncode, epDecode, spEncode, spDecode,
  buildMoveTables, buildPruningTables, buildViews, viewCube, solveCube, attempt, BASIC,
  getTables, VIEWS, ROTATIONS, SOLVE_VIEWS,
};
