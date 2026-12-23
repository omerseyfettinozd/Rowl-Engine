//! A choice must never leave the player stuck.
#![deny(unsafe_code)]

use rowl_schema::IfFalse::{self, Hidden, Locked};
use rowl_story::{Menu, OptionState, Shown, choice_menu};

fn option(passes: bool, if_false: Option<IfFalse>, always: bool) -> OptionState {
    OptionState {
        passes,
        if_false,
        always,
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
