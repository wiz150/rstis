//! The 10x20 playfield: occupancy checks, locking and line clearing.
//!
//! Coordinates are `(x, y)` with `x` in `0..WIDTH` and `y` in `0..HEIGHT`;
//! `y == 0` is the top row and `y == HEIGHT - 1` the bottom row.

use crate::piece::{Piece, PieceType};

/// Width of the playfield in columns.
pub const WIDTH: usize = 10;
/// Height of the playfield in rows.
pub const HEIGHT: usize = 20;

/// A grid of locked blocks. Empty cells are `None`.
#[derive(Clone, Debug)]
pub struct Board {
    cells: [[Option<PieceType>; WIDTH]; HEIGHT],
}

impl Board {
    /// An empty board.
    pub fn new() -> Self {
        Self {
            cells: [[None; WIDTH]; HEIGHT],
        }
    }

    /// True when `(x, y)` lies inside the playfield.
    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < WIDTH && (y as usize) < HEIGHT
    }

    /// Block type at `(x, y)`, or `None` when the cell is empty or outside the field.
    pub fn at(&self, x: i32, y: i32) -> Option<PieceType> {
        if !self.inside(x, y) {
            return None;
        }
        self.cells[y as usize][x as usize]
    }

    /// True when every cell of `piece` is inside the field and empty.
    pub fn can_place(&self, piece: &Piece) -> bool {
        piece
            .cells()
            .iter()
            .all(|&(x, y)| self.inside(x, y) && self.at(x, y).is_none())
    }

    /// Writes `piece` into the grid. The caller must ensure [`Board::can_place`].
    pub fn lock(&mut self, piece: &Piece) {
        for (x, y) in piece.cells() {
            self.cells[y as usize][x as usize] = Some(piece.kind);
        }
    }

    /// Removes full rows, drops everything above them down, and returns how
    /// many rows were removed.
    pub fn clear_lines(&mut self) -> u32 {
        let mut kept: Vec<[Option<PieceType>; WIDTH]> = Vec::with_capacity(HEIGHT);
        let mut cleared = 0u32;

        for row in self.cells.iter() {
            if row.iter().all(|cell| cell.is_some()) {
                cleared += 1;
            } else {
                kept.push(*row);
            }
        }

        let mut cells = [[None; WIDTH]; HEIGHT];
        let offset = HEIGHT - kept.len();
        for (index, row) in kept.into_iter().enumerate() {
            cells[index + offset] = row;
        }
        self.cells = cells;
        cleared
    }
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl Board {
    /// Test helper: place a block without collision checks.
    pub(crate) fn set_cell(&mut self, x: i32, y: i32, kind: PieceType) {
        self.cells[y as usize][x as usize] = Some(kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_row(board: &mut Board, y: usize) {
        board.cells[y].fill(Some(PieceType::T));
    }

    #[test]
    fn empty_board_allows_spawn() {
        let board = Board::new();
        let piece = Piece::spawn(PieceType::O);
        assert!(board.can_place(&piece));
        assert_eq!(board.at(0, 0), None);
    }

    #[test]
    fn rejects_piece_outside_bounds() {
        let board = Board::new();
        let piece = Piece {
            kind: PieceType::O,
            rotation: 0,
            x: -1,
            y: 0,
        };
        assert!(!board.can_place(&piece));
        let piece = Piece {
            kind: PieceType::O,
            rotation: 0,
            x: WIDTH as i32,
            y: 0,
        };
        assert!(!board.can_place(&piece));
        let piece = Piece {
            kind: PieceType::O,
            rotation: 0,
            x: 0,
            y: HEIGHT as i32,
        };
        assert!(!board.can_place(&piece));
    }

    #[test]
    fn locked_block_blocks_placement() {
        let mut board = Board::new();
        board.cells[0][0] = Some(PieceType::I);
        let piece = Piece {
            kind: PieceType::O,
            rotation: 0,
            x: 0,
            y: 0,
        };
        assert!(!board.can_place(&piece));
    }

    #[test]
    fn clears_one_row_and_shifts_rows_down() {
        let mut board = Board::new();
        board.cells[18][0] = Some(PieceType::O);
        fill_row(&mut board, 19);

        assert_eq!(board.clear_lines(), 1);
        assert_eq!(board.cells[19][0], Some(PieceType::O));
        assert_eq!(board.cells[18][0], None);
    }

    #[test]
    fn clears_four_rows_at_once() {
        let mut board = Board::new();
        board.set_cell(0, 15, PieceType::L);
        for y in 16..=19 {
            fill_row(&mut board, y);
        }
        assert_eq!(board.clear_lines(), 4);
        assert_eq!(board.cells[19][0], Some(PieceType::L));
        assert_eq!(board.cells[15][0], None);
    }

    #[test]
    fn leaves_incomplete_rows() {
        let mut board = Board::new();
        fill_row(&mut board, 19);
        board.cells[19][0] = None;
        assert_eq!(board.clear_lines(), 0);
        assert_eq!(board.cells[19][0], None);
        assert_eq!(board.cells[18][0], None);
    }
}
