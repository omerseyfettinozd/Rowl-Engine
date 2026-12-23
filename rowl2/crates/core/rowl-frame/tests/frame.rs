//! Places, transforms and the fit to a window.
#![deny(unsafe_code)]

use rowl_frame::{Quad, Rect, TextureId, Transform, Viewport, color};

fn near(a: [f32; 2], b: [f32; 2]) {
    let close = (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    assert!(close, "{a:?} is not {b:?}");
}

#[test]
fn transforms_run_in_the_order_they_are_written() {
    let turn = Transform::rotate(90.0);
    near(turn.apply([1.0, 0.0]), [0.0, 1.0]);
    let all = Transform::scale(2.0, 3.0)
        .then(turn)
        .then(Transform::translate(10.0, 20.0));
    // (1, 1) -> (2, 3) -> (-3, 2) -> (7, 22)
    near(all.apply([1.0, 1.0]), [7.0, 22.0]);
    let moved = Transform::translate(1.0, 2.0).then(Transform::scale(2.0, 3.0));
    near(moved.apply([0.0, 0.0]), [2.0, 6.0]);
    assert_eq!(all.then(Transform::IDENTITY), all);
    assert_eq!(Transform::default().then(all), all);
}

#[test]
fn a_rectangle_owns_its_left_and_upper_edge() {
    let rect = Rect::new(10.0, 20.0, 5.0, 5.0);
    for (point, inside) in [
        ([10.0, 20.0], true),
        ([14.9, 24.9], true),
        ([15.0, 22.0], false),
        ([12.0, 25.0], false),
        ([9.9, 22.0], false),
        ([12.0, 19.9], false),
    ] {
        assert_eq!(rect.contains(point), inside, "{point:?}");
    }
}

#[test]
fn the_picture_fits_into_every_window() {
    let picture = [1920.0, 1080.0];
    let fit = |w, h| Viewport::fit(picture, [w, h]).unwrap();
    assert_eq!(fit(960.0, 540.0).area, Rect::new(0.0, 0.0, 960.0, 540.0));
    // A phone held upright has bars above and below, a wide screen at the sides.
    assert_eq!(
        fit(1080.0, 2400.0).area,
        Rect::new(0.0, 896.0, 1080.0, 607.5)
    );
    let wide = fit(3440.0, 1080.0);
    assert_eq!(
        (wide.area, wide.scale),
        (Rect::new(760.0, 0.0, 1920.0, 1080.0), 1.0)
    );
    near(wide.to_picture([760.0, 0.0]), [0.0, 0.0]);
    near(wide.to_picture([0.0, 540.0]), [-760.0, 540.0]);
    near(fit(960.0, 540.0).to_picture([480.0, 270.0]), [960.0, 540.0]);
    for tiny in [1e-38, f32::MIN_POSITIVE, 1e-45] {
        assert_eq!(Viewport::fit([tiny; 2], [100.0; 2]), None);
        assert_eq!(Viewport::fit([f32::MAX; 2], [tiny; 2]), None);
    }
    for bad in [
        [0.0, 5.0],
        [5.0, 0.0],
        [f32::NAN, 5.0],
        [5.0, f32::INFINITY],
    ] {
        assert_eq!(Viewport::fit(picture, bad), None);
        assert_eq!(Viewport::fit(bad, picture), None);
    }
}

/// Two of them in one step come to the same as one after the other, whatever they do.
#[test]
fn joined_transforms_do_what_both_do() {
    let first = Transform([2.0, 3.0, 5.0, 7.0, 11.0, 13.0]);
    let next = Transform([0.5, 4.0, 6.0, 0.25, 9.0, 8.0]);
    near(first.apply([10.0, 100.0]), [531.0, 743.0]);
    for point in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [3.0, 4.0]] {
        near(
            first.then(next).apply(point),
            next.apply(first.apply(point)),
        );
    }
}

#[test]
fn points_below_the_upper_bar() {
    let tall = Viewport::fit([100.0, 100.0], [200.0, 400.0]).unwrap();
    near(tall.to_picture([50.0, 150.0]), [25.0, 25.0]);
}

#[test]
fn an_image_is_shown_whole_and_unchanged() {
    let rect = Rect::new(1.0, 2.0, 3.0, 4.0);
    let quad = Quad::image(rect, TextureId(5));
    assert_eq!((quad.rect, quad.texture), (rect, Some(TextureId(5))));
    assert_eq!((quad.uv, quad.color), (Rect::FULL, [1.0; 4]));
}

#[test]
fn colours_are_read() {
    assert_eq!(color("#ff0033"), Some([1.0, 0.0, 0.2, 1.0]));
    assert_eq!(color("#FF003300"), Some([1.0, 0.0, 0.2, 0.0]));
    for bad in [
        "",
        "#",
        "ff0033",
        "#ff00",
        "#ff00330",
        "#ff0033000",
        "#gg0000",
        "#ş0000",
    ] {
        assert_eq!(color(bad), None, "{bad}");
    }
}
