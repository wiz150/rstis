# rustris

Tetris native untuk Linux ditulis dalam Rust. Dua crate dalam satu workspace:

- `tetris-core` — aturan main murni (papan, rotasi + wall kick, 7-bag, skor,
  level, lock delay, DAS/ARR), tanpa dependensi grafis/window. Bisa diuji
  headless.
- `tetris-desktop` — window (winit 0.30 + softbuffer), input, rendering, dan
  penyimpanan high score. Hanya memanggil core.

## Kebutuhan

- Rust (edition 2021), mis. rustup dengan toolchain stable.
- Linux x86_64, Wayland atau X11.
- Tidak butuh OpenGL/GPU: rendering ditulis ke buffer software softbuffer,
  lalu di-preset ke window. Saat dijalankan butuh display X11 atau Wayland.
- Build `tetris-desktop` tidak butuh paket dev tambahan. (Implementasi awal
  memakai `pix-engine`/`piston_window`, tetapi dipakai winit + softbuffer
  agar build dan rendering stabil di mesin ini.)

## Build & jalankan

```sh
cargo build --release
./target/release/tetris-desktop
```

Atau langsung:

```sh
cargo run --release
```

Binary release di sekitar 5,6 MB (target: < 20 MB). Startup butuh di bawah
1 detik pada mesin biasa; diukur di mesin dengan display.

## Kontrol

| Kunci | Aksi |
| --- | --- |
| ← / A | move kiri (DAS 150 ms, lalu ARR 40 ms) |
| → / D | move kanan (DAS/ARR sama) |
| ↑ / X | rotasi clockwise |
| Z | rotasi counter-clockwise |
| ↓ / S | soft drop (+1 poin per sel) |
| Space | hard drop (+2 poin per sel) |
| C | hold piece (satu slot, sekali per piece) |
| P / Esc | pause / lanjutkan |
| R | restart |

High score tersimpan di `$XDG_CONFIG_HOME/rustris/highscore.toml`
(fallback `~/.config/rustris/highscore.toml`), format:

```toml
score = 12500
```

Dibaca saat startup; ditulis saat game over bila skor lebih tinggi.

## Uji & kualitas

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov -p tetris-core     # butuh rustup component add llvm-tools-preview
```

`tetris-core` saat ini 29 test (rotasi/kick, kolisi, clear 1–4 baris, skor,
level, lock delay, DAS/ARR, frame-rate independence, hold, pause, game over,
7-bag) dengan cakupan sekitar 93% baris. `cargo tree -p tetris-core` hanya
menampilkan `rand` dan turunannya.

## Struktur

```
rustris/
├── Cargo.toml                  # workspace, members = ["crates/*"]
├── docs/ARCHITECTURE.md        # pemisahan core/desktop, keputusan teknis
└── crates/
    ├── tetris-core/            # logika murni, tanpa dependensi grafis
    │   └── src/{lib,board,piece,game,rng}.rs
    └── tetris-desktop/         # window, input, render, high score
        └── src/{main,app,input,render,highscore}.rs
```

## Batasan yang diketahui

- Window tetap 900x640 (tanpa penanganan resize) dan tanpa audio.
- Font HUD bitmap 3x5: mendukung digit, A-Z, spasi, `- : / .`; karakter lain
  tidak digambar.
- Next preview menampilkan 3 piece (batas bawah PRD: 1).
- Uji manual X11/Wayland perlu dilakukan di mesin dengan desktop; environment
  build/sinyal tanpa display tidak bisa menjalankan GUI.