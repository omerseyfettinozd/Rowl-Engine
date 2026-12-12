//! D8: frame sprite konumları slice-frame sözleşmesine uymalı
//! (`Sprite::x` yatay merkez, `Sprite::y_bottom` alt kenar; 1 = ekranın altı).
//! Başlangıç sahnesi: Margot [330, 300] + [430, 780], Evelyn [1160, 300] +
//! [430, 780] → x ≈ 0.284 / 0.716, iki sprite da y_bottom = 1.0.

use slice_core::{Game, SliceGame};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

#[test]
fn frame_sprites_sit_on_bottom_edge_at_expected_x() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../game");
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let save_dir =
        std::env::temp_dir().join(format!("rowl-slice-frame-sprites-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&save_dir);
    let game = SliceGame::from_dir(&fixture, &save_dir, None).expect("game load");

    let mut sprites: Vec<_> = game.frame().sprites.iter().collect();
    assert_eq!(sprites.len(), 2, "başlangıç sahnesinde iki karakter sprite'ı olmalı");
    sprites.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());

    for (i, sprite) in sprites.iter().enumerate() {
        assert!(
            (sprite.y_bottom - 1.0).abs() < 0.001,
            "sprite {i} y_bottom ≈ 1.0 olmalı, gelen {}",
            sprite.y_bottom
        );
    }
    assert!(
        (sprites[0].x - 0.28).abs() < 0.01,
        "ilk sprite x ≈ 0.28 olmalı, gelen {}",
        sprites[0].x
    );
    assert!(
        (sprites[1].x - 0.71).abs() < 0.01,
        "ikinci sprite x ≈ 0.71 olmalı, gelen {}",
        sprites[1].x
    );
    let _ = std::fs::remove_dir_all(&save_dir);
}
