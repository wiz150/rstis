//! Rule engine for the rustris Tetris clone.
//!
//! This crate has no windowing, rendering or input dependency: it decides how
//! the game behaves (board, pieces, rotation with wall kicks, 7-bag, scoring,
//! levels, lock delay, DAS/ARR). The desktop crate only draws state and maps
//! keyboard events to [`Action`] values.

pub mod board;
pub mod game;
pub mod piece;
pub mod rng;

pub use board::{Board, HEIGHT, WIDTH};
pub use game::{Action, Game, GameState};
pub use piece::{Piece, PieceType};
pub use rng::Randomizer;
