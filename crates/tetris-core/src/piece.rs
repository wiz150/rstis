//! The seven tetrominoes, their SRS bounding boxes and wall kicks.
//!
//! Every piece is stored as cells inside a bounding box: 4x4 for `I`, 3x3 for
//! the rest. Rotation is a matrix rotation in that box (matching the SRS spawn
//! orientations), and a wall-kick table is tried in order when the rotated
//! position does not fit.

/// The seven tetromino types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PieceType {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl PieceType {
    /// All seven pieces, in the order the 7-bag fills each bag with.
    pub const ALL: [PieceType; 7] = [
        PieceType::I,
        PieceType::O,
        PieceType::T,
        PieceType::S,
        PieceType::Z,
        PieceType::J,
        PieceType::L,
    ];

    /// Size of the bounding box used for rotations.
    pub fn box_size(self) -> usize {
        match self {
            PieceType::I => 4,
            _ => 3,
        }
    }

    /// Cells of `self` in `rotation` (0..=3) as offsets from the box's top-left.
    pub fn cells(self, rotation: u8) -> [(u8, u8); 4] {
        let rotation = rotation % 4;
        let base: [(u8, u8); 4] = match self {
            PieceType::I => [(0, 1), (1, 1), (2, 1), (3, 1)],
            // O stays anchored so it never shifts when it "rotates".
            PieceType::O => [(0, 0), (1, 0), (0, 1), (1, 1)],
            PieceType::T => [(1, 0), (0, 1), (1, 1), (2, 1)],
            PieceType::S => [(1, 0), (2, 0), (0, 1), (1, 1)],
            PieceType::Z => [(0, 0), (1, 0), (1, 1), (2, 1)],
            PieceType::J => [(0, 0), (0, 1), (1, 1), (2, 1)],
            PieceType::L => [(2, 0), (0, 1), (1, 1), (2, 1)],
        };

        if self == PieceType::O && rotation != 0 {
            return base;
        }

        let size = self.box_size() as u8;
        let mut cells = [(0u8, 0u8); 4];
        for (index, &(x, y)) in base.iter().enumerate() {
            cells[index] = match rotation {
                0 => (x, y),
                1 => (y, size - 1 - x),
                2 => (size - 1 - x, size - 1 - y),
                _ => (size - 1 - y, x),
            };
        }
        cells
    }
}

/// A falling piece: kind, rotation state and the top-left corner of its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceType,
    pub rotation: u8,
    pub x: i32,
    pub y: i32,
}

impl Piece {
    /// A piece with an explicit rotation and box origin.
    pub fn new(kind: PieceType, rotation: u8, x: i32, y: i32) -> Self {
        Self {
            kind,
            rotation: rotation % 4,
            x,
            y,
        }
    }

    /// A freshly spawned piece: horizontal for `I`, resting on the top row.
    pub fn spawn(kind: PieceType) -> Self {
        let x = match kind {
            PieceType::I => 3,
            PieceType::O => 4,
            _ => 3,
        };
        Self::new(kind, 0, x, 0)
    }

    /// Absolute board cells occupied by the piece.
    pub fn cells(&self) -> [(i32, i32); 4] {
        let offset = self.kind.cells(self.rotation);
        let mut cells = [(0i32, 0i32); 4];
        for (index, &(x, y)) in offset.iter().enumerate() {
            cells[index] = (self.x + x as i32, self.y + y as i32);
        }
        cells
    }

    /// The same piece moved by `(dx, dy)`.
    pub fn shifted(&self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..*self
        }
    }
}

/// Wall-kick offsets `(dx, dy)` (dy grows downward) tried in order when rotating
/// from `from` to `to`. `I` gets wider kicks (two columns) because it is the only
/// piece in a 4x4 box; the other pieces share one SRS-style table.
pub(crate) fn kicks(kind: PieceType, from: u8, to: u8) -> &'static [(i32, i32)] {
    if kind == PieceType::I {
        return match (from % 4, to % 4) {
            (0 | 2, 1 | 3) => &[(0, 0), (-1, 0), (1, 0), (0, -1), (-2, 0), (2, 0)],
            (1 | 3, 0 | 2) => &[(0, 0), (1, 0), (-1, 0), (0, -1), (2, 0), (-2, 0)],
            _ => &[(0, 0)],
        };
    }
    let _ = (from, to);
    &[(0, 0), (-1, 0), (1, 0), (0, -1), (-1, -1), (1, -1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted_cells(piece: Piece) -> Vec<(i32, i32)> {
        let mut cells = piece.cells();
        cells.sort();
        cells.to_vec()
    }

    #[test]
    fn i_piece_is_horizontal_then_vertical() {
        let horizontal = Piece::spawn(PieceType::I).cells();
        assert_eq!(horizontal, [(3, 1), (4, 1), (5, 1), (6, 1)]);

        let mut vertical: Vec<(i32, i32)> = Piece::new(PieceType::I, 1, 3, 0).cells().to_vec();
        vertical.sort();
        assert_eq!(vertical, vec![(4, 0), (4, 1), (4, 2), (4, 3)]);
    }

    #[test]
    fn o_piece_does_not_move_when_rotated() {
        let base = Piece::spawn(PieceType::O).cells();
        for rotation in 1..4 {
            assert_eq!(Piece::new(PieceType::O, rotation, 4, 0).cells(), base);
        }
    }

    #[test]
    fn t_piece_rotates_through_four_states() {
        let states: Vec<Vec<(i32, i32)>> = (0..4)
            .map(|rotation| sorted_cells(Piece::new(PieceType::T, rotation, 3, 0)))
            .collect();
        for window in states.windows(2) {
            assert_ne!(window[0], window[1]);
        }
        // Four rotations return to the start.
        assert_eq!(states[0], sorted_cells(Piece::new(PieceType::T, 4, 3, 0)));
    }

    #[test]
    fn every_piece_fours_cells() {
        for kind in PieceType::ALL {
            for rotation in 0..4 {
                assert_eq!(kind.cells(rotation).len(), 4);
            }
        }
    }

    #[test]
    fn kicks_move_piece_up_when_rooting_against_floor() {
        // T at the bottom row, rotation 1 needs a row below the field: kick up.
        let table = kicks(PieceType::T, 0, 1);
        assert!(table.contains(&(0, -1)));
        assert_eq!(kicks(PieceType::I, 0, 1).len(), 6);
    }
}
