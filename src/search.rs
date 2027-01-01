// Rusty Metal - UCI Chess Engine
// Copyright (C) 2027 Sefa Burnaz (Sefa177) - Licensed under AGPL-3.0-or-later
use crate::eval::evaluate;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::{Zobrist64, ZobristHash};
use shakmaty::{Chess, Color, EnPassantMode, Move, MoveList, Position, Role};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const INF: i32 = 30_000;
const MATE_SCORE: i32 = 29_000;
const MAX_PLY: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone)]
struct TtEntry {
    key: u64,
    depth: u8,
    score: i32,
    bound: Bound,
    best_move: Option<Move>,
}

pub struct TranspositionTable {
    entries: Vec<Option<TtEntry>>,
    mask: usize,
}

impl TranspositionTable {
    pub fn new(mb: usize) -> Self {
        let bytes = mb.max(1) * 1024 * 1024;
        let entry_size = std::mem::size_of::<Option<TtEntry>>().max(16);
        let count = (bytes / entry_size).next_power_of_two();
        Self {
            entries: vec![None; count],
            mask: count - 1,
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(None);
    }

    #[inline]
    fn probe(&self, key: u64) -> Option<TtEntry> {
        let idx = (key as usize) & self.mask;
        self.entries[idx].as_ref().filter(|e| e.key == key).cloned()
    }

    #[inline]
    fn store(&mut self, key: u64, depth: u8, score: i32, bound: Bound, best_move: Option<Move>) {
        let idx = (key as usize) & self.mask;
        if let Some(existing) = &self.entries[idx] {
            if existing.key == key && existing.depth > depth && bound != Bound::Exact {
                return;
            }
        }
        self.entries[idx] = Some(TtEntry {
            key,
            depth,
            score,
            bound,
            best_move,
        });
    }
}

pub struct SearchLimits {
    pub max_depth: u8,
    pub movetime: Option<Duration>,
    pub multipv: usize,
}

pub struct Searcher {
    pub tt: TranspositionTable,
    killers: [[Option<Move>; 2]; MAX_PLY],
    history: [[[i32; 64]; 64]; 2],
    nodes: u64,
    start_time: Instant,
    time_limit: Option<Duration>,
    stop_flag: Arc<AtomicBool>,
    aborted: bool,
}

impl Searcher {
    pub fn new(hash_mb: usize, stop_flag: Arc<AtomicBool>) -> Self {
        Self {
            tt: TranspositionTable::new(hash_mb),
            killers: std::array::from_fn(|_| [None, None]),
            history: [[[0; 64]; 64]; 2],
            nodes: 0,
            start_time: Instant::now(),
            time_limit: None,
            stop_flag,
            aborted: false,
        }
    }

    #[inline]
    fn check_time(&mut self) -> bool {
        if self.aborted {
            return true;
        }
        if (self.nodes & 2047) == 0 {
            if self.stop_flag.load(Ordering::Relaxed) {
                self.aborted = true;
                return true;
            }
            if let Some(limit) = self.time_limit {
                if self.start_time.elapsed() >= limit {
                    self.aborted = true;
                    return true;
                }
            }
        }
        false
    }

    #[inline]
    fn role_value(role: Role) -> i32 {
        match role {
            Role::Pawn => 100,
            Role::Knight => 320,
            Role::Bishop => 330,
            Role::Rook => 500,
            Role::Queen => 900,
            Role::King => 10_000,
        }
    }

    #[inline]
    fn color_idx(c: Color) -> usize {
        match c {
            Color::White => 0,
            Color::Black => 1,
        }
    }

    fn score_move(&self, mv: &Move, tt_move: Option<&Move>, ply: usize, turn: Color) -> i32 {
        if tt_move == Some(mv) {
            return 2_000_000;
        }
        let mut score = 0;
        if let Some(captured) = mv.capture() {
            score += 500_000 + Self::role_value(captured) * 10 - Self::role_value(mv.role());
        }
        if let Some(promo) = mv.promotion() {
            score += 400_000 + Self::role_value(promo);
        }
        if !mv.is_capture() && ply < MAX_PLY {
            if self.killers[ply][0].as_ref() == Some(mv) {
                score += 300_000;
            } else if self.killers[ply][1].as_ref() == Some(mv) {
                score += 250_000;
            } else if let Some(from) = mv.from() {
                let c = Self::color_idx(turn);
                score += self.history[c][from as usize][mv.to() as usize].min(200_000);
            }
        }
        score
    }

    fn order_moves(&self, moves: &mut MoveList, tt_move: Option<&Move>, ply: usize, turn: Color) {
        moves.sort_by_cached_key(|mv| -self.score_move(mv, tt_move, ply, turn));
    }

    fn has_non_pawn_material(pos: &Chess) -> bool {
        let board = pos.board();
        let us = board.by_color(pos.turn());
        let non_pawns = board.by_role(Role::Knight)
            | board.by_role(Role::Bishop)
            | board.by_role(Role::Rook)
            | board.by_role(Role::Queen);
        !(us & non_pawns).is_empty()
    }

    fn quiescence(&mut self, pos: &Chess, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.nodes += 1;
        if self.check_time() {
            return 0;
        }

        let in_check = pos.is_check();
        let stand_pat = if in_check { -INF } else { evaluate(pos) };
        if !in_check {
            if stand_pat >= beta {
                return beta;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        if ply >= MAX_PLY {
            return evaluate(pos);
        }

        let mut moves = if in_check {
            pos.legal_moves()
        } else {
            let mut noisy = pos.capture_moves();
            noisy.extend(
                pos.promotion_moves()
                    .into_iter()
                    .filter(|m| !m.is_capture() && m.promotion() == Some(Role::Queen)),
            );
            noisy
        };

        if moves.is_empty() {
            if in_check {
                return -MATE_SCORE + ply as i32;
            }
            return alpha;
        }

        self.order_moves(&mut moves, None, ply, pos.turn());

        for mv in moves {
            // Delta pruning: kayıp taş alışlarını atla
            if !in_check && mv.promotion().is_none() {
                if let Some(cap) = mv.capture() {
                    if stand_pat + Self::role_value(cap) + 200 < alpha {
                        continue;
                    }
                }
            }

            let mut next_pos = pos.clone();
            next_pos.play_unchecked(&mv);
            let score = -self.quiescence(&next_pos, -beta, -alpha, ply + 1);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }

    fn negamax(
        &mut self,
        pos: &Chess,
        mut depth: u8,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        allow_null: bool,
        history_keys: &mut Vec<u64>,
    ) -> i32 {
        self.nodes += 1;
        if self.check_time() {
            return 0;
        }

        let is_pv = beta - alpha > 1;
        let key = pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
        if ply > 0 && history_keys.iter().rev().skip(1).take(100).any(|&h| h == key) {
            return 0;
        }

        let in_check = pos.is_check();
        if in_check && ply < (depth as usize) * 2 {
            depth += 1;
        }

        if depth == 0 || ply >= MAX_PLY {
            return self.quiescence(pos, alpha, beta, ply);
        }

        let orig_alpha = alpha;
        let mut tt_move = None;
        if let Some(entry) = self.tt.probe(key) {
            tt_move = entry.best_move;
            if entry.depth >= depth && ply > 0 && !is_pv {
                let mut tt_score = entry.score;
                if tt_score > MATE_SCORE - 100 {
                    tt_score -= ply as i32;
                } else if tt_score < -MATE_SCORE + 100 {
                    tt_score += ply as i32;
                }
                match entry.bound {
                    Bound::Exact => return tt_score,
                    Bound::Lower if tt_score >= beta => return tt_score,
                    Bound::Upper if tt_score <= alpha => return tt_score,
                    _ => {}
                }
            }
        }

        let static_eval = if !in_check { evaluate(pos) } else { -INF };

        // Reverse Futility Pruning (Static Null Move Pruning)
        if !in_check && !is_pv && depth <= 5 && static_eval - 85 * (depth as i32) >= beta {
            return static_eval;
        }

        // Null Move Pruning (NMP)
        if allow_null
            && !in_check
            && !is_pv
            && depth >= 3
            && static_eval >= beta
            && Self::has_non_pawn_material(pos)
        {
            if let Ok(null_pos) = pos.clone().swap_turn() {
                let r = 2 + (depth / 4);
                let next_depth = depth.saturating_sub(1 + r);
                let null_score = -self.negamax(
                    &null_pos,
                    next_depth,
                    -beta,
                    -beta + 1,
                    ply + 1,
                    false,
                    history_keys,
                );
                if self.aborted {
                    return 0;
                }
                if null_score >= beta {
                    return if null_score > MATE_SCORE - 100 {
                        beta
                    } else {
                        null_score
                    };
                }
            }
        }

        let mut moves = pos.legal_moves();
        if moves.is_empty() {
            if in_check {
                return -MATE_SCORE + ply as i32;
            }
            return 0;
        }

        let turn = pos.turn();
        self.order_moves(&mut moves, tt_move.as_ref(), ply, turn);

        let mut best_score = -INF;
        let mut best_move = None;

        for (idx, mv) in moves.iter().enumerate() {
            let mut next_pos = pos.clone();
            next_pos.play_unchecked(mv);
            let next_key = next_pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
            history_keys.push(next_key);

            let score = if idx == 0 {
                -self.negamax(&next_pos, depth - 1, -beta, -alpha, ply + 1, true, history_keys)
            } else {
                let reduction = if idx >= 3 && depth >= 3 && !in_check && !mv.is_capture() {
                    1 + ((idx / 8) as u8).min(2)
                } else {
                    0
                };
                let reduced_depth = (depth - 1).saturating_sub(reduction);
                let mut s = -self.negamax(
                    &next_pos,
                    reduced_depth,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    true,
                    history_keys,
                );
                if s > alpha && reduction > 0 {
                    s = -self.negamax(
                        &next_pos,
                        depth - 1,
                        -alpha - 1,
                        -alpha,
                        ply + 1,
                        true,
                        history_keys,
                    );
                }
                if s > alpha && s < beta {
                    s = -self.negamax(&next_pos, depth - 1, -beta, -alpha, ply + 1, true, history_keys);
                }
                s
            };

            history_keys.pop();

            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_move = Some(mv.clone());
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                if !mv.is_capture() && ply < MAX_PLY {
                    if self.killers[ply][0].as_ref() != Some(mv) {
                        self.killers[ply][1] = self.killers[ply][0].take();
                        self.killers[ply][0] = Some(mv.clone());
                    }
                    if let Some(from) = mv.from() {
                        let c = Self::color_idx(turn);
                        let bonus = (depth as i32) * (depth as i32);
                        self.history[c][from as usize][mv.to() as usize] += bonus;
                    }
                }
                break;
            }
        }

        let bound = if best_score <= orig_alpha {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };

        let mut store_score = best_score;
        if store_score > MATE_SCORE - 100 {
            store_score += ply as i32;
        } else if store_score < -MATE_SCORE + 100 {
            store_score -= ply as i32;
        }
        self.tt.store(key, depth, store_score, bound, best_move);

        best_score
    }

    fn extract_pv(&self, root: &Chess, max_len: usize) -> Vec<Move> {
        let mut pv = Vec::with_capacity(max_len);
        let mut pos = root.clone();
        let mut seen = Vec::new();
        for _ in 0..max_len {
            let key = pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
            if seen.contains(&key) {
                break;
            }
            seen.push(key);
            if let Some(entry) = self.tt.probe(key) {
                if let Some(mv) = entry.best_move {
                    if pos.is_legal(&mv) {
                        pos.play_unchecked(&mv);
                        pv.push(mv);
                        continue;
                    }
                }
            }
            break;
        }
        pv
    }

    fn format_score(score: i32) -> String {
        if score > MATE_SCORE - 100 {
            let plies = MATE_SCORE - score;
            let moves = (plies + 1) / 2;
            format!("mate {}", moves.max(1))
        } else if score < -MATE_SCORE + 100 {
            let plies = MATE_SCORE + score;
            let moves = (plies + 1) / 2;
            format!("mate -{}", moves.max(1))
        } else {
            format!("cp {}", score)
        }
    }

    pub fn search(
        &mut self,
        root: &Chess,
        limits: &SearchLimits,
        history_keys: &mut Vec<u64>,
    ) -> Option<Move> {
        self.nodes = 0;
        self.start_time = Instant::now();
        self.time_limit = limits.movetime;
        self.aborted = false;

        let legal = root.legal_moves();
        if legal.is_empty() {
            return None;
        }
        if legal.len() == 1 && limits.movetime.is_some() {
            let only = legal[0].clone();
            let uci_str = UciMove::from_standard(&only).to_string();
            let ev = evaluate(root);
            println!(
                "info depth 1 seldepth 1 multipv 1 score cp {} nodes 1 time 1 pv {}",
                ev, uci_str
            );
            return Some(only);
        }

        let mut overall_best = Some(legal[0].clone());
        let pv_count = limits.multipv.clamp(1, legal.len());
        let turn = root.turn();
        let mut prev_score = 0;

        for depth in 1..=limits.max_depth {
            let mut excluded: Vec<Move> = Vec::new();
            let mut iter_lines: Vec<(i32, Move, Vec<Move>)> = Vec::new();

            for pv_idx in 0..pv_count {
                let mut best_score;
                let mut best_mv;

                let key = root.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
                let tt_mv = if excluded.is_empty() {
                    self.tt.probe(key).and_then(|e| e.best_move)
                } else {
                    None
                };

                let mut candidates = legal.clone();
                candidates.retain(|m| !excluded.contains(m));
                if candidates.is_empty() {
                    break;
                }
                self.order_moves(&mut candidates, tt_mv.as_ref(), 0, turn);

                // Aspiration Window (yalnızca 1. PV satırı için depth >= 4)
                let (mut alpha, mut beta) = if pv_idx == 0 && depth >= 4 {
                    (prev_score - 35, prev_score + 35)
                } else {
                    (-INF, INF)
                };

                loop {
                    best_score = -INF;
                    best_mv = None;
                    let mut cur_alpha = alpha;

                    for (idx, mv) in candidates.iter().enumerate() {
                        let mut next_pos = root.clone();
                        next_pos.play_unchecked(mv);
                        let next_key = next_pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0;
                        history_keys.push(next_key);

                        let score = if idx == 0 {
                            -self.negamax(
                                &next_pos,
                                depth - 1,
                                -beta,
                                -cur_alpha,
                                1,
                                true,
                                history_keys,
                            )
                        } else {
                            let reduction = if idx >= 3
                                && depth >= 3
                                && !root.is_check()
                                && !mv.is_capture()
                                && mv.promotion().is_none()
                            {
                                1 + ((idx / 8) as u8).min(2)
                            } else {
                                0
                            };
                            let mut s = -self.negamax(
                                &next_pos,
                                (depth - 1).saturating_sub(reduction),
                                -cur_alpha - 1,
                                -cur_alpha,
                                1,
                                true,
                                history_keys,
                            );
                            if s > cur_alpha && reduction > 0 {
                                s = -self.negamax(
                                    &next_pos,
                                    depth - 1,
                                    -cur_alpha - 1,
                                    -cur_alpha,
                                    1,
                                    true,
                                    history_keys,
                                );
                            }
                            if s > cur_alpha && s < beta {
                                s = -self.negamax(
                                    &next_pos,
                                    depth - 1,
                                    -beta,
                                    -cur_alpha,
                                    1,
                                    true,
                                    history_keys,
                                );
                            }
                            s
                        };

                        history_keys.pop();

                        if self.aborted {
                            break;
                        }
                        if score > best_score {
                            best_score = score;
                            best_mv = Some(mv.clone());
                        }
                        if score > cur_alpha {
                            cur_alpha = score;
                        }
                    }

                    if self.aborted {
                        break;
                    }
                    if best_score <= alpha {
                        alpha = -INF;
                    } else if best_score >= beta {
                        beta = INF;
                    } else {
                        break;
                    }
                }

                if self.aborted {
                    break;
                }

                if let Some(bm) = best_mv {
                    if pv_idx == 0 {
                        prev_score = best_score;
                    }
                    if excluded.is_empty() {
                        self.tt
                            .store(key, depth, best_score, Bound::Exact, Some(bm.clone()));
                    }
                    excluded.push(bm.clone());
                    let mut next_pos = root.clone();
                    next_pos.play_unchecked(&bm);
                    let mut pv = vec![bm.clone()];
                    pv.extend(self.extract_pv(&next_pos, (depth as usize).saturating_sub(1)));
                    iter_lines.push((best_score, bm, pv));
                }
            }

            if self.aborted && depth > 1 {
                break;
            }

            if !iter_lines.is_empty() {
                iter_lines.sort_by(|a, b| b.0.cmp(&a.0));
                overall_best = Some(iter_lines[0].1.clone());

                let elapsed_ms = self.start_time.elapsed().as_millis().max(1) as u64;
                let nps = (self.nodes * 1000) / elapsed_ms;

                for (idx, (sc, _bm, pv)) in iter_lines.iter().enumerate() {
                    let pv_str: Vec<String> = pv
                        .iter()
                        .map(|m| UciMove::from_standard(m).to_string())
                        .collect();
                    println!(
                        "info depth {} seldepth {} multipv {} score {} nodes {} nps {} time {} pv {}",
                        depth,
                        depth,
                        idx + 1,
                        Self::format_score(*sc),
                        self.nodes,
                        nps,
                        elapsed_ms,
                        pv_str.join(" ")
                    );
                }
            }

            if self.aborted {
                break;
            }
        }

        overall_best
    }
}
