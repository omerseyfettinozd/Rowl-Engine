//! Places, transforms and the fit to a window.
#![deny(unsafe_code)]

use rowl_frame::{Rect, Transform, Viewport};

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
        Rect::new(0.0, 896.25, 1080.0, 607.5)
    );
    let wide = fit(3440.0, 1080.0);
    assert_eq!(
        (wide.area, wide.scale),
        (Rect::new(760.0, 0.0, 1920.0, 1080.0), 1.0)
    );
    near(wide.to_picture([760.0, 0.0]), [0.0, 0.0]);
    near(wide.to_picture([0.0, 540.0]), [-760.0, 540.0]);
    near(fit(960.0, 540.0).to_picture([480.0, 270.0]), [960.0, 540.0]);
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
