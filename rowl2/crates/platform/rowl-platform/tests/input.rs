//! What fingers, mouse and keys mean. Several fingers never do two things at once.
#![deny(unsafe_code)]

use std::time::Duration;

use rowl_platform::input::{Button, Gesture, Gestures, Pointer, PointerKind, Raw, Settings};

const MOUSE: Pointer = Pointer {
    id: 0,
    kind: PointerKind::Mouse,
};

fn finger(id: u64) -> Pointer {
    Pointer {
        id,
        kind: PointerKind::Touch,
    }
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Feeds events with their times and returns everything they meant.
fn play(gestures: &mut Gestures, events: &[(u64, Raw)]) -> Vec<Gesture> {
    let mut out = Vec::new();
    for (time, raw) in events {
        gestures.feed(ms(*time), *raw, &mut out);
    }
    out
}

fn fresh(events: &[(u64, Raw)]) -> Vec<Gesture> {
    play(&mut Gestures::new(Settings::default()), events)
}

fn down(pointer: Pointer, x: f32, y: f32) -> Raw {
    Raw::Down {
        pointer,
        button: Button::Main,
        at: [x, y],
    }
}

fn moved(pointer: Pointer, x: f32, y: f32) -> Raw {
    Raw::Move {
        pointer,
        at: [x, y],
    }
}

fn up(pointer: Pointer, x: f32, y: f32) -> Raw {
    Raw::Up {
        pointer,
        button: Button::Main,
        at: [x, y],
    }
}

fn tap(pointer: Pointer, x: f32, y: f32) -> Gesture {
    Gesture::Tap {
        kind: pointer.kind,
        button: Button::Main,
        at: [x, y],
    }
}

#[test]
fn a_short_touch_is_a_tap_where_it_began() {
    let one = finger(1);
    // Within the slop a finger may shake; the place is where it went down.
    let events = [
        (0, down(one, 10.0, 10.0)),
        (50, moved(one, 14.0, 10.0)),
        (90, up(one, 14.0, 12.0)),
    ];
    assert_eq!(fresh(&events), [tap(one, 10.0, 10.0)]);
    // Every tap of a quick series counts: nobody waits for a double tap.
    let events = [
        (0, down(one, 1.0, 1.0)),
        (30, up(one, 1.0, 1.0)),
        (60, down(finger(2), 2.0, 2.0)),
        (90, up(finger(2), 2.0, 2.0)),
    ];
    assert_eq!(fresh(&events), [tap(one, 1.0, 1.0), tap(one, 2.0, 2.0)]);
}

#[test]
fn the_mouse_hovers_and_has_buttons() {
    let right = Button::Second;
    let events = [
        (0, moved(MOUSE, 5.0, 5.0)),
        (
            1,
            Raw::Down {
                pointer: MOUSE,
                button: right,
                at: [5.0, 5.0],
            },
        ),
        (
            2,
            Raw::Up {
                pointer: MOUSE,
                button: right,
                at: [5.0, 5.0],
            },
        ),
        (
            3,
            Raw::Wheel {
                at: [5.0, 5.0],
                lines: [0.0, -1.0],
            },
        ),
    ];
    let expected = [
        Gesture::Hover { at: [5.0, 5.0] },
        Gesture::Tap {
            kind: PointerKind::Mouse,
            button: right,
            at: [5.0, 5.0],
        },
        Gesture::Scroll {
            at: [5.0, 5.0],
            lines: [0.0, -1.0],
        },
    ];
    assert_eq!(fresh(&events), expected);
    // Fingers do not hover.
    assert_eq!(fresh(&[(0, moved(finger(1), 5.0, 5.0))]), []);
    // A second button during a press is not a press of its own.
    let events = [
        (0, down(MOUSE, 5.0, 5.0)),
        (
            1,
            Raw::Down {
                pointer: MOUSE,
                button: right,
                at: [5.0, 5.0],
            },
        ),
        (
            2,
            Raw::Up {
                pointer: MOUSE,
                button: right,
                at: [5.0, 5.0],
            },
        ),
        (3, up(MOUSE, 5.0, 5.0)),
    ];
    assert_eq!(fresh(&events), [tap(MOUSE, 5.0, 5.0)]);
}

#[test]
fn a_long_touch_is_a_hold_even_without_events() {
    let one = finger(1);
    let mut gestures = Gestures::new(Settings::default());
    let mut out = Vec::new();
    gestures.feed(ms(100), down(one, 3.0, 4.0), &mut out);
    gestures.tick(ms(599), &mut out);
    assert_eq!(out, []);
    gestures.tick(ms(600), &mut out);
    gestures.tick(ms(900), &mut out);
    let start = Gesture::HoldStart {
        kind: PointerKind::Touch,
        at: [3.0, 4.0],
    };
    assert_eq!(out, [start], "once");
    // Letting go ends it and is no tap; moving during it is no drag.
    gestures.feed(ms(950), moved(one, 90.0, 4.0), &mut out);
    gestures.feed(ms(1000), up(one, 90.0, 4.0), &mut out);
    assert_eq!(out, [start, Gesture::HoldEnd]);
    // A late frame: the release itself shows that it was long.
    let late = [(0, down(one, 3.0, 4.0)), (700, up(one, 3.0, 4.0))];
    assert_eq!(fresh(&late), [start, Gesture::HoldEnd]);
    // A mouse does not hold: a slow click is a click, and one can wait before dragging.
    let slow = [(0, down(MOUSE, 3.0, 4.0)), (700, up(MOUSE, 3.0, 4.0))];
    assert_eq!(fresh(&slow), [tap(MOUSE, 3.0, 4.0)]);
    let drag = [(0, down(MOUSE, 0.0, 0.0)), (700, moved(MOUSE, 50.0, 0.0))];
    assert!(matches!(
        fresh(&drag)[..],
        [Gesture::DragStart { .. }, Gesture::Drag { .. }]
    ));
}

#[test]
fn a_drag_gives_every_step_and_a_speed() {
    let one = finger(1);
    let events = [
        (0, down(one, 0.0, 0.0)),
        (10, moved(one, 0.0, 5.0)),
        (20, moved(one, 0.0, 20.0)),
        (30, moved(one, 0.0, 30.0)),
        (40, up(one, 0.0, 40.0)),
    ];
    let expected = [
        Gesture::DragStart {
            kind: PointerKind::Touch,
            button: Button::Main,
            from: [0.0, 0.0],
        },
        // Nothing is lost: the first step has the whole way since the start.
        Gesture::Drag {
            at: [0.0, 20.0],
            delta: [0.0, 20.0],
        },
        Gesture::Drag {
            at: [0.0, 30.0],
            delta: [0.0, 10.0],
        },
        Gesture::Drag {
            at: [0.0, 40.0],
            delta: [0.0, 10.0],
        },
    ];
    let out = fresh(&events);
    assert_eq!(out[..4], expected);
    let [Gesture::DragEnd { velocity: [x, y] }] = out[4..] else {
        panic!("{out:?}")
    };
    // 40 units in 40 ms.
    assert!(x == 0.0 && (y - 1000.0).abs() < 1.0, "{x} {y}");
    // Stopping before letting go leaves no speed.
    let mut events = events.to_vec();
    events.pop();
    events.push((400, up(one, 0.0, 30.0)));
    assert_eq!(
        fresh(&events).last(),
        Some(&Gesture::DragEnd {
            velocity: [0.0, 0.0]
        })
    );
}

#[test]
fn two_fingers_pinch_and_nothing_else() {
    let (one, two, three) = (finger(1), finger(2), finger(3));
    let mut gestures = Gestures::new(Settings::default());
    let out = play(
        &mut gestures,
        &[
            (0, down(one, 0.0, 0.0)),
            (10, down(two, 100.0, 0.0)),
            (20, moved(two, 200.0, 0.0)),
            (30, down(three, 7.0, 7.0)),
            (35, moved(three, 50.0, 70.0)),
            (40, moved(one, 0.0, 0.0)),
            (50, up(two, 200.0, 0.0)),
            // The finger that stays does nothing, neither does the third.
            (60, moved(one, 0.0, 80.0)),
            (70, up(three, 50.0, 70.0)),
            (80, up(one, 0.0, 80.0)),
        ],
    );
    let expected = [
        Gesture::PinchStart {
            center: [50.0, 0.0],
        },
        Gesture::Pinch {
            center: [100.0, 0.0],
            delta: [50.0, 0.0],
            scale: 2.0,
        },
        Gesture::Pinch {
            center: [100.0, 0.0],
            delta: [0.0, 0.0],
            scale: 1.0,
        },
        Gesture::PinchEnd,
    ];
    assert_eq!(out, expected);
    // When all have left, a touch is a touch again.
    let again = play(
        &mut gestures,
        &[(90, down(one, 1.0, 1.0)), (99, up(one, 1.0, 1.0))],
    );
    assert_eq!(again, [tap(one, 1.0, 1.0)]);
}

#[test]
fn nothing_begins_until_every_finger_has_left() {
    let (one, two, three) = (finger(1), finger(2), finger(3));
    let begin = [
        (0, down(one, 10.0, 20.0)),
        (1, down(three, 30.0, 60.0)),
        (2, down(two, 0.0, 0.0)),
    ];
    // Any of the three may stay longest, whether the pinch was let go or taken away.
    for (first, stays) in [
        (one, [two, three]),
        (three, [two, one]),
        (one, [three, two]),
    ] {
        for end in [up(first, 10.0, 20.0), Raw::Cancel { pointer: first }] {
            let mut gestures = Gestures::new(Settings::default());
            let out = play(&mut gestures, &begin);
            assert_eq!(
                out,
                [Gesture::PinchStart {
                    center: [20.0, 40.0]
                }]
            );
            play(&mut gestures, &[(3, end)]);
            let [next, last] = stays;
            let out = play(
                &mut gestures,
                &[
                    (4, up(next, 1.0, 1.0)),
                    (5, down(finger(7), 5.0, 5.0)),
                    (6, up(finger(7), 5.0, 5.0)),
                    (7, down(next, 5.0, 5.0)),
                    (8, Raw::Cancel { pointer: next }),
                    (9, moved(last, 90.0, 90.0)),
                    (10, up(last, 90.0, 90.0)),
                ],
            );
            assert_eq!(out, []);
            let out = play(
                &mut gestures,
                &[(11, down(one, 1.0, 1.0)), (12, up(one, 1.0, 1.0))],
            );
            assert_eq!(out, [tap(one, 1.0, 1.0)]);
        }
    }
}

#[test]
fn extremes_stay_finite() {
    let (one, two) = (finger(1), finger(2));
    // The slop itself is still a tap.
    let edge = [
        (0, down(one, 0.0, 0.0)),
        (1, moved(one, 8.0, 0.0)),
        (2, up(one, 8.0, 0.0)),
    ];
    assert_eq!(fresh(&edge), [tap(one, 0.0, 0.0)]);
    // A drag without any time, and only the last moment of a long one.
    let at_once = [
        (0, down(one, 0.0, 0.0)),
        (0, moved(one, 50.0, 0.0)),
        (0, up(one, 50.0, 0.0)),
    ];
    assert_eq!(
        fresh(&at_once).last(),
        Some(&Gesture::DragEnd {
            velocity: [0.0, 0.0]
        })
    );
    let slower = [
        (0, down(one, 0.0, 0.0)),
        (100, moved(one, 500.0, 0.0)),
        (200, moved(one, 510.0, 0.0)),
        (300, up(one, 520.0, 0.0)),
    ];
    let out = fresh(&slower);
    let Some(Gesture::DragEnd { velocity: [x, _] }) = out.last() else {
        panic!("{out:?}")
    };
    assert!((x - 100.0).abs() < 1.0, "{x}");
    // Fingers that meet and part.
    let out = fresh(&[
        (0, down(one, 5.0, 5.0)),
        (1, down(two, 9.0, 5.0)),
        (2, moved(two, 5.0, 5.0)),
        (3, moved(two, 9.0, 5.0)),
    ]);
    let scales = out.iter().filter_map(|gesture| match gesture {
        Gesture::Pinch { scale, .. } => Some(*scale),
        _ => None,
    });
    assert_eq!(scales.collect::<Vec<_>>(), [1.0, 1.0]);
    // Places that are no numbers are ignored.
    let bad = [f32::NAN, 0.0];
    assert_eq!(
        fresh(&[(
            0,
            Raw::Wheel {
                at: bad,
                lines: [0.0; 2]
            }
        )]),
        []
    );
    assert_eq!(
        fresh(&[(
            0,
            Raw::Wheel {
                at: [0.0; 2],
                lines: bad
            }
        )]),
        []
    );
}

#[test]
fn a_second_finger_ends_what_the_first_did() {
    let (one, two) = (finger(1), finger(2));
    let out = fresh(&[
        (0, down(one, 0.0, 0.0)),
        (10, moved(one, 50.0, 0.0)),
        (20, down(two, 90.0, 0.0)),
    ]);
    assert_eq!(
        out[2..],
        [
            Gesture::DragCancel,
            Gesture::PinchStart {
                center: [70.0, 0.0]
            }
        ]
    );
    let mut gestures = Gestures::new(Settings::default());
    let mut out = Vec::new();
    gestures.feed(ms(0), down(one, 0.0, 0.0), &mut out);
    gestures.tick(ms(500), &mut out);
    out.clear();
    gestures.feed(ms(510), down(two, 9.0, 0.0), &mut out);
    assert_eq!(
        out,
        [Gesture::HoldEnd, Gesture::PinchStart { center: [4.5, 0.0] }]
    );
}

#[test]
fn what_the_system_takes_away_is_never_a_tap() {
    let one = finger(1);
    let cancel = Raw::Cancel { pointer: one };
    assert_eq!(
        fresh(&[
            (0, down(one, 1.0, 1.0)),
            (5, cancel),
            (9, up(one, 1.0, 1.0))
        ]),
        []
    );
    let drag = [(0, down(one, 0.0, 0.0)), (5, moved(one, 50.0, 0.0))];
    for end in [cancel, Raw::FocusLost] {
        let mut events = drag.to_vec();
        events.extend([(9, end), (12, up(one, 50.0, 0.0))]);
        assert_eq!(fresh(&events)[2..], [Gesture::DragCancel]);
    }
    let pinch = [
        (0, down(one, 0.0, 0.0)),
        (1, down(finger(2), 9.0, 0.0)),
        (2, Raw::FocusLost),
    ];
    assert_eq!(fresh(&pinch).last(), Some(&Gesture::PinchEnd));
}

#[test]
fn hands_do_not_disturb_mouse_and_pen() {
    let pen = Pointer {
        id: 9,
        kind: PointerKind::Pen,
    };
    let palm = finger(1);
    for tool in [MOUSE, pen] {
        let mut gestures = Gestures::new(Settings::default());
        let out = play(
            &mut gestures,
            &[
                (0, moved(tool, 1.0, 1.0)),
                (10, down(tool, 1.0, 1.0)),
                (20, down(palm, 60.0, 60.0)),
                (30, moved(palm, 90.0, 60.0)),
                (40, up(tool, 1.0, 1.0)),
                // The palm was there before, so it stays without a meaning until it leaves.
                (50, moved(palm, 60.0, 60.0)),
                (60, up(palm, 60.0, 60.0)),
                (70, down(palm, 6.0, 6.0)),
                (75, down(tool, 1.0, 1.0)),
                (77, up(tool, 1.0, 1.0)),
                (80, up(palm, 6.0, 6.0)),
            ],
        );
        let expected = [
            Gesture::Hover { at: [1.0, 1.0] },
            tap(tool, 1.0, 1.0),
            tap(palm, 6.0, 6.0),
        ];
        assert_eq!(out, expected);
    }
}

#[test]
fn nonsense_does_no_harm() {
    let one = finger(1);
    // Up without down, moves of strangers, a second down of the same finger, time going back.
    let out = fresh(&[
        (0, up(one, 1.0, 1.0)),
        (50, down(one, f32::NAN, 1.0)),
        (51, up(one, 1.0, 1.0)),
        (60, down(one, 1.0, 1.0)),
        (61, down(one, 2.0, 2.0)),
        (55, up(one, 2.0, 2.0)),
        (70, down(one, 5.0, 5.0)),
        (71, down(finger(2), 5.0, 5.0)),
        (72, moved(finger(2), 8.0, 5.0)),
    ]);
    // The lost release is a cancelled touch; the new one counts.
    assert_eq!(out[0], tap(one, 2.0, 2.0));
    for gesture in &out[1..] {
        if let Gesture::Pinch { scale, .. } = gesture {
            assert!(scale.is_finite() && *scale > 0.0);
        }
    }
}
