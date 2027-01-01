// Rusty Metal - UCI Chess Engine
// Copyright (C) 2027 Sefa Burnaz (Sefa177) - Licensed under AGPL-3.0-or-later
use shakmaty::{Bitboard, Chess, Color, Position, Role, Square};

const MG_VAL: [i32; 6] = [82, 337, 365, 477, 1025, 0];
const EG_VAL: [i32; 6] = [94, 281, 297, 512, 936, 0];
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];

const PAWN_MG: [i32; 64] = [
      0,   0,   0,   0,   0,   0,   0,   0,
     98, 134,  61,  95,  68, 126,  34, -11,
     -6,   7,  26,  31,  65,  56,  25, -20,
    -14,  13,   6,  21,  23,  12,  17, -23,
    -27,  -2,  -5,  12,  17,   6,  10, -25,
    -26,  -4,  -4, -10,   3,   3,  33, -12,
    -35,  -1, -20, -23, -15,  24,  38, -22,
      0,   0,   0,   0,   0,   0,   0,   0,
];

const PAWN_EG: [i32; 64] = [
      0,   0,   0,   0,   0,   0,   0,   0,
    178, 173, 158, 134, 147, 132, 165, 187,
     94, 100,  85,  67,  56,  53,  82,  84,
     32,  24,  13,   5,  -2,   4,  17,  17,
     13,   9,  -3,  -7,  -7,  -8,   3,  -1,
      4,   7,  -6,   1,   0,  -5,  -1,  -8,
     13,   8,   8,  10,  13,   0,   2,  -7,
      0,   0,   0,   0,   0,   0,   0,   0,
];

const KNIGHT_MG: [i32; 64] = [
   -167, -89, -34, -49,  61, -97, -15, -107,
    -73, -41,  72,  36,  23,  62,   7,  -17,
    -47,  60,  37,  65,  84, 129,  73,   44,
     -9,  17,  19,  53,  37,  69,  18,   22,
    -13,   4,  16,  13,  28,  19,  21,   -8,
    -23,  -9,  12,  10,  19,  17,  25,  -16,
    -29, -53, -12,  -3,  -1,  18, -14,  -19,
   -105, -21, -58, -33, -17, -28, -19,  -23,
];

const KNIGHT_EG: [i32; 64] = [
    -58, -38, -13, -28, -31, -27, -63, -99,
    -25,  -8, -25,  -2,  -9, -25, -24, -52,
    -24, -20,  10,   9,  -1,  -9, -19, -41,
    -17,   3,  22,  22,  22,  11,   8, -18,
    -18,  -6,  16,  25,  16,  17,   4, -18,
    -23,  -3,  -1,  15,  10,  -3, -20, -22,
    -42, -20, -10,  -5,  -2, -20, -23, -44,
    -29, -51, -23, -15, -22, -18, -50, -64,
];

const BISHOP_MG: [i32; 64] = [
    -29,   4, -82, -37, -25, -42,   7,  -8,
    -26,  16, -18, -13,  30,  59,  18, -47,
    -16,  37,  43,  40,  35,  50,  37,  -2,
     -4,   5,  19,  50,  37,  37,   7,  -2,
     -6,  13,  13,  26,  34,  12,  10,   4,
      0,  15,  15,  15,  14,  27,  18,  10,
      4,  15,  16,   0,   7,  21,  33,   1,
    -33,  -3, -14, -21, -13, -12, -39, -21,
];

const BISHOP_EG: [i32; 64] = [
    -14, -21, -11,  -8,  -7,  -9, -17, -24,
     -8,  -4,   7, -12,  -3, -13,  -4, -14,
      2,  -8,   0,  -1,  -2,   6,   0,   4,
     -3,   9,  12,   9,  14,  10,   3,   2,
     -6,   3,  13,  19,   7,  10,  -3,  -9,
    -12,  -3,   8,  10,  13,   3,  -7, -15,
    -14, -18,  -7,  -1,   4,  -9, -15, -27,
    -23,  -9, -23,  -5,  -9, -16,  -5, -17,
];

const ROOK_MG: [i32; 64] = [
     32,  42,  32,  51,  63,   9,  31,  43,
     27,  32,  58,  62,  80,  67,  26,  44,
     -5,  19,  26,  36,  17,  45,  61,  16,
    -24, -11,   7,  26,  24,  35,  -8, -20,
    -36, -26, -12,  -1,   9,  -7,   6, -23,
    -45, -25, -16, -17,   3,   0,  -5, -33,
    -44, -16, -20,  -9,  -1,  11,  -6, -71,
    -19, -13,   1,  17,  16,   7, -37, -26,
];

const ROOK_EG: [i32; 64] = [
     13,  10,  18,  15,  12,  12,   8,   5,
     11,  13,  13,  11,  -3,   3,   8,   3,
      7,   7,   7,   5,   4,  -3,  -5,  -3,
      4,   3,  13,   1,   2,   1,  -1,   2,
      3,   5,   8,   4,  -5,  -6,  -8, -11,
     -4,   0,  -5,  -1,  -7, -12,  -8, -16,
     -6,  -6,   0,   2,  -9,  -9, -11,  -3,
     -9,   2,   3,  -1,  -5, -13,   4, -20,
];

const QUEEN_MG: [i32; 64] = [
    -28,   0,  29,  12,  59,  44,  43,  45,
    -24, -39,  -5,   1, -16,  57,  28,  54,
    -13, -17,   7,   8,  29,  56,  47,  57,
    -27, -27, -16, -16,  -1,  17,  -2,   1,
     -9, -26,  -9, -10,  -2,  -4,   3,  -3,
    -14,   2, -11,  -2,  -5,   2,  14,   5,
    -35,  -8,  11,   2,   8,  15,  -3,   1,
     -1, -18,  -9,  10, -15, -25, -31, -50,
];

const QUEEN_EG: [i32; 64] = [
     -9,  22,  22,  27,  27,  19,  10,  20,
    -17,  20,  32,  41,  58,  25,  30,   0,
    -20,   6,   9,  49,  47,  35,  19,   9,
      3,  22,  24,  45,  57,  40,  57,  36,
    -18,  28,  19,  47,  31,  34,  39,  23,
    -16, -27,  15,   6,   9,  17,  10,   5,
    -22, -23, -30, -16, -16, -23, -36, -32,
    -33, -28, -22, -43,  -5, -32, -20, -41,
];

const KING_MG: [i32; 64] = [
    -65,  23,  16, -15, -56, -34,   2,  13,
     29,  -1, -20,  -7,  -8,  -4, -38, -29,
     -9,  24,   2, -16, -20,   6,  22, -22,
    -17, -20, -12, -27, -30, -25, -14, -36,
    -49,  -1, -27, -39, -46, -44, -33, -51,
    -14, -14, -22, -46, -44, -30, -15, -27,
      1,   7,  -8, -64, -43, -16,   9,   8,
    -15,  36,  12, -54,   8, -28,  24,  14,
];

const KING_EG: [i32; 64] = [
    -74, -35, -18, -18, -11,  15,   4, -17,
    -12,  17,  14,  17,  17,  38,  23,  11,
     10,  17,  23,  15,  20,  45,  44,  13,
     -8,  22,  24,  27,  26,  33,  26,   3,
    -18,  -4,  21,  24,  27,  23,   9, -11,
    -19,  -3,  11,  21,  23,  16,   7,  -9,
    -27, -11,   4,  13,  14,   4,  -5, -17,
    -53, -34, -21, -11, -28, -14, -24, -43,
];

const FILE_A: u64 = 0x0101_0101_0101_0101;
const PASSED_MG: [i32; 8] = [0, 5, 10, 15, 30, 55, 90, 0];
const PASSED_EG: [i32; 8] = [0, 10, 20, 40, 70, 120, 200, 0];

// Bitboard'lar tarafın kendi bakışından verilir (Siyah için swap_bytes ile çevrilmiş).
fn positional(own: u64, their: u64, rooks: u64, king: u64) -> (i32, i32) {
    let (mut mg, mut eg) = (0, 0);
    let adjacent = |file: u64| ((file << 1) & !FILE_A) | ((file >> 1) & !(FILE_A << 7));

    for f in 0..8 {
        let extra = ((own & (FILE_A << f)).count_ones() as i32 - 1).max(0);
        mg -= 10 * extra;
        eg -= 18 * extra;
    }

    let mut pawns = own;
    while pawns != 0 {
        let sq = pawns.trailing_zeros();
        pawns &= pawns - 1;
        let rank = sq / 8;
        let file = FILE_A << (sq % 8);
        if own & adjacent(file) == 0 {
            mg -= 12;
            eg -= 15;
        }
        let ahead = !0u64 << (8 * (rank + 1));
        if their & (file | adjacent(file)) & ahead == 0 {
            mg += PASSED_MG[rank as usize];
            eg += PASSED_EG[rank as usize];
        }
    }

    let mut r = rooks;
    while r != 0 {
        let file = FILE_A << (r.trailing_zeros() % 8);
        r &= r - 1;
        if (own | their) & file == 0 {
            mg += 20;
            eg += 15;
        } else if own & file == 0 {
            mg += 10;
            eg += 8;
        }
    }

    // Rok yapmış şahın önündeki piyon kalkanı (2. ve 3. yatay)
    let k = king.trailing_zeros();
    let (rank, f) = (k / 8, k % 8);
    if rank <= 1 && !(3..=4).contains(&f) {
        let file = FILE_A << f;
        let front = (file | adjacent(file)) & 0x00FF_FF00 & (!0u64 << (8 * (rank + 1)));
        mg += 10 * (own & front).count_ones() as i32;
    }

    (mg, eg)
}

#[inline(always)]
fn psqt(role_idx: usize, sq: Square, color: Color) -> (i32, i32) {
    let s = sq as usize;
    // PeSTO tabloları A8=0..H1=63 düzenindedir; Beyaz için dikeyi ters çeviriyoruz
    let idx = match color {
        Color::White => s ^ 56,
        Color::Black => s,
    };
    match role_idx {
        0 => (PAWN_MG[idx], PAWN_EG[idx]),
        1 => (KNIGHT_MG[idx], KNIGHT_EG[idx]),
        2 => (BISHOP_MG[idx], BISHOP_EG[idx]),
        3 => (ROOK_MG[idx], ROOK_EG[idx]),
        4 => (QUEEN_MG[idx], QUEEN_EG[idx]),
        5 => (KING_MG[idx], KING_EG[idx]),
        _ => (0, 0),
    }
}

pub fn evaluate(pos: &Chess) -> i32 {
    let board = pos.board();
    let mut mg = [0i32; 2];
    let mut eg = [0i32; 2];
    let mut phase = 0i32;

    let roles = [
        (Role::Pawn, 0),
        (Role::Knight, 1),
        (Role::Bishop, 2),
        (Role::Rook, 3),
        (Role::Queen, 4),
        (Role::King, 5),
    ];

    for (role, r_idx) in roles {
        let role_bb = board.by_role(role);
        for (color, c_idx) in [(Color::White, 0), (Color::Black, 1)] {
            let bb: Bitboard = role_bb & board.by_color(color);
            for sq in bb {
                let (pmg, peg) = psqt(r_idx, sq, color);
                mg[c_idx] += MG_VAL[r_idx] + pmg;
                eg[c_idx] += EG_VAL[r_idx] + peg;
                phase += PHASE_WEIGHT[r_idx];
            }
        }
    }

    // Fil çifti bonusu
    if (board.by_role(Role::Bishop) & board.by_color(Color::White)).count() >= 2 {
        mg[0] += 30;
        eg[0] += 48;
    }
    if (board.by_role(Role::Bishop) & board.by_color(Color::Black)).count() >= 2 {
        mg[1] += 30;
        eg[1] += 48;
    }

    let pawns = board.by_role(Role::Pawn);
    let rooks = board.by_role(Role::Rook);
    let kings = board.by_role(Role::King);
    let white = board.by_color(Color::White);
    let black = board.by_color(Color::Black);
    let (wp, bp) = ((pawns & white).0, (pawns & black).0);
    let sides = [
        positional(wp, bp, (rooks & white).0, (kings & white).0),
        positional(
            bp.swap_bytes(),
            wp.swap_bytes(),
            (rooks & black).0.swap_bytes(),
            (kings & black).0.swap_bytes(),
        ),
    ];
    for (c, (pmg, peg)) in sides.into_iter().enumerate() {
        mg[c] += pmg;
        eg[c] += peg;
    }

    let mg_score = mg[0] - mg[1];
    let eg_score = eg[0] - eg[1];
    let clamped_phase = phase.min(24);
    let white_eval = (mg_score * clamped_phase + eg_score * (24 - clamped_phase)) / 24;

    match pos.turn() {
        Color::White => white_eval + 12,
        Color::Black => -white_eval + 12,
    }
}
