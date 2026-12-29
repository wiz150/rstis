use tetris_core::{Action, Game, GameState};

fn play_to_end(seed: u64) -> (Game, usize) {
    let mut game = Game::new(seed);
    let mut iters = 0;
    let mut step = 0u32;
    while game.state() == GameState::Playing && iters < 3000 {
        if step.is_multiple_of(2) {
            for _ in 0..6 {
                game.apply(Action::Left);
            }
        } else {
            for _ in 0..6 {
                game.apply(Action::Right);
            }
        }
        if step.is_multiple_of(3) {
            game.apply(Action::RotateCW);
        }
        game.apply(Action::HardDrop);
        game.tick(0.05);
        iters += 1;
        step += 1;
    }
    (game, iters)
}

/// Smoke test: a full game with a naive bouncing strategy must terminate,
/// score points and never panic.
///
/// Line clearing and level progression are covered deterministically by the
/// unit tests (`single_clear_scores_100_times_level`,
/// `double_clear_scores_300_times_level`, `level_increases_every_ten_lines`),
/// so this test does not pretend a naive strategy clears lines.
#[test]
fn full_game_ends_and_scores() {
    let mut max_score = 0u32;

    for seed in 0..25 {
        let (game, iters) = play_to_end(seed);
        println!(
            "seed {seed}: state={:?} lines={} level={} score={} iters={iters}",
            game.state(),
            game.lines(),
            game.level(),
            game.score()
        );
        assert_eq!(game.state(), GameState::GameOver, "seed {seed} must end");
        assert!(game.score() > 0, "seed {seed} must score");
        max_score = max_score.max(game.score());
    }

    println!("25 seeds finished; max score={max_score}");
}
