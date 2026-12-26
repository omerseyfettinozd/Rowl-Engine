use std::time::Duration;

use rowl_platform::reader::Told;
use rowl_platform::window::{Next, Window, WindowApp, WindowInput};
use rowl_stage::Player;

use crate::Report;

/// A game whose report knows whether somebody can see it.
pub struct Watched {
    player: Player,
    report: Option<Report>,
    /// Whether the window went away before.
    rested: bool,
}

impl Watched {
    /// Watches this one.
    pub fn new(player: Player, report: Option<Report>) -> Self {
        Self {
            player,
            report,
            rested: false,
        }
    }

    fn rest(&mut self, on: bool) {
        if self.rested != on
            && let Some(report) = &self.report
        {
            report.rest(on);
        }
        self.rested = on;
    }
}

impl WindowApp for Watched {
    fn opened(&mut self, window: &Window) {
        self.rest(false);
        WindowApp::opened(&mut self.player, window);
    }

    fn closed(&mut self) {
        WindowApp::closed(&mut self.player);
        // Only after everything that could still go wrong. On a computer nobody ends a program
        // just because it has no window.
        if cfg!(any(target_os = "android", target_os = "ios")) {
            self.rest(true);
        }
    }

    fn input(&mut self, window: &Window, now: Duration, input: WindowInput) {
        WindowApp::input(&mut self.player, window, now, input);
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        let next = WindowApp::update(&mut self.player, window, now);
        if next == Next::End
            && self.player.gave_up()
            && let Some(report) = &self.report
        {
            report.broke("nothing can be drawn any more");
        }
        next
    }

    fn draw(&mut self, window: &Window) {
        WindowApp::draw(&mut self.player, window);
    }

    fn told(&mut self, window: &Window) -> Told {
        WindowApp::told(&mut self.player, window)
    }
}
