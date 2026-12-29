//! Draws the board, falling piece, ghost, next/hold previews and HUD into a
//! software framebuffer. No GPU/UI crate: pixels are written directly and
//! presented by softbuffer, so the desktop crate stays dependency-light.

use tetris_core::{Board, Game, GameState, Piece, PieceType, HEIGHT, WIDTH};

const CELL: i32 = 26;
const BOARD_X: i32 = 40;
const BOARD_Y: i32 = 40;
const PANEL_X: i32 = 336;
const PANEL_W: i32 = 150;

/// Draws one frame into a row-major `0x00RRGGBB` buffer.
pub fn draw(buf: &mut [u32], width: u32, height: u32, game: &Game, high_score: u32) {
    fill_rect(
        buf,
        width,
        height,
        0,
        0,
        width as i32,
        height as i32,
        rgb(16, 16, 22),
    );
    draw_board(buf, width, height, game.board());

    if let Some(piece) = game.current() {
        if game.state() != GameState::GameOver {
            draw_piece(buf, width, height, game.board(), piece);
        }
    }

    draw_sidebar(buf, width, height, game, high_score);

    match game.state() {
        GameState::Paused => overlay(buf, width, height, "PAUSED", "P / ESC TO RESUME"),
        GameState::GameOver => overlay(
            buf,
            width,
            height,
            "GAME OVER",
            &format!("FINAL SCORE: {}", game.score()),
        ),
        GameState::Playing => {}
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(buf: &mut [u32], width: u32, height: u32, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(width as i32);
    let y1 = (y + h).min(height as i32);
    for yy in y0..y1 {
        let row = yy as usize * width as usize;
        for xx in x0..x1 {
            buf[row + xx as usize] = color;
        }
    }
}

fn draw_board(buf: &mut [u32], width: u32, height: u32, board: &Board) {
    fill_rect(
        buf,
        width,
        height,
        BOARD_X - 10,
        BOARD_Y - 10,
        WIDTH as i32 * CELL + 20,
        HEIGHT as i32 * CELL + 20,
        rgb(24, 24, 32),
    );

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            if let Some(kind) = board.at(x as i32, y as i32) {
                fill_rect(
                    buf,
                    width,
                    height,
                    BOARD_X + x as i32 * CELL + 1,
                    BOARD_Y + y as i32 * CELL + 1,
                    CELL - 2,
                    CELL - 2,
                    piece_color(kind),
                );
            }
        }
    }
}

/// Rows a piece can fall before it lands; always bounded by the board height.
fn ghost_drop(board: &Board, piece: &Piece) -> i32 {
    let mut drop = 0i32;
    while board.can_place(&piece.shifted(0, drop + 1)) {
        drop += 1;
    }
    drop
}

fn draw_piece(buf: &mut [u32], width: u32, height: u32, board: &Board, piece: &Piece) {
    let drop = ghost_drop(board, piece);
    if drop > 0 {
        let ghost = piece.shifted(0, drop);
        for (x, y) in ghost.cells() {
            fill_rect(
                buf,
                width,
                height,
                BOARD_X + x * CELL + 2,
                BOARD_Y + y * CELL + 2,
                CELL - 4,
                CELL - 4,
                rgb(34, 34, 44),
            );
        }
    }

    for (x, y) in piece.cells() {
        fill_rect(
            buf,
            width,
            height,
            BOARD_X + x * CELL + 1,
            BOARD_Y + y * CELL + 1,
            CELL - 2,
            CELL - 2,
            piece_color(piece.kind),
        );
    }
}

fn piece_color(kind: PieceType) -> u32 {
    match kind {
        PieceType::I => rgb(80, 220, 240),
        PieceType::O => rgb(240, 210, 80),
        PieceType::T => rgb(180, 110, 240),
        PieceType::S => rgb(110, 220, 120),
        PieceType::Z => rgb(240, 110, 110),
        PieceType::J => rgb(110, 150, 240),
        PieceType::L => rgb(240, 160, 90),
    }
}

fn draw_sidebar(buf: &mut [u32], width: u32, height: u32, game: &Game, high_score: u32) {
    fill_rect(
        buf,
        width,
        height,
        PANEL_X,
        40,
        PANEL_W,
        130,
        rgb(24, 24, 32),
    );
    text(
        buf,
        width,
        height,
        PANEL_X + 12,
        52,
        2,
        rgb(235, 235, 245),
        "HOLD",
    );
    if let Some(kind) = game.hold() {
        draw_mini(buf, width, height, kind, PANEL_X + PANEL_W / 2, 118, 14);
    }

    fill_rect(
        buf,
        width,
        height,
        PANEL_X,
        190,
        PANEL_W,
        250,
        rgb(24, 24, 32),
    );
    text(
        buf,
        width,
        height,
        PANEL_X + 12,
        202,
        2,
        rgb(235, 235, 245),
        "NEXT",
    );
    for (index, kind) in game.next_kinds().iter().take(3).enumerate() {
        draw_mini(
            buf,
            width,
            height,
            *kind,
            PANEL_X + PANEL_W / 2,
            262 + index as i32 * 64,
            14,
        );
    }

    let x = PANEL_X + 190;
    text(buf, width, height, x, 52, 2, rgb(235, 235, 245), "SCORE");
    text(
        buf,
        width,
        height,
        x,
        82,
        3,
        rgb(255, 255, 255),
        &game.score().to_string(),
    );
    text(buf, width, height, x, 128, 2, rgb(235, 235, 245), "HIGH");
    text(
        buf,
        width,
        height,
        x,
        152,
        2,
        rgb(255, 255, 255),
        &high_score.to_string(),
    );
    text(buf, width, height, x, 198, 2, rgb(235, 235, 245), "LEVEL");
    text(
        buf,
        width,
        height,
        x,
        222,
        2,
        rgb(255, 255, 255),
        &game.level().to_string(),
    );
    text(buf, width, height, x, 268, 2, rgb(235, 235, 245), "LINES");
    text(
        buf,
        width,
        height,
        x,
        292,
        2,
        rgb(255, 255, 255),
        &game.lines().to_string(),
    );

    let controls = [
        "LEFT/A   RIGHT/D  MOVE (DAS/ARR)",
        "UP/X     ROTATE CW",
        "Z        ROTATE CCW",
        "DOWN/S   SOFT DROP",
        "SPACE    HARD DROP",
        "C        HOLD",
        "P / ESC  PAUSE",
        "R        RESTART",
    ];
    for (index, line) in controls.iter().enumerate() {
        text(
            buf,
            width,
            height,
            x,
            470 + index as i32 * 22,
            1,
            rgb(200, 200, 215),
            line,
        );
    }
}

fn draw_mini(
    buf: &mut [u32],
    width: u32,
    height: u32,
    kind: PieceType,
    center_x: i32,
    center_y: i32,
    cell: i32,
) {
    let cells = kind.cells(0);
    let min_x = cells.iter().map(|&(x, _)| x).min().unwrap_or(0) as i32;
    let min_y = cells.iter().map(|&(_, y)| y).min().unwrap_or(0) as i32;
    let max_x = cells.iter().map(|&(x, _)| x).max().unwrap_or(0) as i32;
    let max_y = cells.iter().map(|&(_, y)| y).max().unwrap_or(0) as i32;

    let left = center_x - ((max_x - min_x + 1) * cell) / 2 - min_x * cell;
    let top = center_y - ((max_y - min_y + 1) * cell) / 2 - min_y * cell;

    for (x, y) in cells {
        fill_rect(
            buf,
            width,
            height,
            left + (x as i32 - min_x) * cell,
            top + (y as i32 - min_y) * cell,
            cell,
            cell,
            piece_color(kind),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn text(
    buf: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    scale: i32,
    color: u32,
    value: &str,
) {
    let mut cursor = x;
    for ch in value.chars() {
        if let Some(rows) = glyph(ch) {
            for (row, bits) in rows.iter().enumerate() {
                for col in 0..3 {
                    if bits & (1 << (2 - col)) != 0 {
                        fill_rect(
                            buf,
                            width,
                            height,
                            cursor + col * scale,
                            y + row as i32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
        }
        cursor += 4 * scale;
    }
}

fn overlay(buf: &mut [u32], width: u32, height: u32, title: &str, subtitle: &str) {
    fill_rect(
        buf,
        width,
        height,
        0,
        0,
        width as i32,
        height as i32,
        rgb(8, 8, 12),
    );
    text(buf, width, height, 330, 250, 5, rgb(255, 255, 255), title);
    text(
        buf,
        width,
        height,
        330,
        340,
        2,
        rgb(220, 220, 235),
        subtitle,
    );
}

/// 3x5 bitmap font for digits, uppercase letters and a few punctuation marks.
fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b111, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b111, 0b100, 0b101, 0b101, 0b111],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b111],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b111, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b111, 0b100, 0b111, 0b001, 0b111],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        ' ' => [0b000, 0b000, 0b000, 0b000, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ghost_drop_stops_at_board_floor() {
        let game = Game::new(7);
        let piece = game.current().expect("current piece");
        let drop = ghost_drop(game.board(), piece);
        assert!(
            drop <= HEIGHT as i32,
            "ghost drop must stay inside the board"
        );
        assert!(game.board().can_place(&piece.shifted(0, drop)));
        assert!(!game.board().can_place(&piece.shifted(0, drop + 1)));
    }
}
