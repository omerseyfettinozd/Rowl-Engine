//! Which graphics card draws.
//!
//! In a computer with two of them the monitor hangs on one. When the other one draws, some
//! systems show a black window (seen on Linux with Hyprland), and every picture is copied over.

/// Which graphics card the player wants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum GpuWish {
    /// The one the monitor hangs on.
    #[default]
    Screen,
    /// The one that saves power.
    LowPower,
    /// The fastest one.
    HighPower,
    /// The first one with this in its name.
    Named(String),
}

impl GpuWish {
    /// Reads `low`, `high`, a part of a name, or nothing at all.
    pub fn parse(text: &str) -> Self {
        match text.trim().to_lowercase().as_str() {
            "" | "auto" | "screen" => Self::Screen,
            "low" => Self::LowPower,
            "high" => Self::HighPower,
            name => Self::Named(name.to_owned()),
        }
    }
}

/// What tells a card from another. Drivers leave out what they do not know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Card {
    pub(crate) name: String,
    pub(crate) vendor: u32,
    pub(crate) device: u32,
    /// Where it is plugged in, as in `0000:01:00.0`.
    pub(crate) bus: String,
}

impl Card {
    fn is(&self, other: &Card) -> bool {
        if !self.bus.is_empty() && !other.bus.is_empty() {
            return self.bus.eq_ignore_ascii_case(&other.bus);
        }
        // The upper half may hold something of the driver.
        let number = |card: &Card| (card.vendor & 0xffff, card.device & 0xffff);
        self.vendor != 0 && self.device != 0 && number(self) == number(other)
    }
}

/// The card to take, by its place in `cards`; `None` leaves it to the system.
pub(crate) fn choose(cards: &[Card], with_monitor: &[Card], wish: &GpuWish) -> Option<usize> {
    let on_screen = || {
        cards
            .iter()
            .position(|card| with_monitor.iter().any(|other| card.is(other)))
    };
    match wish {
        GpuWish::Screen => on_screen(),
        GpuWish::LowPower | GpuWish::HighPower => None,
        // A name that fits nothing may come from settings of another computer.
        GpuWish::Named(name) => cards
            .iter()
            .position(|card| card.name.to_lowercase().contains(&name.to_lowercase()))
            .or_else(on_screen),
    }
}

/// The cards a monitor hangs on, as the Linux kernel tells them.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn with_monitor(drm: &std::path::Path) -> Vec<Card> {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let number = |text: String| {
        let digits = text.trim().trim_start_matches("0x");
        u32::from_str_radix(digits, 16).unwrap_or(0)
    };
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut connectors: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| read(path.join("status")).trim() == "connected")
        .collect();
    connectors.sort();
    let mut cards = Vec::new();
    for connector in connectors {
        // `card1-HDMI-A-1/device` is the card, and its `device` is the place it is plugged in.
        let Ok(place) = std::fs::canonicalize(connector.join("device/device")) else {
            continue;
        };
        let card = Card {
            name: String::new(),
            vendor: number(read(place.join("vendor"))),
            device: number(read(place.join("device"))),
            bus: place
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        if !cards.contains(&card) {
            cards.push(card);
        }
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, vendor: u32, device: u32, bus: &str) -> Card {
        Card {
            name: name.to_owned(),
            vendor,
            device,
            bus: bus.to_owned(),
        }
    }

    #[test]
    fn the_card_with_the_monitor_draws() {
        let cards = [
            card("Intel UHD", 0x8086, 0x9bc4, "0000:00:02.0"),
            card("NVIDIA GTX 1650", 0x10de, 0x1f95, "0000:01:00.0"),
            card("NVIDIA GTX 1650 GL", 0x10de, 0x1f95, ""),
        ];
        let on = |monitor: &[Card], wish| choose(&cards, monitor, &wish);
        let nvidia = [card("", 0x10de, 0x1f95, "0000:01:00.0")];
        assert_eq!(on(&nvidia, GpuWish::Screen), Some(1));
        // Two cards of one kind differ only in their place.
        let twin = [card("", 0x10de, 0x1f95, "0000:02:00.0")];
        assert_eq!(on(&twin, GpuWish::Screen), Some(2));
        assert_eq!(
            on(&[card("", 0x18086, 0x29bc4, "")], GpuWish::Screen),
            Some(0)
        );
        assert_eq!(on(&[card("", 0x8086, 1, "")], GpuWish::Screen), None);
        assert_eq!(on(&[], GpuWish::Screen), None);
        assert_eq!(on(&nvidia, GpuWish::HighPower), None);
        assert_eq!(on(&nvidia, GpuWish::LowPower), None);
        assert_eq!(on(&nvidia, GpuWish::parse(" intel ")), Some(0));
        assert_eq!(on(&nvidia, GpuWish::parse("radeon")), Some(1));
        // Cards nobody knows anything about are not the same.
        let blank = [Card::default()];
        assert_eq!(choose(&blank, &blank, &GpuWish::Screen), None);
        for half in [card("", 5, 0, ""), card("", 0, 5, "")] {
            let half = [half];
            assert_eq!(choose(&half, &half, &GpuWish::Screen), None);
        }
    }

    #[test]
    fn wishes_are_read() {
        for text in ["", " ", "auto", "Screen"] {
            assert_eq!(GpuWish::parse(text), GpuWish::Screen, "{text}");
        }
        assert_eq!(GpuWish::parse("LOW"), GpuWish::LowPower);
        assert_eq!(GpuWish::parse("high"), GpuWish::HighPower);
        assert_eq!(GpuWish::parse("Arc"), GpuWish::Named("arc".to_owned()));
    }

    #[cfg(unix)]
    #[test]
    fn the_kernel_tells_which_cards_have_a_monitor() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("rowl-drm-{}", std::process::id()));
        let drm = root.join("class");
        fs::create_dir_all(&drm).unwrap();
        for (card, bus, vendor, connectors) in [
            (
                "card0",
                "0000:00:02.0",
                "0x8086\n",
                [("eDP-1", "disconnected")].as_slice(),
            ),
            (
                "card1",
                "0000:01:00.0",
                "0x10de\n",
                &[("HDMI-A-1", "connected"), ("DP-1", "connected")],
            ),
        ] {
            let place = root.join("devices").join(bus);
            let card_place = place.join("drm").join(card);
            fs::create_dir_all(&card_place).unwrap();
            fs::write(place.join("vendor"), vendor).unwrap();
            fs::write(place.join("device"), "0x1f95\n").unwrap();
            std::os::unix::fs::symlink(&place, card_place.join("device")).unwrap();
            for (connector, status) in connectors {
                let connector = card_place.join(format!("{card}-{connector}"));
                fs::create_dir_all(&connector).unwrap();
                fs::write(connector.join("status"), format!("{status}\n")).unwrap();
                std::os::unix::fs::symlink(&card_place, connector.join("device")).unwrap();
                let link = drm.join(connector.file_name().unwrap());
                std::os::unix::fs::symlink(&connector, link).unwrap();
            }
        }
        let found = with_monitor(&drm);
        let nothing = with_monitor(&root.join("nothing"));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [card("", 0x10de, 0x1f95, "0000:01:00.0")]);
        assert!(nothing.is_empty());
    }
}
