//! Curves, animations and shaking, as functions of time.
#![deny(unsafe_code)]

use rowl_anim::{Animation, Channel, Curve, Flash, Key, Pose, Repeat, Shake, Track};

fn near(found: f32, expected: f32) {
    assert!((found - expected).abs() < 1e-3, "{found} is not {expected}");
}

#[test]
fn curves_go_from_nothing_to_all() {
    let names = "linear ease_in ease_out ease_in_out smooth_step hold back elastic bounce";
    let named = names.split(' ').map(|name| Curve::read(name).unwrap());
    let own = Curve::read(" bezier(0.42, 0, 0.58, 1) ").unwrap();
    for curve in named.chain([own]) {
        for (time, expected) in [(-1.0, 0.0), (0.0, 0.0), (1.0, 1.0), (7.0, 1.0)] {
            assert_eq!(curve.at(time), expected, "{curve:?}");
        }
        assert_eq!(curve.at(f32::NAN), 0.0);
        // No jumps, except for the one that is made of nothing else.
        let steps = (0..=1000).map(|step| curve.at(step as f32 / 1000.0));
        let steps: Vec<_> = steps.collect();
        let most = steps.windows(2).map(|two| (two[1] - two[0]).abs());
        let most = most.fold(0.0, f32::max);
        assert_eq!(most > 0.05, curve == Curve::Hold, "{curve:?} jumps {most}");
    }
    // As the first engine has them.
    for (name, quarter, late) in [
        ("linear", 0.25, 0.75),
        ("ease_in", 0.0625, 0.5625),
        ("ease_out", 0.4375, 0.9375),
        ("ease_in_out", 0.0625, 0.9375),
        ("smooth_step", 0.15625, 0.84375),
        ("hold", 0.0, 0.0),
        // As browsers have it: `ease-in`.
        ("bezier(0.42, 0, 1, 1)", 0.0935, 0.6218),
        ("bezier(0, 0, 1, 1)", 0.25, 0.75),
    ] {
        let curve = Curve::read(name).unwrap();
        near(curve.at(0.25), quarter);
        near(curve.at(0.75), late);
    }
    let beyond = |name: &str| {
        let curve = Curve::read(name).unwrap();
        (0..100).any(|step| curve.at(step as f32 / 100.0) > 1.0)
    };
    assert!(beyond("back") && beyond("elastic") && !beyond("bounce"));
    for bad in [
        "",
        "Linear",
        "bezier",
        "bezier()",
        "bezier(0,0,1)",
        "bezier(0,0,1,1,1)",
        "bezier(2,0,1,1)",
        "bezier(0,0,-1,1)",
        "bezier(0,NaN,1,1)",
    ] {
        assert_eq!(Curve::read(bad), None, "{bad}");
    }
}

fn track(channel: Channel, keys: &[(f32, f32, Curve)]) -> Track {
    let keys = keys.iter();
    Track {
        channel,
        keys: keys
            .map(|(at, value, curve)| Key {
                at: *at,
                value: *value,
                curve: *curve,
            })
            .collect(),
    }
}

fn breath() -> Animation {
    let straight = Curve::Linear;
    Animation {
        delay: 1.0,
        speed: 2.0,
        repeat: Repeat::Once,
        tracks: vec![
            track(
                Channel::Y,
                &[
                    (0.0, 0.0, straight),
                    (2.0, -8.0, Curve::EaseIn),
                    (4.0, 0.0, straight),
                ],
            ),
            track(
                Channel::Scale,
                &[(1.0, 1.0, straight), (3.0, 3.0, straight)],
            ),
        ],
    }
}

#[test]
fn animations_go_through_their_keys() {
    let once = breath();
    // Seconds are twice as long inside, and the first one is the delay.
    for (time, y, scale) in [
        (0.0, 0.0, 1.0),
        (1.0, 0.0, 1.0),
        (1.5, -2.0, 1.0),
        (2.0, -8.0, 2.0),
        (2.5, -4.0, 3.0),
        (3.0, 0.0, 3.0),
        (99.0, 0.0, 3.0),
    ] {
        let pose = once.at(time);
        near(pose.shift[1], y);
        near(pose.scale, scale);
        assert_eq!(
            (pose.shift[0], pose.rotation, pose.opacity),
            (0.0, 0.0, 1.0)
        );
    }
    assert!(!once.is_over(2.9) && once.is_over(3.0) && !once.is_endless());
    assert_eq!(once.rest(), once.at(3.0));

    let again = Animation {
        repeat: Repeat::Again,
        ..breath()
    };
    near(again.at(4.0).shift[1], -8.0);
    near(again.at(4.0).scale, 2.0);
    let back = Animation {
        repeat: Repeat::BackAndForth,
        ..breath()
    };
    near(back.at(3.5).scale, 3.0);
    near(back.at(4.0).scale, 2.0);
    near(back.at(5.0).scale, 1.0);
    for endless in [again, back] {
        assert!(endless.is_endless() && !endless.is_over(1e6));
        assert_eq!(endless.rest(), Pose::default());
    }
}

#[test]
fn an_animation_without_time_stands_still() {
    let single = [track(Channel::Opacity, &[(0.0, 5.0, Curve::Linear)])];
    for (speed, tracks, opacity) in [
        (1.0, vec![], 1.0),
        (1.0, vec![track(Channel::X, &[])], 1.0),
        (1.0, single.to_vec(), 1.0),
        (0.0, breath().tracks, 1.0),
    ] {
        for repeat in [Repeat::Once, Repeat::Again, Repeat::BackAndForth] {
            let still = Animation {
                speed,
                repeat,
                tracks: tracks.clone(),
                ..Animation::default()
            };
            assert!(still.is_over(0.0) && !still.is_endless());
            assert_eq!(still.at(3.0).opacity, opacity);
            assert_eq!(still.at(3.0), still.at(0.0));
        }
    }
    // However fast it is, it is somewhere on its way, and it ends at its end.
    let fast = |repeat| Animation {
        speed: f32::MAX,
        delay: 100.0,
        repeat,
        ..breath()
    };
    near(fast(Repeat::Once).rest().scale, 3.0);
    for repeat in [Repeat::Again, Repeat::BackAndForth] {
        assert!((1.0..=3.0).contains(&fast(repeat).at(1e6).scale));
    }
    // Two keys at one moment are a jump.
    let straight = Curve::Linear;
    let keys = [
        (0.0, 0.0, straight),
        (1.0, 1.0, straight),
        (1.0, 9.0, straight),
        (2.0, 9.0, straight),
    ];
    let jump = Animation {
        speed: 1.0,
        tracks: vec![track(Channel::Rotation, &keys)],
        ..Animation::default()
    };
    near(jump.at(0.999).rotation, 0.999);
    near(jump.at(1.0).rotation, 9.0);
}

#[test]
fn shaking_calms_down() {
    let shake = Shake {
        intensity: 10.0,
        duration: 2.0,
        frequency: 25.0,
        damping: 2.0,
        direction: [1.0, 0.5],
        beats: false,
    };
    // The first engine: intensity * left^damping * sin(2 pi t f), and cos(1.5 pi t f) downwards.
    let [x, y] = shake.at(0.51);
    let (left, turns) = (0.745_f32, 0.51 * 25.0);
    near(
        x,
        10.0 * left * left * (turns * std::f32::consts::TAU).sin(),
    );
    near(
        y,
        5.0 * left * left * (turns * 1.5 * std::f32::consts::PI).cos(),
    );
    let most = |from: usize| {
        let times = (from..from + 100).map(|step| shake.at(step as f32 / 100.0)[0].abs());
        times.fold(0.0, f32::max)
    };
    assert!(most(0) > 8.0 && most(100) < 3.0);
    for time in [-0.1, 2.0, 9.0, f32::NAN] {
        assert_eq!(shake.at(time), [0.0; 2]);
    }
    let broken = Shake {
        intensity: f32::INFINITY,
        ..shake
    };
    assert_eq!(broken.at(0.1), [0.0; 2]);
    let quick = Shake {
        frequency: f32::MAX,
        ..shake
    };
    assert!(quick.at(0.9).iter().all(|far| far.is_finite()));
    let nowhere = Shake {
        direction: [f32::NAN, 1.0],
        ..shake
    };
    assert_eq!(nowhere.at(0.1), [0.0; 2]);
    let heart = Shake {
        frequency: 1.0,
        damping: 0.01,
        beats: true,
        ..shake
    };
    let y = |time| heart.at(time)[1];
    assert!(y(0.11) > 4.9 && y(0.25) == 0.0 && y(0.38) > 3.0 && y(0.7) == 0.0 && y(1.11) > 4.9);
}

#[test]
fn a_flash_fades() {
    let flash = Flash {
        color: [1.0; 4],
        duration: 2.0,
        intensity: 0.8,
    };
    near(flash.at(0.0), 0.8);
    near(flash.at(1.0), 0.2);
    assert_eq!([flash.at(2.0), flash.at(-1.0)], [0.0; 2]);
}
