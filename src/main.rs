// Rusty Metal - UCI Chess Engine
// Copyright (C) 2027 Sefa Burnaz (Sefa177) - Licensed under AGPL-3.0-or-later
mod eval;
mod search;

use search::{Searcher, SearchLimits};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::{Zobrist64, ZobristHash};
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn main() {
    let stdin = io::stdin();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let mut searcher = Searcher::new(64, stop_flag.clone());
    let mut pos = Chess::default();
    let mut history: Vec<u64> = vec![pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0];
    let mut multipv: usize = 1;

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        match tokens[0] {
            "uci" => {
                println!("id name Rusty Metal 1.1");
                println!("id author Sefa177");
                println!("option name Hash type spin default 64 min 1 max 1024");
                println!("option name MultiPV type spin default 1 min 1 max 10");
                println!("option name Threads type spin default 1 min 1 max 1");
                println!("uciok");
                let _ = io::stdout().flush();
            }
            "isready" => {
                println!("readyok");
                let _ = io::stdout().flush();
            }
            "ucinewgame" => {
                searcher.tt.clear();
                pos = Chess::default();
                history = vec![pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0];
            }
            "setoption" => {
                if let Some(name_pos) = tokens.iter().position(|&t| t.eq_ignore_ascii_case("name")) {
                    if let Some(val_pos) = tokens.iter().position(|&t| t.eq_ignore_ascii_case("value")) {
                        if name_pos + 1 < val_pos && val_pos + 1 < tokens.len() {
                            let opt_name = tokens[name_pos + 1..val_pos].join(" ");
                            let opt_val = tokens[val_pos + 1];
                            if opt_name.eq_ignore_ascii_case("Hash") {
                                if let Ok(mb) = opt_val.parse::<usize>() {
                                    searcher = Searcher::new(mb, stop_flag.clone());
                                }
                            } else if opt_name.eq_ignore_ascii_case("MultiPV") {
                                if let Ok(mpv) = opt_val.parse::<usize>() {
                                    multipv = mpv.clamp(1, 10);
                                }
                            }
                        }
                    }
                }
            }
            "position" => {
                let moves_idx = tokens.iter().position(|&t| t == "moves");
                if tokens.get(1) == Some(&"startpos") {
                    pos = Chess::default();
                } else if tokens.get(1) == Some(&"fen") {
                    let fen_end = moves_idx.unwrap_or(tokens.len());
                    let fen_str = tokens[2..fen_end].join(" ");
                    if let Ok(fen) = fen_str.parse::<Fen>() {
                        if let Ok(parsed) = fen.into_position(CastlingMode::Standard) {
                            pos = parsed;
                        }
                    }
                }
                history = vec![pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0];

                if let Some(m_idx) = moves_idx {
                    for mv_str in &tokens[m_idx + 1..] {
                        if let Ok(uci) = mv_str.parse::<UciMove>() {
                            if let Ok(mv) = uci.to_move(&pos) {
                                pos.play_unchecked(&mv);
                                history.push(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0);
                            }
                        }
                    }
                }
            }
            "go" => {
                stop_flag.store(false, Ordering::Relaxed);
                let mut max_depth: u8 = 12;
                let mut movetime: Option<Duration> = None;
                let mut wtime: Option<u64> = None;
                let mut btime: Option<u64> = None;
                let mut winc: u64 = 0;
                let mut binc: u64 = 0;

                let mut i = 1;
                while i < tokens.len() {
                    match tokens[i] {
                        "depth" if i + 1 < tokens.len() => {
                            if let Ok(d) = tokens[i + 1].parse::<u8>() {
                                max_depth = d.min(60);
                            }
                            i += 1;
                        }
                        "movetime" if i + 1 < tokens.len() => {
                            if let Ok(ms) = tokens[i + 1].parse::<u64>() {
                                movetime = Some(Duration::from_millis(ms.max(10)));
                                if !tokens.contains(&"depth") {
                                    max_depth = 60;
                                }
                            }
                            i += 1;
                        }
                        "wtime" if i + 1 < tokens.len() => {
                            wtime = tokens[i + 1].parse().ok();
                            i += 1;
                        }
                        "btime" if i + 1 < tokens.len() => {
                            btime = tokens[i + 1].parse().ok();
                            i += 1;
                        }
                        "winc" if i + 1 < tokens.len() => {
                            winc = tokens[i + 1].parse().unwrap_or(0);
                            i += 1;
                        }
                        "binc" if i + 1 < tokens.len() => {
                            binc = tokens[i + 1].parse().unwrap_or(0);
                            i += 1;
                        }
                        "infinite" => {
                            max_depth = 60;
                        }
                        _ => {}
                    }
                    i += 1;
                }

                if movetime.is_none() {
                    let my_time = match pos.turn() {
                        shakmaty::Color::White => wtime,
                        shakmaty::Color::Black => btime,
                    };
                    let my_inc = match pos.turn() {
                        shakmaty::Color::White => winc,
                        shakmaty::Color::Black => binc,
                    };
                    if let Some(t_ms) = my_time {
                        let alloc = (t_ms / 28 + my_inc / 2).max(25).min(t_ms / 2 + 10);
                        movetime = Some(Duration::from_millis(alloc));
                        max_depth = 60;
                    }
                }

                let limits = SearchLimits {
                    max_depth,
                    movetime,
                    multipv,
                };

                if let Some(best) = searcher.search(&pos, &limits, &mut history) {
                    println!("bestmove {}", UciMove::from_standard(&best));
                } else {
                    println!("bestmove 0000");
                }
                let _ = io::stdout().flush();
            }
            "stop" => {
                stop_flag.store(true, Ordering::Relaxed);
            }
            "quit" => break,
            _ => {}
        }
    }
}
