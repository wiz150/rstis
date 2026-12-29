# rustris — arsitektur

Game Tetris native di Rust untuk Linux (Wayland/X11). Dua crate di satu Cargo
workspace, dipisah tegas antara aturan dan tampilan.

```
rustris/
├── Cargo.toml                  # workspace (members = crates/*)
└── crates/
    ├── tetris-core/            # logika murni, tanpa dependensi grafis
    │   ├── src/board.rs        # papan 10x20, can_place, lock, clear_lines
    │   ├── src/piece.rs        # 7 tetromino, rotasi kotak SRS, wall kick
    │   ├── src/game.rs         # state machine, skor, level, tick, DAS/ARR
    │   └── src/rng.rs          # randomizer 7-bag
    └── tetris-desktop/         # window, render, input (Tahap 2)
```

## Aturan main di `tetris-core`

Semua aturan permainan ada di core, bukan di kode tampilan:

- **Papan**: 10x20, `(0,0)` kiri-atas, `y` menurun ke bawah. `Board::can_place`
  menolak sel di luar batas atau yang sudah terisi.
- **Tetromino**: `I` memakai kotak 4x4, sisanya 3x3. Rotasi adalah rotasi
  matriks di dalam kotak (orientasi spawn sesuai SRS), dengan tabel wall kick
  dicoba berurutan. `I` punya offset kick dua kolom; piece lain satu tabel
  SRS-style (kick samping, lalu kick atas). `O` tidak bergeser saat rotasi.
- **7-bag**: tujuh piece diacak, satu per satu ditarik, lalu dikosongkan lagi.
  `Randomizer::with_seed` membuat run yang dapat direproduksi.
- **Lock delay**: piece yang tidak bisa turun punya 500 ms; gerak/rotasi
  berhasil me-reset timer. Setelah habis, piece terkunci, baris penuh dihapus,
  lalu piece baru spawn.
- **Skor**: single 100, double 300, triple 500, tetris 800, semua dikalikan
  level saat baris dihapus. Soft drop +1 per sel, hard drop +2 per sel.
- **Level**: naik tiap 10 baris. Gravitasi memakai tabel per level (800 ms di
  level 1 hingga 50 ms di level 16+), bukan frame-per-frame.
- **DAS/ARR**: di core, bukan di loop. `Action::Left/Right` memulai satu langkah
  dan menaruh durasi DAS 150 ms; setelah itu langkah berulang tiap 40 ms
  (ARR) di dalam `tick`. `tick(dt)` memakai milidetik dari
  `std::time::Instant` di desktop, sehingga kecepatan tidak bergantung FPS.
- **Game over**: saat piece baru tidak bisa spawn, state jadi `GameOver`.
- **Spawn** di baris atas (`y = 0`), tanpa baris tersembunyi di atas papan.
- **Hold**: satu slot, sekali per piece (`hold_used` di-reset saat spawn).

`tick` mendekati kumulasi waktu: dt dibatasi 1000 ms dan langkah dibatasi
128 per tick agar stall jaringan/debug tidak menggantungkan permainan, tapi
total gerak per detik tetap sama untuk dt normal.

## Keputusan teknis

- **Rand** untuk RNG (`StdRng` dari seed, `SliceRandom` untuk mengacak bag).
  Core bisa diuji deterministik tanpa randomness sistem.
- **Tanpa serde di core** (opsional menurut PRD): state disimpan/dimuat di
  layer desktop saat dibutuhkan. Ini menjaga core mungil dan bebas dependensi
  serialization.
- **Tanpa grafis di core**: `cargo tree -p tetris-core` hanya menampilkan
  `rand` dan turunannya. Kalau ada yang menambahkan winit/wgpu/pix-engine ke
  core, arsitektur rusak.
- **Desktop**: `winit` 0.30 (window/input/event loop) + `softbuffer` 0.3.4
  (buffer software, tanpa GPU/OpenGL). softbuffer 0.3.4 memakai
  raw-window-handle 0.5 sedangkan winit 0.30 memakai 0.6, jadi `main.rs`
  mengonversi raw handle di batas (`to5_display`/`to5_window`, pakai
  `empty()` + field). Render tidak boleh menentukan aturan main.

## Testing

- Unit test di tiap modul: rotasi & kick, kolisi, clear baris (1–4), skor,
  level, lock delay, DAS/ARR, frame-rate independence, hold, pause, game over,
  7-bag.
- `cargo test -p tetris-core` menjalankan semuanya headless (tanpa window).
- Cakupan diukur dengan `cargo-llvm-cov` bila tersedia; jika tidak, estimasi
  manual dilaporkan di hasil tahap.

## Keterbatasan yang diketahui

- Tabel wall kick bukan matriks 5-posisi penuh per sudut untuk JLSTZ; cukup
  satu tabel berurutan yang sudah memenuhi kasus dinding dan lantai (sudah
  ditest). Bila ingin parity SRS penuh, ganti `piece::kicks` dengan tabel
  per (from, to) dan tambah test untuk tiap sudut.
- Next preview menampilkan 3 piece (batas bawah PRD adalah 1).
- Font HUD adalah bitmap 3x5 di dalam `render.rs` (digit, A-Z, spasi, `- : / .`)
  supaya tidak butuh font file/asset; karakter lain tidak digambar.
- Window default 900x640; resize di-handle (surface ikut ukuran) dan tanpa
  audio. Rendering software 900x640 @60 FPS memakai ~44% satu core di release
  (penerimaan software renderer, bukan batas PRD).
- High score hanya ditulis saat game over dengan skor lebih tinggi; error
  I/O dilaporkan ke stderr tanpa menghentikan game.

## Tahap 2 — desktop (winit + softbuffer)

- `main.rs`: winit `ApplicationHandler` (`resumed` bikin window/context/surface,
  `window_event` untuk input/resize, `about_to_wait` satu frame: `update(dt)`
  dari `Instant` (cap 0.25s) → `render::draw` → `buffer.present()` →
  `WaitUntil` 16 ms). Loop frame-rate independent dan tidak busy-spin.
- `app.rs`: memegang `Game`, high score, dan set tombol yang sedang ditekan.
  Auto-repeat OS dibatasi dengan set `held` (satu aksi per tekanan awal);
  DAS/ARR tetap di core. Saat `GameOver` dengan skor baru, simpan high score.
- `input.rs`: peta `Key` → `Action` (←/A, →/D, ↑/X, Z, ↓/S, Space, C, P/Esc,
  R); tombol panah dan huruf peta ke aksi yang sama.
- `render.rs`: papan 10x20 (sel 26 px), piece aktif + ghost (posisi drop),
  panel HOLD/NEXT (3 preview), SCORE/HIGH/LEVEL/LINES, daftar kontrol, overlay
  PAUSED/GAME OVER. Tidak ada aturan main di sini.
- `highscore.rs` (modul tambahan): baca/tulis `$XDG_CONFIG_HOME/rustris/
  highscore.toml` (fallback `~/.config/rustris/`), bentuk `score = <u32>` dengan
  serde + toml; file tidak ada/file rusak dianggap skor 0.
- Verifikasi: `cargo build --release` → binary ~5,8 MB (< 20 MB), RSS ~10 MB
  (< 150 MB); clippy dan fmt bersih; 36 test (29 core + 7 desktop) lulus,
  termasuk test regresi ghost drop. GUI diuji di X11 (`DISPLAY=:0`): frame
  berubah (animasi), pause/restart mengubah layar. Wayland belum diverifikasi.
- High score disimpan di `$XDG_CONFIG_HOME/rustris/highscore.toml` oleh layer
  desktop (Tahap 2).