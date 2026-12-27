/// What a sound is for. Each has a volume of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    /// Music.
    Music,
    /// Effects.
    Sound,
    /// Spoken lines, and the noise of letters.
    Voice,
    /// Rain, a crowd, the sea.
    Ambience,
    /// Clicks of buttons.
    Ui,
}

impl Channel {
    /// Every channel.
    pub const ALL: [Self; 5] = [
        Self::Music,
        Self::Sound,
        Self::Voice,
        Self::Ambience,
        Self::Ui,
    ];

    /// Its name in files and events.
    pub fn name(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Sound => "sound",
            Self::Voice => "voice",
            Self::Ambience => "ambience",
            Self::Ui => "ui",
        }
    }

    /// The channel of a name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|channel| channel.name() == name)
    }
}

/// Changes how something sounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// As it is.
    #[default]
    None,
    /// Only what a telephone lets through.
    Telephone,
    /// Dull, as below water.
    Underwater,
    /// With an echo.
    Cave,
}

impl Filter {
    /// The filter of a name, large or small letters alike; `None` for one that does not exist.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "" | "none" | "normal" => Self::None,
            "telephone" => Self::Telephone,
            // The longer names are those of the first engine.
            "underwater" | "underwaterlowpass" => Self::Underwater,
            "cave" | "cavereverb" => Self::Cave,
            _ => return None,
        })
    }
}

/// How one music follows another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Change {
    /// At once.
    #[default]
    Cut,
    /// The old one goes, then the new one comes; both together take so many seconds.
    Fade(f32),
    /// The new one comes while the old one goes, in so many seconds.
    Cross(f32),
}

/// How the music gives way while somebody speaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    /// How loud it is then, from 0 to 1; 1 leaves it as it is.
    pub to: f32,
    /// Seconds until it is that quiet.
    pub down: f32,
    /// Seconds until it is as before.
    pub up: f32,
}

impl Default for Duck {
    fn default() -> Self {
        Self {
            to: 0.5,
            down: 0.15,
            up: 0.5,
        }
    }
}

/// A music.
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    /// Its file, as the scenes name it.
    pub asset: String,
    /// Seconds from its beginning to start at.
    pub from: f64,
    /// How loud, from 0 to 1.
    pub gain: f32,
    /// Whether it begins again at its end.
    pub looped: bool,
    /// How it sounds.
    pub filter: Filter,
}

/// What plays in a bed of ambience.
#[derive(Clone, Debug, PartialEq)]
pub struct Bed {
    /// Its file, as the scenes name it.
    pub asset: String,
    /// How loud, from 0 to 1.
    pub gain: f32,
    /// How it sounds.
    pub filter: Filter,
}

/// A sound that is played once.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// Its file, as the scenes name it.
    pub asset: String,
    /// What it is for.
    pub channel: Channel,
    /// How loud, from 0 to 1.
    pub gain: f32,
    /// 2 is twice as fast and an octave higher.
    pub pitch: f32,
    /// Seconds until it begins.
    pub delay: f32,
    /// Seconds from the beginning of its file to start at.
    pub from: f64,
    /// The music goes down as long as it is heard.
    pub speaks: bool,
    /// Only one sound of each slot is heard: a new one takes the place of the old one.
    pub slot: Option<u32>,
}

/// What can be asked of the speakers.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Another music, or none.
    Music(Option<Music>, Change),
    /// The music that plays sounds different from now on.
    MusicSound {
        /// How loud, from 0 to 1.
        gain: f32,
        /// How it sounds.
        filter: Filter,
        /// Whether it begins again at its end.
        looped: bool,
    },
    /// Another sound for a bed of ambience, or none, in so many seconds. There can be any number
    /// of beds, such as the rain and the crowd. They go around until something else is ordered.
    Bed(String, Option<Bed>, f32),
    /// What plays in a bed sounds different from now on.
    BedSound(String, Bed),
    /// One more sound.
    Play(Sound),
    /// Silence in a channel, within so many seconds.
    Stop(Channel, f32),
    /// Silence in a slot of a channel, at once.
    Hush(Channel, u32),
    /// Sounds that still wait for their beginning never come.
    DropWaiting,
    /// How loud a channel is, or everything, from 0 to 1.
    Volume(Option<Channel>, f32),
    /// How the music gives way while somebody speaks.
    Duck(Duck),
    /// Nothing is heard, and nothing goes on, until `Suspend(false)`.
    Suspend(bool),
}
