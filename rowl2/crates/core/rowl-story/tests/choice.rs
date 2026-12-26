//! A choice must never leave the player stuck.
#![deny(unsafe_code)]

use rowl_schema::IfFalse::{self, Hidden, Locked};
use rowl_story::{Late, Menu, OptionState, Shown, choice_menu};

fn option(passes: bool, if_false: Option<IfFalse>, always: bool) -> OptionState {
    OptionState {
        passes,
        if_false,
        always,
        late: Late::No,
    }
}

fn menu(shown: &[Shown], all_false: bool) -> Menu {
    Menu::Options {
        shown: shown.to_vec(),
        all_false,
    }
}

#[test]
fn failed_options_follow_the_author() {
    let options = [
        option(true, Some(Locked), false),
        option(false, None, true),
        option(false, Some(Hidden), false),
        option(false, Some(Locked), false),
    ];
    use Shown::{Hidden as H, Locked as L, Open as O};
    assert_eq!(
        choice_menu(&options, Hidden, true),
        menu(&[O, H, H, L], false)
    );
    assert_eq!(
        choice_menu(&options, Locked, true),
        menu(&[O, L, H, L], false)
    );
}

#[test]
fn there_is_a_way_on_when_nothing_passes() {
    use Shown::{Locked as L, Open as O};
    let no = option(false, None, false);
    let always = option(false, None, true);
    assert_eq!(
        choice_menu(&[no, always, always], Locked, true),
        menu(&[L, O, L], true)
    );
    assert_eq!(choice_menu(&[no, no], Locked, true), Menu::Continue);
    assert_eq!(choice_menu(&[no, no], Locked, false), menu(&[O, L], true));
    assert_eq!(choice_menu(&[], Hidden, false), Menu::Continue);
}

#[test]
fn being_too_slow_is_no_option_of_its_own() {
    use Shown::{Hidden as H, Late as T, Locked as L, Open as O};
    let own = |passes, late| OptionState {
        late,
        ..option(passes, Some(Locked), false)
    };
    let menu_of = |options: &[OptionState], has_exit| choice_menu(options, Hidden, has_exit);
    let options = [own(true, Late::Too), own(true, Late::Only)];
    assert_eq!(menu_of(&options, true), menu(&[O, T], false));
    // It has a condition of its own.
    let options = [own(true, Late::No), own(false, Late::Only)];
    assert_eq!(menu_of(&options, true), menu(&[O, H], false));
    // Nobody waits for time to run out in front of an empty menu.
    let options = [own(false, Late::No), own(true, Late::Only)];
    assert_eq!(menu_of(&options, true), menu(&[L, O], false));
    let options = [own(false, Late::Only), own(false, Late::No)];
    assert_eq!(menu_of(&options, true), Menu::Continue);
    assert_eq!(menu_of(&options, false), menu(&[O, L], true));
}
