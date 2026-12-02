// Rubik's Cube solver core — fresh Rust implementation for
// rubiks-cube-solver-01-run-20261129 v2 (WASM entry).
// Cubie model + Kociemba coordinates + two-phase (ported logic from the v1
// JS entry, rewritten) + pattern-database IDA* optimal search.

pub const FACES: &[u8; 6] = b"URFDLB";

// BASIC[face] = {cp, co, ep, eo} for one quarter turn of that face.
// Corners URF UFL ULB UBR DFR DLF DBL DRB; edges UR UF UL UB DR DF DL DB FR FL BL BR.
pub const BASIC_CP: [[u8; 8]; 6] = [
    [3, 0, 1, 2, 4, 5, 6, 7],
    [4, 1, 2, 0, 7, 5, 6, 3],
    [1, 5, 2, 3, 0, 4, 6, 7],
    [0, 1, 2, 3, 5, 6, 7, 4],
    [0, 2, 6, 3, 4, 1, 5, 7],
    [0, 1, 3, 7, 4, 5, 2, 6],
];
pub const BASIC_CO: [[u8; 8]; 6] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [2, 0, 0, 1, 1, 0, 0, 2],
    [1, 2, 0, 0, 2, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 2, 0, 0, 2, 1, 0],
    [0, 0, 1, 2, 0, 0, 2, 1],
];
pub const BASIC_EP: [[u8; 12]; 6] = [
    [3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11],
    [8, 1, 2, 3, 11, 5, 6, 7, 4, 9, 10, 0],
    [0, 9, 2, 3, 4, 8, 6, 7, 1, 5, 10, 11],
    [0, 1, 2, 3, 5, 6, 7, 4, 8, 9, 10, 11],
    [0, 1, 10, 3, 4, 5, 9, 7, 8, 2, 6, 11],
    [0, 1, 2, 11, 4, 5, 6, 10, 8, 9, 3, 7],
];
pub const BASIC_EO: [[u8; 12]; 6] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 1],
];

pub const OPP: [usize; 6] = [3, 4, 5, 0, 1, 2];

#[inline]
pub fn move_name(m: usize) -> String {
    let face = (FACES[m / 3]) as char;
    let suf = ["", "2", "'"][m % 3];
    format!("{}{}", face, suf)
}
#[inline]
pub fn move_inv(m: usize) -> usize {
    if m % 3 == 1 {
        m
    } else if m % 3 == 0 {
        m + 2
    } else {
        m - 2
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cube {
    pub cp: [u8; 8],
    pub co: [u8; 8],
    pub ep: [u8; 12],
    pub eo: [u8; 12],
}

impl Cube {
    pub fn solved() -> Self {
        Cube {
            cp: [0, 1, 2, 3, 4, 5, 6, 7],
            co: [0; 8],
            ep: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            eo: [0; 12],
        }
    }
    #[inline]
    pub fn apply_basic(&mut self, b: usize) {
        let mut cp = [0u8; 8];
        let mut co = [0u8; 8];
        let mut ep = [0u8; 12];
        let mut eo = [0u8; 12];
        for to in 0..8 {
            cp[to] = self.cp[BASIC_CP[b][to] as usize];
            co[to] = (self.co[BASIC_CP[b][to] as usize] + BASIC_CO[b][to]) % 3;
        }
        for to in 0..12 {
            ep[to] = self.ep[BASIC_EP[b][to] as usize];
            eo[to] = (self.eo[BASIC_EP[b][to] as usize] + BASIC_EO[b][to]) % 2;
        }
        self.cp = cp;
        self.co = co;
        self.ep = ep;
        self.eo = eo;
    }
    #[inline]
    pub fn apply_move(&mut self, m: usize) {
        let b = m / 3;
        let times = (m % 3) + 1;
        for _ in 0..times {
            self.apply_basic(b);
        }
    }
    pub fn is_solved(&self) -> bool {
        self.cp == [0, 1, 2, 3, 4, 5, 6, 7]
            && self.co == [0; 8]
            && self.ep == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
            && self.eo == [0; 12]
    }
    pub fn invert(&self) -> Self {
        let mut inv = Self::solved();
        for i in 0..8 {
            inv.cp[self.cp[i] as usize] = i as u8;
            inv.co[self.cp[i] as usize] = (3 - self.co[i]) % 3;
        }
        for i in 0..12 {
            inv.ep[self.ep[i] as usize] = i as u8;
            inv.eo[self.ep[i] as usize] = self.eo[i];
        }
        inv
    }
}

fn face_idx(face: u8, n: usize) -> usize {
    9 * FACES.iter().position(|&f| f == face).unwrap() + n - 1
}

pub const CORNER_FACELET: [[usize; 3]; 8] = [
    [8, 9, 20],   // URF: U9 R1 F3
    [6, 18, 38],  // UFL: U7 F1 L3
    [0, 36, 47],  // ULB: U1 L1 B3
    [2, 45, 11],  // UBR: U3 B1 R3
    [29, 26, 15], // DFR: D3 F9 R7
    [27, 44, 24], // DLF: D1 L9 F7
    [33, 53, 42], // DBL: D7 B9 L7
    [35, 17, 51], // DRB: D9 R9 B7
];
pub const EDGE_FACELET: [[usize; 2]; 12] = [
    [5, 10],  // UR: U6 R2
    [7, 19],  // UF: U8 F2
    [3, 37],  // UL: U4 L2
    [1, 46],  // UB: U2 B2
    [32, 16], // DR: D6 R8
    [28, 25], // DF: D2 F8
    [30, 43], // DL: D4 L8
    [34, 52], // DB: D8 B8
    [23, 12], // FR: F6 R4
    [21, 41], // FL: F4 L6
    [50, 39], // BL: B6 L4
    [48, 14], // BR: B4 R6
];
pub const CORNER_COLOR: [&str; 8] = ["URF", "UFL", "ULB", "UBR", "DFR", "DLF", "DBL", "DRB"];
pub const EDGE_COLOR: [&str; 12] = [
    "UR", "UF", "UL", "UB", "DR", "DF", "DL", "DB", "FR", "FL", "BL", "BR",
];

pub fn to_facelets(c: &Cube) -> String {
    let mut out = [b' '; 54];
    for i in 0..6 {
        out[9 * i + 4] = FACES[i];
    }
    for i in 0..8 {
        for n in 0..3 {
            out[CORNER_FACELET[i][(n + c.co[i] as usize) % 3]] =
                CORNER_COLOR[c.cp[i] as usize].as_bytes()[n];
        }
    }
    for i in 0..12 {
        for n in 0..2 {
            out[EDGE_FACELET[i][(n + c.eo[i] as usize) % 2]] =
                EDGE_COLOR[c.ep[i] as usize].as_bytes()[n];
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn from_facelets(s: &str) -> Option<Cube> {
    let b = s.as_bytes();
    if b.len() != 54 || !b.iter().all(|&x| FACES.contains(&x)) {
        return None;
    }
    for i in 0..6 {
        if b[9 * i + 4] != FACES[i] {
            return None;
        }
    }
    let mut c = Cube::solved();
    let mut seen_c = [false; 8];
    for i in 0..8 {
        let mut ori = 0;
        while ori < 3 && b[CORNER_FACELET[i][ori]] != b'U' && b[CORNER_FACELET[i][ori]] != b'D' {
            ori += 1;
        }
        if ori == 3 {
            return None;
        }
        let c0 = b[CORNER_FACELET[i][ori]] as char;
        let c1 = b[CORNER_FACELET[i][(ori + 1) % 3]] as char;
        let c2 = b[CORNER_FACELET[i][(ori + 2) % 3]] as char;
        let j = CORNER_COLOR
            .iter()
            .position(|cc| cc.as_bytes()[0] as char == c0 && cc.as_bytes()[1] as char == c1 && cc.as_bytes()[2] as char == c2)?;
        if seen_c[j] {
            return None;
        }
        seen_c[j] = true;
        c.cp[i] = j as u8;
        c.co[i] = ori as u8;
    }
    let mut seen_e = [false; 12];
    for i in 0..12 {
        let a = b[EDGE_FACELET[i][0]] as char;
        let bb = b[EDGE_FACELET[i][1]] as char;
        let mut j = EDGE_COLOR
            .iter()
            .position(|ec| ec.as_bytes()[0] as char == a && ec.as_bytes()[1] as char == bb);
        let mut o = 0u8;
        if j.is_none() {
            j = EDGE_COLOR
                .iter()
                .position(|ec| ec.as_bytes()[0] as char == bb && ec.as_bytes()[1] as char == a);
            o = 1;
        }
        let j = j?;
        if seen_e[j] {
            return None;
        }
        seen_e[j] = true;
        c.ep[i] = j as u8;
        c.eo[i] = o;
    }
    if to_facelets(&c) != s {
        return None;
    }
    Some(c)
}

// ---- Kociemba coordinates ----
pub const POW3: [usize; 7] = [1, 3, 9, 27, 81, 243, 729];
pub const FACT: [usize; 8] = [1, 1, 2, 6, 24, 120, 720, 5040];

pub fn cnk(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    if k == 0 {
        return 1;
    }
    let mut v = 1usize;
    for i in 0..k {
        v = v * (n - i) / (i + 1);
    }
    v
}

pub fn twist_encode(co: &[u8; 8]) -> usize {
    let mut t = 0;
    for i in 0..7 {
        t += co[i] as usize * POW3[6 - i];
    }
    t
}
pub fn twist_decode(mut t: usize) -> [u8; 8] {
    let mut co = [0u8; 8];
    let mut s = 0;
    for i in (0..7).rev() {
        co[i] = (t % 3) as u8;
        t /= 3;
        s += co[i] as usize;
    }
    co[7] = ((3 - (s % 3)) % 3) as u8;
    co
}
pub fn flip_encode(eo: &[u8; 12]) -> usize {
    let mut v = 0;
    for i in 0..11 {
        v = (v << 1) | eo[i] as usize;
    }
    v
}
pub fn flip_decode(mut v: usize) -> [u8; 12] {
    let mut eo = [0u8; 12];
    let mut s = 0;
    for i in (0..11).rev() {
        eo[i] = (v & 1) as u8;
        v >>= 1;
        s += eo[i] as usize;
    }
    eo[11] = (s % 2) as u8;
    eo
}
pub fn slice_encode(ep: &[u8; 12]) -> usize {
    let mut p = [0usize; 4];
    let mut n = 0;
    for i in 0..12 {
        if ep[i] >= 8 {
            p[n] = i;
            n += 1;
        }
    }
    494 - (cnk(p[0], 1) + cnk(p[1], 2) + cnk(p[2], 3) + cnk(p[3], 4))
}
pub fn slice_decode(s: usize) -> [u8; 12] {
    let mut p = [0usize; 4];
    let mut rem = 494 - s;
    for k in (0..4).rev() {
        let mut q = k;
        while cnk(q + 1, k + 1) <= rem {
            q += 1;
        }
        p[k] = q;
        rem -= cnk(q, k + 1);
    }
    let mut ep = [0u8; 12];
    let (mut si, mut oi) = (0usize, 0usize);
    for i in 0..12 {
        if si < 4 && p[si] == i {
            ep[i] = (8 + si) as u8;
            si += 1;
        } else {
            ep[i] = oi as u8;
            oi += 1;
        }
    }
    ep
}
pub fn perm_encode(a: &[u8]) -> usize {
    let n = a.len();
    let mut v = 0;
    for i in 0..n - 1 {
        let mut smaller = 0;
        for j in i + 1..n {
            if a[j] < a[i] {
                smaller += 1;
            }
        }
        v += smaller * FACT[n - 1 - i];
    }
    v
}
pub fn perm_decode(mut v: usize, n: usize) -> Vec<u8> {
    let mut avail: Vec<u8> = (0..n as u8).collect();
    let mut a = vec![0u8; n];
    for i in 0..n {
        let f = FACT[n - 1 - i];
        let d = v / f;
        v -= d * f;
        a[i] = avail.remove(d);
    }
    a
}
pub fn cp_encode(cp: &[u8; 8]) -> usize {
    perm_encode(cp)
}
pub fn cp_decode(v: usize) -> [u8; 8] {
    let a = perm_decode(v, 8);
    let mut cp = [0u8; 8];
    cp.copy_from_slice(&a);
    cp
}
pub fn ep_encode(ep: &[u8; 12]) -> usize {
    perm_encode(&ep[0..8])
}
pub fn ep_decode(v: usize) -> [u8; 12] {
    let a = perm_decode(v, 8);
    let mut ep = [0u8; 12];
    ep[0..8].copy_from_slice(&a);
    for i in 8..12 {
        ep[i] = i as u8;
    }
    ep
}
pub fn sp_encode(ep: &[u8; 12]) -> usize {
    let a = [ep[8] - 8, ep[9] - 8, ep[10] - 8, ep[11] - 8];
    perm_encode(&a)
}
pub fn sp_decode(v: usize) -> [u8; 12] {
    let mut ep = [0u8; 12];
    for i in 0..8 {
        ep[i] = i as u8;
    }
    let a = perm_decode(v, 4);
    for i in 0..4 {
        ep[8 + i] = 8 + a[i];
    }
    ep
}

// ---- move tables + pruning tables ----
pub struct Tables {
    pub twist_move: Vec<u16>,
    pub flip_move: Vec<u16>,
    pub slice_move: Vec<u16>,
    pub cp_move: Vec<u16>,
    pub ep_move: Vec<u16>,
    pub sp_move: Vec<u16>,
    pub slice_flip_prun: Vec<i8>,
    pub slice_twist_prun: Vec<i8>,
    pub cp_sp_parity_prun: Vec<i8>,
    pub ep_sp_parity_prun: Vec<i8>,
}

pub const P2MOVES: [usize; 10] = [0, 1, 2, 4, 7, 9, 10, 11, 13, 16];

impl Tables {
    pub fn build() -> Self {
        let mut twist_move = vec![0u16; 2187 * 18];
        let mut flip_move = vec![0u16; 2048 * 18];
        let mut slice_move = vec![0u16; 495 * 18];
        let mut cp_move = vec![0u16; 40320 * 18];
        let mut ep_move = vec![0u16; 40320 * 18];
        let mut sp_move = vec![0u16; 24 * 18];
        for t in 0..2187 {
            let mut c = Cube::solved();
            c.co = twist_decode(t);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                twist_move[t * 18 + m] = twist_encode(&d.co) as u16;
            }
        }
        for v in 0..2048 {
            let mut c = Cube::solved();
            c.eo = flip_decode(v);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                flip_move[v * 18 + m] = flip_encode(&d.eo) as u16;
            }
        }
        for s in 0..495 {
            let mut c = Cube::solved();
            c.ep = slice_decode(s);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                slice_move[s * 18 + m] = slice_encode(&d.ep) as u16;
            }
        }
        for v in 0..40320 {
            let mut c = Cube::solved();
            c.cp = cp_decode(v);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                cp_move[v * 18 + m] = cp_encode(&d.cp) as u16;
            }
        }
        for v in 0..40320 {
            let mut c = Cube::solved();
            c.ep = ep_decode(v);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                ep_move[v * 18 + m] = ep_encode(&d.ep) as u16;
            }
        }
        for v in 0..24 {
            let mut c = Cube::solved();
            c.ep = sp_decode(v);
            for m in 0..18 {
                let mut d = c;
                d.apply_move(m);
                sp_move[v * 18 + m] = sp_encode(&d.ep) as u16;
            }
        }
        let slice_flip_prun = bfs_slice(&flip_move, &slice_move, 2048);
        let slice_twist_prun = bfs_slice(&twist_move, &slice_move, 2187);
        let cp_sp_parity_prun = bfs_parity(&cp_move, &sp_move);
        let ep_sp_parity_prun = bfs_parity(&ep_move, &sp_move);
        Tables {
            twist_move,
            flip_move,
            slice_move,
            cp_move,
            ep_move,
            sp_move,
            slice_flip_prun,
            slice_twist_prun,
            cp_sp_parity_prun,
            ep_sp_parity_prun,
        }
    }
    #[inline]
    pub fn dist1(&self, t: usize, f: usize, s: usize) -> i8 {
        let a = self.slice_flip_prun[f * 495 + s];
        let b = self.slice_twist_prun[t * 495 + s];
        if a > b {
            a
        } else {
            b
        }
    }
    #[inline]
    pub fn dist2(&self, cp: usize, ep: usize, sp: usize, parity: usize) -> i8 {
        let a = self.cp_sp_parity_prun[(cp * 24 + sp) * 2 + parity];
        let b = self.ep_sp_parity_prun[(ep * 24 + sp) * 2 + parity];
        if a > b {
            a
        } else {
            b
        }
    }
}

fn bfs_slice(move_a: &[u16], slice_move: &[u16], n_a: usize) -> Vec<i8> {
    let s_n = 495usize;
    let size = n_a * s_n;
    let mut depth = vec![-1i8; size];
    let mut q = vec![0u32; size];
    depth[0] = 0;
    q[0] = 0;
    let (mut head, mut tail) = (0usize, 1usize);
    while head < tail {
        let s = q[head] as usize;
        head += 1;
        let a = s / s_n;
        let b = s % s_n;
        let d = depth[s];
        let ba = a * 18;
        let bb = b * 18;
        for m in 0..18 {
            let ns = move_a[ba + m] as usize * s_n + slice_move[bb + m] as usize;
            if depth[ns] < 0 {
                depth[ns] = d + 1;
                q[tail] = ns as u32;
                tail += 1;
            }
        }
    }
    depth
}

fn bfs_parity(move_a: &[u16], sp_move: &[u16]) -> Vec<i8> {
    let size = 40320 * 24 * 2;
    let mut depth = vec![-1i8; size];
    let mut q = vec![0u32; size];
    depth[0] = 0;
    q[0] = 0;
    let (mut head, mut tail) = (0usize, 1usize);
    while head < tail {
        let s = q[head] as usize;
        head += 1;
        let a = s / 48;
        let r = s % 48;
        let b = r / 2;
        let p = r % 2;
        let d = depth[s];
        let ba = a * 18;
        let bb = b * 18;
        for &m in P2MOVES.iter() {
            let ns = (move_a[ba + m] as usize * 24 + sp_move[bb + m] as usize) * 2
                + (p ^ if m % 3 == 1 { 0 } else { 1 });
            if depth[ns] < 0 {
                depth[ns] = d + 1;
                q[tail] = ns as u32;
                tail += 1;
            }
        }
    }
    depth
}

// ---- whole-cube views (24 rotations x {cube, inverse}) ----
fn facelet_geom(face: usize, r: usize, c: usize) -> ([i32; 3], [i32; 3]) {
    match face {
        0 => ([c as i32 - 1, 1, r as i32 - 1], [0, 1, 0]),
        1 => ([1, 1 - r as i32, 1 - c as i32], [1, 0, 0]),
        2 => ([c as i32 - 1, 1 - r as i32, 1], [0, 0, 1]),
        3 => ([c as i32 - 1, -1, 1 - r as i32], [0, -1, 0]),
        4 => ([-1, 1 - r as i32, c as i32 - 1], [-1, 0, 0]),
        _ => ([1 - c as i32, 1 - r as i32, -1], [0, 0, -1]),
    }
}

fn rot_vec(v: [i32; 3], kind: usize) -> [i32; 3] {
    let [x, y, z] = v;
    if kind == 1 {
        [x, -z, y]
    } else {
        [-y, x, z]
    }
}

#[derive(Clone)]
pub struct Rotation {
    pub perm: [usize; 54],
    pub face_map: [usize; 6],
    pub face_inv: [usize; 6],
}

fn build_rot_perm(kind: usize) -> [usize; 54] {
    let mut geom: Vec<([i32; 3], [i32; 3])> = Vec::with_capacity(54);
    let mut by_key: std::collections::HashMap<([i32; 3], [i32; 3]), usize> =
        std::collections::HashMap::new();
    for i in 0..54 {
        let face = i / 9;
        let r = (i % 9) / 3;
        let c = i % 3;
        let g = facelet_geom(face, r, c);
        geom.push(g);
        by_key.insert(g, i);
    }
    let mut perm = [0usize; 54];
    for i in 0..54 {
        let p = rot_vec(geom[i].0, kind);
        let n = rot_vec(geom[i].1, kind);
        perm[i] = by_key[&(p, n)];
    }
    perm
}

fn mk_rotation(perm: [usize; 54]) -> Rotation {
    let mut face_map = [0usize; 6];
    for f in 0..6 {
        face_map[f] = perm[9 * f + 4] / 9;
    }
    let mut face_inv = [0usize; 6];
    for f in 0..6 {
        face_inv[face_map[f]] = f;
    }
    Rotation {
        perm,
        face_map,
        face_inv,
    }
}

fn compose_rot(a: &Rotation, b: &Rotation) -> Rotation {
    let mut perm = [0usize; 54];
    for i in 0..54 {
        perm[i] = b.perm[a.perm[i]];
    }
    let mut face_map = [0usize; 6];
    for f in 0..6 {
        face_map[f] = b.face_map[a.face_map[f]];
    }
    let mut face_inv = [0usize; 6];
    for f in 0..6 {
        face_inv[face_map[f]] = f;
    }
    Rotation {
        perm,
        face_map,
        face_inv,
    }
}

pub fn build_rotations() -> Vec<Rotation> {
    let id: [usize; 54] = core::array::from_fn(|i| i);
    let mut rotations: Vec<Rotation> = vec![mk_rotation(id)];
    let mut queue: Vec<Rotation> = vec![rotations[0].clone()];
    let mut seen: std::collections::HashSet<[usize; 54]> = std::collections::HashSet::new();
    seen.insert(id);
    let gens = [mk_rotation(build_rot_perm(1)), mk_rotation(build_rot_perm(2))];
    let mut h = 0;
    while h < queue.len() {
        for g in gens.iter() {
            let c = compose_rot(&queue[h], g);
            if !seen.contains(&c.perm) {
                seen.insert(c.perm);
                rotations.push(c.clone());
                queue.push(c);
            }
        }
        h += 1;
    }
    rotations
}

#[derive(Clone, Copy)]
pub struct View {
    pub rot: usize,
    pub inv: bool,
}

pub fn apply_facelet_perm(s: &str, perm: &[usize; 54], face_map: &[usize; 6]) -> String {
    let b = s.as_bytes();
    let mut out = [b' '; 54];
    for i in 0..54 {
        let old_face = FACES.iter().position(|&f| f == b[i]).unwrap();
        out[perm[i]] = FACES[face_map[old_face]];
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn view_cube(cube: &Cube, view: View, rotations: &[Rotation]) -> Option<Cube> {
    let mut s = to_facelets(cube);
    if view.rot != 0 {
        let r = &rotations[view.rot];
        s = apply_facelet_perm(&s, &r.perm, &r.face_map);
    }
    let mut c = from_facelets(&s)?;
    if view.inv {
        c = c.invert();
    }
    Some(c)
}

pub fn unmap_moves(moves: &[usize], view: View, rotations: &[Rotation]) -> Vec<usize> {
    let mut out: Vec<usize> = moves.to_vec();
    if view.inv {
        out.reverse();
        out = out.iter().map(|&m| move_inv(m)).collect();
    }
    if view.rot != 0 {
        let inv = rotations[view.rot].face_inv;
        out = out
            .iter()
            .map(|&m| inv[m / 3] * 3 + (m % 3))
            .collect();
    }
    out
}

// ---- two-phase search (faithful port of the v1 control flow) ----
pub struct TwoPhase<'a> {
    pub tables: &'a Tables,
    pub spent: u64,
    pub node_cap: u64,
    pub stop: bool,
    pub best_moves: Vec<usize>,
    pub best_len: usize,
    pub search_cube: Cube,
    pub path: [u8; 32],
}

fn corner_parity(cp: &[u8; 8]) -> usize {
    let mut inv = 0;
    for i in 0..8 {
        for j in i + 1..8 {
            if cp[j] < cp[i] {
                inv += 1;
            }
        }
    }
    inv % 2
}

impl<'a> TwoPhase<'a> {
    pub fn new(tables: &'a Tables) -> Self {
        TwoPhase {
            tables,
            spent: 0,
            node_cap: 0,
            stop: false,
            best_moves: Vec::new(),
            best_len: usize::MAX,
            search_cube: Cube::solved(),
            path: [0; 32],
        }
    }

    fn phase2(&mut self, depth: usize, togo: usize, cp: usize, ep: usize, sp: usize, parity: usize, last: usize) -> bool {
        self.spent += 1;
        if self.spent > self.node_cap {
            self.stop = true;
            return false;
        }
        if togo == 0 {
            return self.tables.dist2(cp, ep, sp, parity) == 0;
        }
        if self.tables.dist2(cp, ep, sp, parity) as usize > togo {
            return false;
        }
        for &m in P2MOVES.iter() {
            let face = m / 3;
            if last < 6 {
                if face == last {
                    continue;
                }
                if face == OPP[last] && face < last {
                    continue;
                }
            }
            self.path[depth] = m as u8;
            let ncp = self.tables.cp_move[cp * 18 + m] as usize;
            let nep = self.tables.ep_move[ep * 18 + m] as usize;
            let nsp = self.tables.sp_move[sp * 18 + m] as usize;
            let npar = parity ^ if m % 3 == 1 { 0 } else { 1 };
            if self.phase2(depth + 1, togo - 1, ncp, nep, nsp, npar, face) {
                return true;
            }
            if self.stop {
                return false;
            }
        }
        false
    }

    fn start_phase2(&mut self, d1: usize) -> bool {
        let mut c = self.search_cube;
        for i in 0..d1 {
            c.apply_move(self.path[i] as usize);
        }
        let cp = cp_encode(&c.cp);
        let ep = ep_encode(&c.ep);
        let sp = sp_encode(&c.ep);
        let parity = corner_parity(&c.cp);
        let d2min = self.tables.dist2(cp, ep, sp, parity) as usize;
        let last = if d1 == 0 { 6 } else { self.path[d1 - 1] as usize / 3 };
        let mut d2 = d2min;
        while d1 + d2 < self.best_len {
            if self.phase2(d1, d2, cp, ep, sp, parity, last) {
                self.best_moves = self.path[0..d1 + d2].iter().map(|&x| x as usize).collect();
                self.best_len = d1 + d2;
                return true;
            }
            if self.stop {
                return false;
            }
            d2 += 1;
        }
        false
    }

    fn phase1(&mut self, depth: usize, togo: usize, t: usize, f: usize, s: usize, last: usize) {
        self.spent += 1;
        if self.spent > self.node_cap {
            self.stop = true;
            return;
        }
        if togo == 0 {
            if self.tables.dist1(t, f, s) == 0
                && (depth == 0 || !P2MOVES.contains(&(self.path[depth - 1] as usize)))
            {
                if self.start_phase2(depth) {
                    self.stop = true;
                }
            }
            return;
        }
        if self.tables.dist1(t, f, s) as usize > togo {
            return;
        }
        for m in 0..18 {
            let face = m / 3;
            if last < 6 {
                if face == last {
                    continue;
                }
                if face == OPP[last] && face < last {
                    continue;
                }
            }
            self.path[depth] = m as u8;
            let nt = self.tables.twist_move[t * 18 + m] as usize;
            let nf = self.tables.flip_move[f * 18 + m] as usize;
            let ns = self.tables.slice_move[s * 18 + m] as usize;
            self.phase1(depth + 1, togo - 1, nt, nf, ns, face);
            if self.stop {
                return;
            }
        }
    }

    // One bounded attempt on one view cube; returns Some(moves) when found.
    pub fn attempt(&mut self, cube: Cube, max_len: usize, view_cap: u64, step_deadline: u64, d1max: usize) -> Option<Vec<usize>> {
        self.stop = false;
        self.best_moves = Vec::new();
        self.best_len = max_len + 1;
        self.search_cube = cube;
        self.node_cap = std::cmp::min(self.spent + view_cap, step_deadline);
        let t = twist_encode(&cube.co);
        let f = flip_encode(&cube.eo);
        let s = slice_encode(&cube.ep);
        let mut d1 = 0;
        while d1 < self.best_len && d1 <= d1max && !self.stop {
            self.phase1(0, d1, t, f, s, 6);
            d1 += 1;
        }
        if self.best_moves.is_empty() {
            None
        } else {
            Some(self.best_moves.clone())
        }
    }
}

pub const CUBE_CAP: u64 = 60_000_000;
pub const LADDER: [(usize, f64); 5] = [
    (17, 0.10),
    (18, 0.30),
    (19, 0.30),
    (20, 0.15),
    (22, 0.15),
];
// 6 views: 3 axes x {cube, inverse} — rot 0,1,2 of the 24 rotations.
pub const SOLVE_VIEWS: [View; 6] = [
    View { rot: 0, inv: false },
    View { rot: 1, inv: false },
    View { rot: 2, inv: false },
    View { rot: 0, inv: true },
    View { rot: 1, inv: true },
    View { rot: 2, inv: true },
];

pub fn solve_cube_twophase(
    tables: &Tables,
    rotations: &[Rotation],
    cube: &Cube,
) -> Option<Vec<usize>> {
    let mut tp = TwoPhase::new(tables);
    tp.spent = 0;
    let mut cum: f64 = 0.0;
    for (max_len, share) in LADDER.iter() {
        cum += share * CUBE_CAP as f64;
        let step_deadline = cum as u64;
        let view_cap = (share * CUBE_CAP as f64) as u64 / SOLVE_VIEWS.len() as u64;
        for view in SOLVE_VIEWS.iter() {
            if tp.spent >= step_deadline {
                break;
            }
            let vc = match view_cube(cube, *view, rotations) {
                Some(v) => v,
                None => continue,
            };
            let r = tp.attempt(vc, *max_len, view_cap, step_deadline, 12);
            if let Some(found) = r {
                let moves = unmap_moves(&found, *view, rotations);
                let mut chk = *cube;
                for &m in moves.iter() {
                    chk.apply_move(m);
                }
                if chk.is_solved() {
                    return Some(moves);
                }
            }
        }
    }
    None
}

// ---- corner pattern database (Korf): distance-to-solved for (corner perm,
// corner orient) only. 88,179,840 states, BFS from solved. ----
pub const CORNER_PDB_SIZE: usize = 40320 * 2187;

pub struct CornerPdb {
    pub depth: Vec<u8>, // 255 = unvisited (never happens: the PDB is complete)
    pub max_depth: u8,
    pub layer_sizes: Vec<u64>,
    pub gen_nodes: u64,
}

pub fn gen_corner_pdb(tables: &Tables) -> CornerPdb {
    let mut depth = vec![255u8; CORNER_PDB_SIZE];
    // Queue entries pack (state index | last_face << 27); last_face 6 = none.
    let mut q: Vec<u32> = Vec::with_capacity(1 << 20);
    let mut next: Vec<u32> = Vec::with_capacity(1 << 20);
    depth[0] = 0;
    q.push(6 << 27);
    let mut layer_sizes: Vec<u64> = vec![1];
    let mut gen_nodes: u64 = 0;
    let mut d: u8 = 0;
    while !q.is_empty() {
        d += 1;
        next.clear();
        for &entry in q.iter() {
            let idx = (entry & 0x07FF_FFFF) as usize;
            let last = (entry >> 27) as usize;
            let cp = idx / 2187;
            let tw = idx % 2187;
            let base_cp = cp * 18;
            let base_tw = tw * 18;
            for m in 0..18 {
                let face = m / 3;
                if last < 6 {
                    if face == last {
                        continue;
                    }
                    if face == OPP[last] && face < last {
                        continue;
                    }
                }
                gen_nodes += 1;
                let nidx = tables.cp_move[base_cp + m] as usize * 2187
                    + tables.twist_move[base_tw + m] as usize;
                if depth[nidx] == 255 {
                    depth[nidx] = d;
                    next.push(nidx as u32 | ((face as u32) << 27));
                }
            }
        }
        layer_sizes.push(next.len() as u64);
        std::mem::swap(&mut q, &mut next);
    }
    CornerPdb {
        depth,
        max_depth: d - 1,
        layer_sizes,
        gen_nodes,
    }
}

// ---- IDA* / bounded-DFS optimal search with PDB heuristics ----
pub struct OptimalSearcher<'a> {
    pub tables: &'a Tables,
    pub edge_tables: &'a EdgeTables,
    pub pdb: &'a CornerPdb,
    pub edge_a: Option<&'a EdgePdb>,
    pub edge_b: Option<&'a EdgePdb>,
    pub nodes: u64,
    pub node_cap: u64,
    pub capped: bool,
    pub path: [u8; 32],
}

pub const PAT_A: [usize; 6] = [0, 1, 2, 3, 4, 5];
pub const PAT_B: [usize; 6] = [6, 7, 8, 9, 10, 11];

impl<'a> OptimalSearcher<'a> {
    pub fn new(
        tables: &'a Tables,
        edge_tables: &'a EdgeTables,
        pdb: &'a CornerPdb,
        edge_a: Option<&'a EdgePdb>,
        edge_b: Option<&'a EdgePdb>,
    ) -> Self {
        OptimalSearcher {
            tables,
            edge_tables,
            pdb,
            edge_a,
            edge_b,
            nodes: 0,
            node_cap: u64::MAX,
            capped: false,
            path: [0; 32],
        }
    }
    #[inline]
    fn h(&self, cp: usize, tw: usize, ea: (usize, usize, usize), eb: (usize, usize, usize)) -> usize {
        let mut h = self.pdb.depth[cp * 2187 + tw] as usize;
        if let Some(p) = self.edge_a {
            let v = p.depth[(ea.0 * 720 + ea.1) * 64 + ea.2] as usize;
            if v > h {
                h = v;
            }
        }
        if let Some(p) = self.edge_b {
            let v = p.depth[(eb.0 * 720 + eb.1) * 64 + eb.2] as usize;
            if v > h {
                h = v;
            }
        }
        h
    }

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        &mut self,
        depth: usize,
        limit: usize,
        cp: usize,
        tw: usize,
        ep: usize,
        sp: usize,
        fl: usize,
        ea: (usize, usize, usize),
        eb: (usize, usize, usize),
        last: usize,
    ) -> Option<usize> {
        self.nodes += 1;
        if self.nodes > self.node_cap {
            self.capped = true;
            return None;
        }
        let h = self.h(cp, tw, ea, eb);
        if depth + h > limit {
            return None;
        }
        if cp == 0 && tw == 0 && ep == 0 && sp == 0 && fl == 0 {
            return Some(depth);
        }
        if depth == limit {
            return None;
        }
        for m in 0..18 {
            let face = m / 3;
            if last < 6 {
                if face == last {
                    continue;
                }
                if face == OPP[last] && face < last {
                    continue;
                }
            }
            self.path[depth] = m as u8;
            let ncp = self.tables.cp_move[cp * 18 + m] as usize;
            let ntw = self.tables.twist_move[tw * 18 + m] as usize;
            let nep = self.tables.ep_move[ep * 18 + m] as usize;
            let nsp = self.tables.sp_move[sp * 18 + m] as usize;
            let nfl = self.tables.flip_move[fl * 18 + m] as usize;
            let nea = self.edge_tables.apply(ea.0, ea.1, ea.2, m);
            let neb = self.edge_tables.apply(eb.0, eb.1, eb.2, m);
            if let Some(found) = self.dfs(depth + 1, limit, ncp, ntw, nep, nsp, nfl, nea, neb, face) {
                return Some(found);
            }
            if self.capped {
                return None;
            }
        }
        None
    }

    pub fn improve(&mut self, cube: &Cube, best_len: usize, per_dfs_cap: u64) -> (Option<Vec<usize>>, bool) {
        let cp0 = cp_encode(&cube.cp);
        let tw0 = twist_encode(&cube.co);
        let ep0 = ep_encode(&cube.ep);
        let sp0 = sp_encode(&cube.ep);
        let fl0 = flip_encode(&cube.eo);
        let ea0 = self.edge_tables.encode_cube(cube, &PAT_A);
        let eb0 = self.edge_tables.encode_cube(cube, &PAT_B);
        let h0 = self.h(cp0, tw0, ea0, eb0);
        let mut best = best_len;
        let mut limit = best_len.saturating_sub(1);
        let mut found_moves: Option<Vec<usize>> = None;
        let mut proven = false;
        while limit >= h0 && limit > 0 {
            self.nodes = 0;
            self.node_cap = per_dfs_cap;
            self.capped = false;
            match self.dfs(0, limit, cp0, tw0, ep0, sp0, fl0, ea0, eb0, 6) {
                Some(len) => {
                    let moves: Vec<usize> = self.path[0..len].iter().map(|&x| x as usize).collect();
                    let mut chk = *cube;
                    for &m in moves.iter() {
                        chk.apply_move(m);
                    }
                    if chk.is_solved() && len < best {
                        best = len;
                        found_moves = Some(moves);
                        if len == h0 {
                            proven = true;
                            break;
                        }
                        limit = len - 1;
                        continue;
                    } else {
                        break;
                    }
                }
                None => {
                    if self.capped {
                        break;
                    } else {
                        proven = true;
                        break;
                    }
                }
            }
        }
        let _ = best;
        (found_moves, proven)
    }
}


// Scan-based corner PDB generation (unchecked-pointer hot loop): states are
// expanded in cp-major order; the visited test uses an 11 MB bitset.
pub fn gen_corner_pdb_fast(tables: &Tables) -> CornerPdb {
    let mut depth = vec![255u8; CORNER_PDB_SIZE];
    let mut last_face = vec![255u8; CORNER_PDB_SIZE];
    let mut seen = vec![0u64; CORNER_PDB_SIZE / 64];
    let mut cp_child = vec![0u32; 40320 * 18];
    for cp in 0..40320 {
        for m in 0..18 {
            cp_child[cp * 18 + m] = tables.cp_move[cp * 18 + m] as u32 * 2187;
        }
    }
    depth[0] = 0;
    last_face[0] = 6;
    seen[0] = 1;
    let mut layer_sizes: Vec<u64> = vec![1];
    let mut gen_nodes: u64 = 0;
    let mut d: u8 = 0;
    let depth_p = depth.as_mut_ptr();
    let face_p = last_face.as_mut_ptr();
    let seen_p = seen.as_mut_ptr();
    let tw_move_p = tables.twist_move.as_ptr();
    let cp_child_p = cp_child.as_ptr();
    loop {
        d += 1;
        let dm1 = d - 1;
        let mut found: u64 = 0;
        let mut idx: usize = 0;
        for cp in 0..40320 {
            let row = unsafe { cp_child_p.add(cp * 18) };
            for tw in 0..2187 {
                if unsafe { *depth_p.add(idx) } == dm1 {
                    let last = unsafe { *face_p.add(idx) } as usize;
                    let base_tw = tw * 18;
                    for m in 0..18 {
                        let face = m / 3;
                        if last < 6 {
                            if face == last {
                                continue;
                            }
                            if face == OPP[last] && face < last {
                                continue;
                            }
                        }
                        gen_nodes += 1;
                        let nidx = unsafe {
                            (*row.add(m) + *tw_move_p.add(base_tw + m) as u32) as usize
                        };
                        let w = nidx >> 6;
                        let bit = 1u64 << (nidx & 63);
                        unsafe {
                            let slot = seen_p.add(w);
                            if *slot & bit == 0 {
                                *slot |= bit;
                                *depth_p.add(nidx) = d;
                                *face_p.add(nidx) = face as u8;
                                found += 1;
                            }
                        }
                    }
                }
                idx += 1;
            }
        }
        layer_sizes.push(found);
        if found == 0 {
            break;
        }
    }
    CornerPdb {
        depth,
        max_depth: d - 1,
        layer_sizes,
        gen_nodes,
    }
}

// ---- WASM exports (bench only for now; the real entry API comes later) ----
#[no_mangle]
pub extern "C" fn wasm_bench_pdb() -> u64 {
    let tables = Tables::build();
    let pdb = gen_corner_pdb_fast(&tables);
    // Touch the PDB so it is not optimized away; return a checksum-ish value.
    let mut acc: u64 = pdb.gen_nodes;
    for (i, &d) in pdb.depth.iter().enumerate().step_by(1000003) {
        acc = acc.wrapping_add((d as u64) << (i % 16));
    }
    acc
}

// ---- 6-edge pattern database (Korf) ----
// Pattern = 6 labelled edges. State = (comb, perm, ori):
//   comb 0..923: which 6 of the 12 slots hold pattern edges (ranked)
//   perm 0..719: order of the 6 pattern edges among the sorted slots
//   ori  0..63:  orientation bits, in sorted-slot order
// index = (comb*720 + perm)*64 + ori; 42,573,120 states.
// Move tables depend only on slots/moves, so they are SHARED by the two
// disjoint 6-edge patterns (edges 0..5 and 6..11).
pub const EDGE_PDB_SIZE: usize = 924 * 720 * 64;

pub struct EdgeTables {
    pub slot_perm: [[u8; 12]; 18],
    pub edge_flip: [[u8; 12]; 18],
    pub comb_slots: Vec<[u8; 6]>,
    pub comb_move: Vec<u16>,
    pub perm_map: Vec<[u8; 6]>,
    pub flip_mask: Vec<u8>,
    pub perm_decode: Vec<[u8; 6]>,
    pub perm_encode: Vec<u16>,
}

pub fn comb_rank_pub(slots: &[u8; 6]) -> usize { comb_rank(slots) }
fn comb_rank(slots: &[u8; 6]) -> usize {
    cnk(slots[0] as usize, 1)
        + cnk(slots[1] as usize, 2)
        + cnk(slots[2] as usize, 3)
        + cnk(slots[3] as usize, 4)
        + cnk(slots[4] as usize, 5)
        + cnk(slots[5] as usize, 6)
}

impl EdgeTables {
    pub fn build() -> Self {
        // slot_perm / edge_flip by simulation on the solved cube.
        let mut slot_perm = [[0u8; 12]; 18];
        let mut edge_flip = [[0u8; 12]; 18];
        for m in 0..18 {
            let mut c = Cube::solved();
            c.apply_move(m);
            for s in 0..12 {
                // edge that was at slot s is now at the slot `to` with ep[to]==s.
                let to = c.ep.iter().position(|&e| e as usize == s).unwrap();
                slot_perm[m][s] = to as u8;
                edge_flip[m][s] = c.eo[to];
            }
        }
        // All 6-subsets of slots 0..11, in combinatorial-number-system
        // (colex) rank order, so comb_slots[comb_rank(slots)] == slots.
        let mut comb_slots = Vec::with_capacity(924);
        for rank in 0..924 {
            let mut rem = rank;
            let mut slots = [0u8; 6];
            let mut upper = 12usize;
            for k in (0..6).rev() {
                // largest s < upper with C(s, k+1) <= rem
                let mut s = k; // smallest possible
                while s + 1 < upper && cnk(s + 1, k + 1) <= rem {
                    s += 1;
                }
                slots[k] = s as u8;
                rem -= cnk(s, k + 1);
                upper = s;
            }
            comb_slots.push(slots);
        }
        debug_assert_eq!(comb_slots.len(), 924);
        let mut comb_move = vec![0u16; 924 * 18];
        let mut perm_map = vec![[0u8; 6]; 924 * 18];
        let mut flip_mask = vec![0u8; 924 * 18];
        for (ci, slots) in comb_slots.iter().enumerate() {
            for m in 0..18 {
                // New slot of each pattern edge (in old sorted order).
                let mut ns: [u8; 6] = [0; 6];
                for j in 0..6 {
                    ns[j] = slot_perm[m][slots[j] as usize];
                }
                // Sort new slots, tracking old positions.
                let mut order: [usize; 6] = [0, 1, 2, 3, 4, 5];
                order.sort_by_key(|&j| ns[j]);
                let mut new_slots = [0u8; 6];
                let mut pmap = [0u8; 6];
                let mut fmask: u8 = 0;
                for nj in 0..6 {
                    let oj = order[nj];
                    new_slots[nj] = ns[oj];
                    pmap[nj] = oj as u8;
                    if edge_flip[m][slots[oj] as usize] == 1 {
                        fmask |= 1 << nj;
                    }
                }
                comb_move[ci * 18 + m] = comb_rank(&new_slots) as u16;
                perm_map[ci * 18 + m] = pmap;
                flip_mask[ci * 18 + m] = fmask;
            }
        }
        // Lehmer decode table for 6 elements.
        let mut perm_decode_tab = vec![[0u8; 6]; 720];
        for v in 0..720 {
            let a = perm_decode(v, 6);
            perm_decode_tab[v].copy_from_slice(&a);
        }
        // Encode table: packed base-8 digits -> Lehmer code.
        let mut perm_encode = vec![0u16; 1 << 18];
        for v in 0..720 {
            let p = perm_decode_tab[v];
            let mut packed: usize = 0;
            for j in 0..6 {
                packed = (packed << 3) | p[j] as usize;
            }
            perm_encode[packed] = v as u16;
        }
        EdgeTables {
            slot_perm,
            edge_flip,
            comb_slots,
            comb_move,
            perm_map,
            flip_mask,
            perm_decode: perm_decode_tab,
            perm_encode,
        }
    }

    // Apply move m to (comb, perm, ori) -> (comb', perm', ori').
    #[inline]
    pub fn apply(&self, comb: usize, perm: usize, ori: usize, m: usize) -> (usize, usize, usize) {
        let base = comb * 18 + m;
        let ncomb = self.comb_move[base] as usize;
        let pmap = self.perm_map[base];
        let p = self.perm_decode[perm];
        let mut np = [0u8; 6];
        for nj in 0..6 {
            np[nj] = p[pmap[nj] as usize];
        }
        let mut packed: usize = 0;
        for j in 0..6 {
            packed = (packed << 3) | np[j] as usize;
        }
        let nperm = self.perm_encode[packed] as usize;
        let fmask = self.flip_mask[base] as usize;
        let mut nori = 0usize;
        for nj in 0..6 {
            let bit = ((ori >> pmap[nj] as usize) & 1) ^ ((fmask >> nj) & 1);
            nori |= bit << nj;
        }
        (ncomb, nperm, nori)
    }

    // Encode a cube's pattern edges (given as the 6 edge labels) into
    // (comb, perm, ori). `slot_of` maps edge label -> current slot.
    pub fn encode_cube(&self, cube: &Cube, pattern: &[usize; 6]) -> (usize, usize, usize) {
        let mut slot_of = [0usize; 12];
        for pos in 0..12 {
            slot_of[cube.ep[pos] as usize] = pos;
        }
        let mut slots: [usize; 6] = [0; 6];
        for j in 0..6 {
            slots[j] = slot_of[pattern[j]];
        }
        let mut order: [usize; 6] = [0, 1, 2, 3, 4, 5];
        order.sort_by_key(|&j| slots[j]);
        let mut sorted = [0u8; 6];
        let mut p = [0u8; 6];
        let mut ori = 0usize;
        for nj in 0..6 {
            let oj = order[nj];
            sorted[nj] = slots[oj] as u8;
            p[nj] = oj as u8; // pattern-edge index at sorted slot nj
            if cube.eo[slots[oj]] == 1 {
                ori |= 1 << nj;
            }
        }
        let comb = comb_rank(&sorted);
        let mut packed: usize = 0;
        for j in 0..6 {
            packed = (packed << 3) | p[j] as usize;
        }
        let perm = self.perm_encode[packed] as usize;
        (comb, perm, ori)
    }
}

pub struct EdgePdb {
    pub depth: Vec<u8>,
    pub max_depth: u8,
    pub layer_sizes: Vec<u64>,
    pub gen_nodes: u64,
}

// start_index: PDB-A (edges 0..5) starts at index 0; PDB-B (edges 6..11)
// starts at (923*720+0)*64+0.
pub fn gen_edge_pdb(et: &EdgeTables, start_index: usize) -> EdgePdb {
    let mut depth = vec![255u8; EDGE_PDB_SIZE];
    let mut last_face = vec![255u8; EDGE_PDB_SIZE];
    let mut seen = vec![0u64; EDGE_PDB_SIZE / 64];
    depth[start_index] = 0;
    last_face[start_index] = 6;
    seen[start_index >> 6] |= 1u64 << (start_index & 63);
    let mut layer_sizes: Vec<u64> = vec![1];
    let mut gen_nodes: u64 = 0;
    let mut d: u8 = 0;
    let depth_p = depth.as_mut_ptr();
    let face_p = last_face.as_mut_ptr();
    let seen_p = seen.as_mut_ptr();
    loop {
        d += 1;
        let dm1 = d - 1;
        let mut found: u64 = 0;
        let mut idx: usize = 0;
        for comb in 0..924 {
            let base_c = comb * 18;
            for perm in 0..720 {
                let base_p = (comb * 720 + perm) * 64;
                for ori in 0..64 {
                    if unsafe { *depth_p.add(idx) } == dm1 {
                        let last = unsafe { *face_p.add(idx) } as usize;
                        for m in 0..18 {
                            let face = m / 3;
                            if last < 6 {
                                if face == last {
                                    continue;
                                }
                                if face == OPP[last] && face < last {
                                    continue;
                                }
                            }
                            gen_nodes += 1;
                            let (nc, np, no) = et.apply(comb, perm, ori, m);
                            let nidx = (nc * 720 + np) * 64 + no;
                            let w = nidx >> 6;
                            let bit = 1u64 << (nidx & 63);
                            unsafe {
                                let slot = seen_p.add(w);
                                if *slot & bit == 0 {
                                    *slot |= bit;
                                    *depth_p.add(nidx) = d;
                                    *face_p.add(nidx) = face as u8;
                                    found += 1;
                                }
                            }
                        }
                    }
                    idx += 1;
                }
                let _ = base_p;
            }
            let _ = base_c;
        }
        layer_sizes.push(found);
        if found == 0 {
            break;
        }
    }
    EdgePdb {
        depth,
        max_depth: d - 1,
        layer_sizes,
        gen_nodes,
    }
}

// ---- v3 strategy: v1 two-phase base + big-budget improvement -------------
// Phase A is exactly v1's ladder (d1max 12, 60M/cube, same shares), so the
// entry never does worse than v1. Phase B repeats v1's attempt() (iterative
// deepening on d1, phase 2 bounded by total length) at lengths below the
// current best with far larger node budgets and d1max 13: a scouting round
// at 80M nodes per view, then a 300M round only for views whose scouting
// round hit the cap (an exhausted view is done). Worst cubes first; after
// an improvement, one squeeze rescan in a narrower window. All budgets are
// node counts, never the wall clock, so runs are byte-identical.
pub const SCOUT_CAP: u64 = 80_000_000;
pub const DEEP_CAP: u64 = 300_000_000;
pub const IMPROVE_CUBE_ALLOWANCE: u64 = 800_000_000;
pub const SCOUT_FAR_CAP: u64 = 40_000_000;

pub struct SetStats {
    pub nodes_a: u64,
    pub nodes_b: u64,
    pub nodes_b_per_cube: Vec<u64>,
}

fn solve_phase_a(
    tables: &Tables,
    rotations: &[Rotation],
    cube: &Cube,
    tp: &mut TwoPhase,
) -> Option<Vec<usize>> {
    // Caller guarantees tp.spent == 0 on entry (ladder deadlines assume it).
    let mut cum: f64 = 0.0;
    for (max_len, share) in LADDER.iter() {
        cum += share * CUBE_CAP as f64;
        let step_deadline = cum as u64;
        let view_cap = (share * CUBE_CAP as f64) as u64 / SOLVE_VIEWS.len() as u64;
        for view in SOLVE_VIEWS.iter() {
            if tp.spent >= step_deadline {
                break;
            }
            let vc = match view_cube(cube, *view, rotations) {
                Some(v) => v,
                None => continue,
            };
            let r = tp.attempt(vc, *max_len, view_cap, step_deadline, 12);
            if let Some(found) = r {
                let moves = unmap_moves(&found, *view, rotations);
                let mut chk = *cube;
                for &m in moves.iter() {
                    chk.apply_move(m);
                }
                if chk.is_solved() {
                    return Some(moves);
                }
            }
        }
    }
    None
}

// One improvement attempt on one view at total length l. Returns the found
// solution (verified, unmapped) and whether the attempt hit its node cap.
fn improve_attempt(
    tables: &Tables,
    rotations: &[Rotation],
    cube: &Cube,
    view: &View,
    l: usize,
    cap: u64,
    nodes: &mut u64,
) -> (Option<Vec<usize>>, bool) {
    let vc = match view_cube(cube, *view, rotations) {
        Some(v) => v,
        None => return (None, false),
    };
    let mut tp = TwoPhase::new(tables);
    tp.spent = 0;
    let r = tp.attempt(vc, l, cap, u64::MAX / 2, 13);
    *nodes += tp.spent;
    let capped = r.is_none() && tp.spent >= cap;
    match r {
        Some(found) => {
            let moves = unmap_moves(&found, *view, rotations);
            let mut chk = *cube;
            for &m in moves.iter() {
                chk.apply_move(m);
            }
            if chk.is_solved() {
                (Some(moves), false)
            } else {
                (None, capped)
            }
        }
        None => (None, capped),
    }
}

pub fn solve_set_strategy(
    tables: &Tables,
    rotations: &[Rotation],
    cubes: &[Cube],
    global_budget: u64,
) -> (Vec<Vec<usize>>, SetStats) {
    let mut answers: Vec<Vec<usize>> = Vec::with_capacity(cubes.len());
    let mut nodes_a: u64 = 0;
    for cube in cubes.iter() {
        let mut tp = TwoPhase::new(tables);
        tp.spent = 0;
        let sol = solve_phase_a(tables, rotations, cube, &mut tp);
        nodes_a += tp.spent;
        answers.push(sol.unwrap_or_default());
    }
    // Phase B: worst (longest) answers first; stable order for determinism.
    // Per cube: scout every length in [best-5, best) with tiered caps
    // (40M far below best, 80M near it); the first find is banked and the
    // cube is done. Only if scouting finds nothing do the capped
    // (length, view) pairs get a 300M deep round, lengths ascending.
    let mut order: Vec<usize> = (0..cubes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(answers[i].len()));
    let mut budget: u64 = global_budget;
    let mut nodes_b: u64 = 0;
    let mut nodes_b_per_cube: Vec<u64> = vec![0; cubes.len()];
    for &ci in order.iter() {
        if budget == 0 {
            break;
        }
        let b_start = nodes_b;
        let cube = &cubes[ci];
        let bl0 = answers[ci].len();
        if !answers[ci].is_empty() && bl0 > 12 {
            let allowance = IMPROVE_CUBE_ALLOWANCE.min(budget);
            let mut spent_cube: u64 = 0;
            let mut found: Option<Vec<usize>> = None;
            let mut capped_pairs: Vec<(usize, usize)> = Vec::new();
            let lo = bl0.saturating_sub(4).max(12);
            'scout: for l in lo..bl0 {
                let cap0 = SCOUT_CAP;
                for vi in 0..SOLVE_VIEWS.len() {
                    if spent_cube >= allowance || budget == 0 {
                        break 'scout;
                    }
                    let cap = cap0.min(allowance - spent_cube).min(budget);
                    let mut used: u64 = 0;
                    let (f, capped) = improve_attempt(
                        tables,
                        rotations,
                        cube,
                        &SOLVE_VIEWS[vi],
                        l,
                        cap,
                        &mut used,
                    );
                    spent_cube += used;
                    budget = budget.saturating_sub(used);
                    nodes_b += used;
                    if capped {
                        capped_pairs.push((l, vi));
                    }
                    if let Some(mv) = f {
                        found = Some(mv);
                        break 'scout;
                    }
                }
            }
            if found.is_none() {
                for (l, vi) in capped_pairs.iter() {
                    if spent_cube >= allowance || budget == 0 {
                        break;
                    }
                    let cap = DEEP_CAP.min(allowance - spent_cube).min(budget);
                    let mut used: u64 = 0;
                    let (f, _) = improve_attempt(
                        tables,
                        rotations,
                        cube,
                        &SOLVE_VIEWS[*vi],
                        *l,
                        cap,
                        &mut used,
                    );
                    spent_cube += used;
                    budget = budget.saturating_sub(used);
                    nodes_b += used;
                    if let Some(mv) = f {
                        found = Some(mv);
                        break;
                    }
                }
            }
            if let Some(mv) = found {
                if mv.len() < answers[ci].len() {
                    answers[ci] = mv;
                }
            }
        }
        nodes_b_per_cube[ci] = nodes_b - b_start;
    }
    (answers, SetStats { nodes_a, nodes_b, nodes_b_per_cube })
}

// ---- WASM entry API: static buffers, no imports ---------------------------
pub const SHIP_BUDGET: u64 = 1_000_000_000;
static mut INBUF: [u8; 8192] = [0; 8192];
static mut OUTBUF: [u8; 16384] = [0; 16384];

#[no_mangle]
pub extern "C" fn wasm_in_ptr() -> *mut u8 {
    unsafe { INBUF.as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn wasm_out_ptr() -> *const u8 {
    unsafe { OUTBUF.as_ptr() }
}

/// Input: newline-separated 54-char facelet strings (one per cube).
/// Output: one line per cube, space-separated move names (empty if unsolved).
/// Returns the output length in bytes.
#[no_mangle]
pub extern "C" fn wasm_solve(len: u32) -> u32 {
    let input = unsafe { std::str::from_utf8_unchecked(&INBUF[..len as usize]) };
    let tables = Tables::build();
    let rotations = build_rotations();
    let mut cubes: Vec<Cube> = Vec::new();
    for line in input.lines() {
        let t = line.trim();
        if t.len() == 54 {
            match from_facelets(t) {
                Some(c) => cubes.push(c),
                None => cubes.push(Cube::solved()),
            }
        }
    }
    let n = cubes.len();
    let (answers, _stats) = solve_set_strategy(&tables, &rotations, &cubes, SHIP_BUDGET);
    let mut out = String::new();
    for i in 0..n {
        let names: Vec<String> = answers[i].iter().map(|&m| move_name(m)).collect();
        out.push_str(&names.join(" "));
        out.push('\n');
    }
    let bytes = out.as_bytes();
    let k = bytes.len().min(16384);
    unsafe {
        OUTBUF[..k].copy_from_slice(&bytes[..k]);
    }
    k as u32
}
