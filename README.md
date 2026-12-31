# Rusty Metal

A fast, zero-allocation UCI chess engine written in **Rust** (`~2.3M NPS` single-thread), built to run standalone or inside [Checkmate](https://github.com) via **Select Custom Stockfish**.

## Features

- **Search:** Iterative deepening Negamax with Principal Variation Search (PVS), Aspiration Windows, Null Move Pruning (NMP), Reverse Futility Pruning, Late Move Reductions (LMR), and Quiescence Search with Delta Pruning.
- **Move Ordering:** Zobrist Transposition Table move, MVV-LVA captures, Killer Moves, and History Heuristic.
- **Evaluation:** PeSTO tapered evaluation (middlegame/endgame interpolation, piece-square tables, and bishop-pair bonus).
- **UCI Protocol:** Full support for `MultiPV` (up to 10 lines), configurable `Hash`, `depth`, `movetime`, and tournament time controls (`wtime`/`btime`/`winc`/`binc`).

## Build & Run

```bash
cargo build --release
./target/release/rusty-metal
```
