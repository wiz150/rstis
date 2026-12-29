//! Game application: owns the core `Game`, feeds input, advances time by real
//! delta and tracks the high score. Rendering lives in `render`.

use std::collections::HashSet;
use std::path::PathBuf;

use tetris_core::{Game, GameState};

use crate::highscore;
use crate::input::{self, Key};

pub struct GameApp {
    game: Game,
    high_score: u32,
    high_score_path: PathBuf,
    held: HashSet<Key>,
}

impl GameApp {
    pub fn new() -> Self {
        let high_score_path = highscore::default_path();
        let high_score = highscore::load_high_score(&high_score_path).unwrap_or(0);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u64)
            .unwrap_or(0);
        Self {
            game: Game::new(seed),
            high_score,
            high_score_path,
            held: HashSet::new(),
        }
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn high_score(&self) -> u32 {
        self.high_score
    }

    /// Applies a press only on the first event for a key, so OS auto-repeat
    /// cannot spin the piece or spam hard drops. Core handles DAS/ARR while held.
    pub fn on_press(&mut self, key: Key) {
        if self.held.insert(key) {
            if let Some(action) = input::action_for_key(key, true) {
                self.game.apply(action);
            }
        }
    }

    pub fn on_release(&mut self, key: Key) {
        self.held.remove(&key);
        if let Some(action) = input::action_for_key(key, false) {
            self.game.apply(action);
        }
    }

    /// Advances the simulation with a real-time delta and persists a new record.
    pub fn update(&mut self, dt: f64) {
        if self.game.state() == GameState::Playing {
            self.game.tick(dt);
        }
        if self.game.state() == GameState::GameOver && self.game.score() > self.high_score {
            self.high_score = self.game.score();
            if let Err(err) = highscore::save_high_score(&self.high_score_path, self.high_score) {
                eprintln!("gagal menyimpan high score: {err}");
            }
        }
    }
}
