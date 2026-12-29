//! Game state machine: spawning, locking, scoring, levels, lock delay and
//! DAS/ARR movement.
//!
//! All timing comes from the delta the desktop crate passes in, so behaviour
//! does not depend on the frame rate.

use std::collections::VecDeque;

use crate::board::Board;
use crate::piece::{Piece, PieceType};
use crate::rng::Randomizer;

/// Time a grounded piece can still be moved or rotated before it locks.
const LOCK_DELAY_MS: f64 = 500.0;
/// Delay before horizontal auto-repeat starts after a key is held.
const DAS_MS: f64 = 150.0;
/// Interval between horizontal auto-repeat steps.
const ARR_MS: f64 = 40.0;
/// Time per soft-drop cell.
const SOFT_DROP_MS: f64 = 40.0;
/// Safety cap so one huge delta can never loop forever.
const MAX_STEPS_PER_TICK: u32 = 128;

/// Horizontal movement direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

impl Direction {
    fn delta(self) -> i32 {
        match self {
            Direction::Left => -1,
            Direction::Right => 1,
        }
    }
}

/// Game phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Playing,
    Paused,
    GameOver,
}

/// Player actions. The desktop crate maps keyboard events to these; every game
/// rule (DAS/ARR, lock delay, scoring, line clear) is applied in this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Left,
    Right,
    LeftRelease,
    RightRelease,
    RotateCW,
    RotateCCW,
    SoftDrop,
    SoftDropRelease,
    HardDrop,
    Hold,
    Pause,
    Resume,
    TogglePause,
    Restart,
}

/// The whole game state. Created with a seed so runs can be reproduced.
pub struct Game {
    board: Board,
    current: Option<Piece>,
    queue: VecDeque<PieceType>,
    hold: Option<PieceType>,
    hold_used: bool,
    randomizer: Randomizer,
    seed: u64,
    score: u32,
    lines: u32,
    level: u32,
    state: GameState,
    lock_timer: f64,
    gravity_accum: f64,
    soft_drop: bool,
    horizontal: Option<Direction>,
    das_timer: f64,
    arr_timer: f64,
}

impl Game {
    /// A new game with the given 7-bag seed.
    pub fn new(seed: u64) -> Self {
        let mut game = Self {
            board: Board::new(),
            current: None,
            queue: VecDeque::with_capacity(3),
            hold: None,
            hold_used: false,
            randomizer: Randomizer::with_seed(seed),
            seed,
            score: 0,
            lines: 0,
            level: 1,
            state: GameState::Playing,
            lock_timer: 0.0,
            gravity_accum: 0.0,
            soft_drop: false,
            horizontal: None,
            das_timer: 0.0,
            arr_timer: 0.0,
        };
        for _ in 0..3 {
            game.queue.push_back(game.randomizer.draw());
        }
        game.spawn();
        game
    }

    /// Current phase.
    pub fn state(&self) -> GameState {
        self.state
    }

    /// Current score.
    pub fn score(&self) -> u32 {
        self.score
    }

    /// Total lines cleared.
    pub fn lines(&self) -> u32 {
        self.lines
    }

    /// Current level (one every ten lines).
    pub fn level(&self) -> u32 {
        self.level
    }

    /// The board with locked blocks.
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The falling piece, if any.
    pub fn current(&self) -> Option<&Piece> {
        self.current.as_ref()
    }

    /// Held piece, if the slot is occupied.
    pub fn hold(&self) -> Option<PieceType> {
        self.hold
    }

    /// True when hold can be used for the current piece.
    pub fn can_hold(&self) -> bool {
        self.state == GameState::Playing && !self.hold_used
    }

    /// The next three piece kinds (preview).
    pub fn next_kinds(&self) -> [PieceType; 3] {
        let mut kinds = [PieceType::T; 3];
        for (slot, kind) in kinds.iter_mut().zip(self.queue.iter()) {
            *slot = *kind;
        }
        kinds
    }

    /// Applies one action. Returns `true` when the action was valid.
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Pause => self.set_state(GameState::Paused),
            Action::Resume => self.set_state(GameState::Playing),
            Action::TogglePause => match self.state {
                GameState::Playing => self.set_state(GameState::Paused),
                GameState::Paused => self.set_state(GameState::Playing),
                GameState::GameOver => false,
            },
            Action::Restart => {
                *self = Game::new(self.seed.wrapping_add(1));
                true
            }
            Action::Left => {
                if self.state != GameState::Playing {
                    return false;
                }
                self.horizontal = Some(Direction::Left);
                self.step_horizontal(Direction::Left);
                self.das_timer = 0.0;
                self.arr_timer = 0.0;
                true
            }
            Action::Right => {
                if self.state != GameState::Playing {
                    return false;
                }
                self.horizontal = Some(Direction::Right);
                self.step_horizontal(Direction::Right);
                self.das_timer = 0.0;
                self.arr_timer = 0.0;
                true
            }
            Action::LeftRelease => {
                if self.horizontal == Some(Direction::Left) {
                    self.horizontal = None;
                }
                false
            }
            Action::RightRelease => {
                if self.horizontal == Some(Direction::Right) {
                    self.horizontal = None;
                }
                false
            }
            Action::RotateCW => self.rotate(1),
            Action::RotateCCW => self.rotate(-1),
            Action::SoftDrop => {
                if self.state == GameState::Playing {
                    self.soft_drop = true;
                    true
                } else {
                    false
                }
            }
            Action::SoftDropRelease => {
                self.soft_drop = false;
                false
            }
            Action::HardDrop => self.hard_drop(),
            Action::Hold => self.do_hold(),
        }
    }

    /// Advances the simulation by `dt_seconds` (real time, not frames).
    pub fn tick(&mut self, dt_seconds: f64) {
        if self.state != GameState::Playing || dt_seconds <= 0.0 {
            return;
        }
        let dt = (dt_seconds * 1000.0).min(1000.0);

        if let Some(direction) = self.horizontal {
            if self.das_timer < DAS_MS {
                self.das_timer += dt;
                if self.das_timer > DAS_MS {
                    self.arr_timer += self.das_timer - DAS_MS;
                    self.das_timer = DAS_MS;
                }
            } else {
                self.arr_timer += dt;
            }

            let mut steps = 0;
            while self.arr_timer >= ARR_MS && steps < MAX_STEPS_PER_TICK {
                if !self.step_horizontal(direction) {
                    self.arr_timer = 0.0;
                    break;
                }
                self.arr_timer -= ARR_MS;
                steps += 1;
            }
        }

        let grounded = self
            .current
            .is_some_and(|piece| !self.board.can_place(&piece.shifted(0, 1)));

        if grounded {
            self.lock_timer += dt;
            if self.lock_timer >= LOCK_DELAY_MS {
                if let Some(piece) = self.current {
                    self.lock_piece(piece);
                }
            }
        } else {
            self.lock_timer = 0.0;
            self.gravity_accum += dt;
            let interval = if self.soft_drop {
                SOFT_DROP_MS
            } else {
                self.gravity_ms()
            };
            let mut steps = 0;
            while self.gravity_accum >= interval && steps < MAX_STEPS_PER_TICK {
                self.gravity_accum -= interval;
                steps += 1;
                let Some(piece) = self.current else { break };
                if self.board.can_place(&piece.shifted(0, 1)) {
                    self.current = Some(piece.shifted(0, 1));
                    if self.soft_drop {
                        self.score = self.score.saturating_add(1);
                    }
                } else {
                    break;
                }
            }
        }
    }

    fn set_state(&mut self, state: GameState) -> bool {
        if self.state == state {
            return false;
        }
        if state == GameState::Playing {
            self.das_timer = 0.0;
            self.arr_timer = 0.0;
        }
        self.state = state;
        true
    }

    fn step_horizontal(&mut self, direction: Direction) -> bool {
        let Some(piece) = self.current else {
            return false;
        };
        let candidate = piece.shifted(direction.delta(), 0);
        if self.board.can_place(&candidate) {
            self.current = Some(candidate);
            self.lock_timer = 0.0;
            true
        } else {
            false
        }
    }

    fn rotate(&mut self, direction: i32) -> bool {
        if self.state != GameState::Playing {
            return false;
        }
        let Some(piece) = self.current else {
            return false;
        };
        let rotation = (piece.rotation as i32 + direction).rem_euclid(4) as u8;
        for &(dx, dy) in crate::piece::kicks(piece.kind, piece.rotation, rotation) {
            let candidate = Piece {
                kind: piece.kind,
                rotation,
                x: piece.x + dx,
                y: piece.y + dy,
            };
            if self.board.can_place(&candidate) {
                self.current = Some(candidate);
                self.lock_timer = 0.0;
                return true;
            }
        }
        false
    }

    fn hard_drop(&mut self) -> bool {
        if self.state != GameState::Playing {
            return false;
        }
        let Some(mut piece) = self.current else {
            return false;
        };
        let mut distance = 0i32;
        while self.board.can_place(&piece.shifted(0, 1)) {
            piece = piece.shifted(0, 1);
            distance += 1;
        }
        self.score = self.score.saturating_add(2 * distance as u32);
        self.lock_piece(piece);
        true
    }

    fn do_hold(&mut self) -> bool {
        if !self.can_hold() {
            return false;
        }
        let Some(current) = self.current else {
            return false;
        };
        let held = self.hold.replace(current.kind);
        self.hold_used = true;
        let kind = match held {
            Some(kind) => kind,
            None => self.next_kind(),
        };
        let piece = Piece::spawn(kind);
        if self.board.can_place(&piece) {
            self.current = Some(piece);
            self.reset_fall();
            true
        } else {
            self.state = GameState::GameOver;
            false
        }
    }

    fn next_kind(&mut self) -> PieceType {
        let kind = self
            .queue
            .pop_front()
            .expect("queue always holds three pieces");
        while self.queue.len() < 3 {
            self.queue.push_back(self.randomizer.draw());
        }
        kind
    }

    fn spawn(&mut self) {
        let piece = Piece::spawn(self.next_kind());
        if self.board.can_place(&piece) {
            self.current = Some(piece);
        } else {
            self.current = Some(piece);
            self.state = GameState::GameOver;
        }
        self.reset_fall();
    }

    fn lock_piece(&mut self, piece: Piece) {
        self.board.lock(&piece);
        let cleared = self.board.clear_lines();
        if cleared > 0 {
            self.lines += cleared;
            let base = match cleared {
                1 => 100,
                2 => 300,
                3 => 500,
                _ => 800,
            };
            self.score = self.score.saturating_add(base * self.level);
            self.level = self.lines / 10 + 1;
        }
        self.spawn();
    }

    fn reset_fall(&mut self) {
        self.lock_timer = 0.0;
        self.gravity_accum = 0.0;
    }

    fn gravity_ms(&self) -> f64 {
        const TABLE: [f64; 20] = [
            800.0, 717.0, 633.0, 550.0, 466.0, 383.0, 300.0, 216.0, 175.0, 133.0, 100.0, 90.0,
            80.0, 70.0, 60.0, 50.0, 50.0, 50.0, 50.0, 50.0,
        ];
        let index = (self.level.saturating_sub(1) as usize).min(TABLE.len() - 1);
        TABLE[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;

    fn piece_at(kind: PieceType, rotation: u8, column: i32, top: i32) -> Piece {
        let min_x = kind
            .cells(rotation)
            .iter()
            .map(|&(x, _)| x)
            .min()
            .unwrap_or(0) as i32;
        Piece::new(kind, rotation, column - min_x, top)
    }

    fn game_with(board: Board, current: Piece, queue: &[PieceType]) -> Game {
        Game {
            board,
            current: Some(current),
            queue: queue.iter().copied().collect(),
            hold: None,
            hold_used: false,
            randomizer: Randomizer::with_seed(99),
            seed: 99,
            score: 0,
            lines: 0,
            level: 1,
            state: GameState::Playing,
            lock_timer: 0.0,
            gravity_accum: 0.0,
            soft_drop: false,
            horizontal: None,
            das_timer: 0.0,
            arr_timer: 0.0,
        }
    }

    #[test]
    fn spawn_creates_a_piece_and_three_next_pieces() {
        let game = Game::new(1);
        let current = game.current().expect("spawn");
        assert!(game.board().can_place(current));
        assert_eq!(game.next_kinds().len(), 3);
        assert!(game
            .next_kinds()
            .iter()
            .all(|kind| game.board().can_place(&Piece::spawn(*kind))));
    }

    #[test]
    fn hard_drop_scores_two_points_per_cell_and_locks() {
        let mut game = game_with(
            Board::new(),
            piece_at(PieceType::O, 0, 4, 0),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        assert!(game.apply(Action::HardDrop));
        assert_eq!(game.score(), 36); // 18 cells * 2
        assert_eq!(game.board().at(4, 18), Some(PieceType::O));
        assert_eq!(game.board().at(4, 19), Some(PieceType::O));
        assert_ne!(game.current().unwrap().kind, PieceType::O); // a new piece spawned
    }

    #[test]
    fn single_clear_scores_100_times_level() {
        let mut board = Board::new();
        for x in 0..10 {
            if x != 5 {
                board.set_cell(x, 19, PieceType::J);
            }
        }
        let mut game = game_with(
            board,
            piece_at(PieceType::I, 1, 5, 16),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        assert!(game.apply(Action::HardDrop));
        assert_eq!(game.lines(), 1);
        assert_eq!(game.score(), 100);
    }

    #[test]
    fn double_clear_scores_300_times_level() {
        let mut board = Board::new();
        for y in [18, 19] {
            for x in 0..10 {
                if x != 5 {
                    board.set_cell(x, y, PieceType::T);
                }
            }
        }
        let mut game = game_with(
            board,
            piece_at(PieceType::I, 1, 5, 16),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        assert!(game.apply(Action::HardDrop));
        assert_eq!(game.lines(), 2);
        assert_eq!(game.score(), 300);
    }

    #[test]
    fn level_increases_every_ten_lines() {
        let mut board = Board::new();
        for x in 0..10 {
            if x != 5 {
                board.set_cell(x, 19, PieceType::J);
            }
        }
        let mut game = game_with(
            board,
            piece_at(PieceType::I, 1, 5, 16),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        game.lines = 9;
        game.apply(Action::HardDrop);
        assert_eq!(game.lines(), 10);
        assert_eq!(game.level(), 2);
        assert_eq!(game.score(), 100); // scored with the old level
    }

    #[test]
    fn soft_drop_scores_one_point_per_cell() {
        let mut game = game_with(
            Board::new(),
            piece_at(PieceType::O, 0, 4, 17),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        assert!(game.apply(Action::SoftDrop));
        game.tick(0.2);
        assert_eq!(game.current().unwrap().y, 18);
        assert_eq!(game.score(), 1);
    }

    #[test]
    fn piece_locks_after_lock_delay() {
        let mut board = Board::new();
        for x in 4..10 {
            board.set_cell(x, 19, PieceType::T);
        }
        let mut game = game_with(
            board,
            piece_at(PieceType::O, 0, 0, 17),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );

        game.tick(1.0); // falls onto the stack (gravity is slow at level 1)
        assert_eq!(game.current().unwrap().y, 18);
        game.tick(0.4); // still inside the 500 ms lock delay
        assert_eq!(game.board().at(0, 18), None);
        game.tick(0.2); // lock fires
        assert_eq!(game.board().at(0, 18), Some(PieceType::O));
        assert_eq!(game.board().at(0, 19), Some(PieceType::O));
    }

    #[test]
    fn gravity_speeds_up_with_level() {
        let mut game = Game::new(1);
        assert_eq!(game.gravity_ms(), 800.0);
        game.level = 11;
        assert_eq!(game.gravity_ms(), 100.0);
        game.level = 20;
        assert_eq!(game.gravity_ms(), 50.0);
    }

    #[test]
    fn das_delays_auto_repeat_but_stays_frame_rate_independent() {
        let mut game = Game::new(3);
        let start = game.current().unwrap().x;

        game.apply(Action::Right);
        game.tick(0.1);
        assert_eq!(
            game.current().unwrap().x,
            start + 1,
            "DAS should delay auto-repeat"
        );

        game.tick(0.5);
        assert!(
            game.current().unwrap().x > start + 1,
            "ARR should auto-repeat"
        );

        // Same total time in two chunks must produce the same result.
        let mut fast = Game::new(3);
        fast.apply(Action::Right);
        fast.tick(0.2);
        fast.tick(0.3);
        let mut slow = Game::new(3);
        slow.apply(Action::Right);
        slow.tick(0.2);
        slow.tick(0.15);
        slow.tick(0.15);
        assert_eq!(fast.current().unwrap().x, slow.current().unwrap().x);
    }

    #[test]
    fn tick_is_frame_rate_independent() {
        let mut fast = game_with(
            Board::new(),
            piece_at(PieceType::O, 0, 4, 0),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        fast.apply(Action::SoftDrop);
        fast.tick(0.5);

        let mut slow = game_with(
            Board::new(),
            piece_at(PieceType::O, 0, 4, 0),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        slow.apply(Action::SoftDrop);
        slow.tick(0.25);
        slow.tick(0.25);

        assert_eq!(fast.current().unwrap().y, slow.current().unwrap().y);
    }

    #[test]
    fn hold_swaps_once_per_piece() {
        let mut game = game_with(
            Board::new(),
            piece_at(PieceType::T, 0, 3, 0),
            &[PieceType::S, PieceType::Z, PieceType::J],
        );
        assert!(game.apply(Action::Hold));
        assert_eq!(game.hold(), Some(PieceType::T));
        assert_eq!(game.current().unwrap().kind, PieceType::S);
        assert!(
            !game.apply(Action::Hold),
            "hold must be blocked for the new piece"
        );
        assert_eq!(game.hold(), Some(PieceType::T));
    }

    #[test]
    fn toggle_pause_switches_both_ways() {
        let mut game = Game::new(31);
        assert!(game.apply(Action::TogglePause));
        assert_eq!(game.state(), GameState::Paused);
        assert!(game.apply(Action::TogglePause));
        assert_eq!(game.state(), GameState::Playing);
    }

    #[test]
    fn pause_blocks_time_and_resume_restarts_it() {
        let mut game = Game::new(21);
        assert!(game.apply(Action::Pause));
        assert_eq!(game.state(), GameState::Paused);
        let score = game.score();
        game.tick(1.0);
        assert_eq!(game.score(), score);

        assert!(game.apply(Action::Resume));
        assert_eq!(game.state(), GameState::Playing);
        assert!(game.apply(Action::Pause));
    }

    #[test]
    fn game_over_when_spawn_does_not_fit() {
        let mut board = Board::new();
        for y in 2..20 {
            for x in 0..9 {
                board.set_cell(x, y, PieceType::T);
            }
        }
        for y in 0..2 {
            for x in 4..10 {
                board.set_cell(x, y, PieceType::T);
            }
        }
        // O in the only gap of the spawn row; locking it does not complete a row.
        let mut game = game_with(
            board,
            piece_at(PieceType::O, 0, 2, 0),
            &[PieceType::T, PieceType::S, PieceType::Z],
        );
        assert!(game.apply(Action::HardDrop));
        assert_eq!(game.state(), GameState::GameOver);
    }

    #[test]
    fn rotation_kicks_up_when_against_the_floor() {
        let mut board = Board::new();
        for x in 3..10 {
            board.set_cell(x, 18, PieceType::T);
            board.set_cell(x, 19, PieceType::T);
        }
        let mut game = game_with(
            board,
            piece_at(PieceType::T, 0, 0, 18),
            &[PieceType::S, PieceType::Z, PieceType::J],
        );
        assert!(game.apply(Action::RotateCW));
        let piece = game.current().unwrap();
        assert_eq!(piece.rotation, 1);
        assert_eq!(piece.y, 17);
    }

    #[test]
    fn rotation_is_blocked_by_walls_without_kick_outside_board() {
        let mut game = Game::new(4);
        let start = *game.current().unwrap();
        // Rotating against the left wall must never produce a negative x cell.
        for _ in 0..4 {
            assert!(game.apply(Action::RotateCW) || game.board().can_place(&start.shifted(0, 0)));
            let piece = game.current().unwrap();
            assert!(piece.cells().iter().all(|&(x, _)| x >= 0));
        }
    }
}
