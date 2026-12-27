use std::fmt;
use std::time::Duration;

use rowl_frame::{DrawList, Viewport};
use rowl_render::{Gpu, Painter, Picture, Reading, RenderError};

use rowl_story::Story;

use crate::films::Pictures;
use crate::motion::{Motion, Placed};
use crate::play::Play;
use crate::screen::ScreenView;
use crate::spots::sprites;
use crate::talk::Talk;

/// Puts what is said over a scene, for a window of a size.
pub(crate) fn compose(
    scene: &DrawList,
    talk: &mut Talk,
    now: Duration,
    size: [u32; 2],
    images: &Pictures,
) -> DrawList {
    let mut list = scene.clone();
    if let Some(view) = Viewport::fit(scene.size, size.map(|side| side as f32)) {
        talk.lay_out(scene.size, |name| images.get(name).map(|(_, size)| size));
        talk.draw(now, view.scale, |name| images.get(name), &mut list.quads);
    }
    list
}

/// Puts a screen of the player over everything else.
pub(crate) fn overlay(
    list: &mut DrawList,
    screen: &mut ScreenView,
    now: Duration,
    size: [u32; 2],
    images: &Pictures,
) {
    if let Some(view) = Viewport::fit(list.size, size.map(|side| side as f32)) {
        screen.lay_out(list.size, |name| images.get(name).map(|(_, size)| size));
        screen.draw(now, view.scale, |name| images.get(name), &mut list.quads);
    }
}

/// How wide the pictures of saves are.
const SMALL: u32 = 480;

/// A small picture of a scene for its save, as a PNG file.
pub(crate) fn small_picture(
    gpu: &Gpu,
    painter: &mut Painter,
    scene: &DrawList,
) -> Result<Vec<u8>, RenderError> {
    paint_small(gpu, painter, scene)?.png(gpu)
}

fn paint_small(gpu: &Gpu, painter: &mut Painter, scene: &DrawList) -> Result<Picture, RenderError> {
    let [wide, high] = scene.size;
    let high = (SMALL as f32 * high / wide.max(1.0)).round();
    let picture = Picture::new(gpu, [SMALL, (high as u32).clamp(1, 4 * SMALL)])?;
    painter.paint(gpu, &picture, scene);
    Ok(picture)
}

/// The small picture of a scene where nobody can wait for one, as in browsers: it is made while the
/// player reads, and a save takes what is there.
#[derive(Default)]
pub(crate) struct SmallAhead {
    /// The newest one with its scene and size.
    ready: Option<(DrawList, [u32; 2], Vec<u8>)>,
    coming: Option<(DrawList, [u32; 2], Reading)>,
    /// A scene of which there will be none.
    failed: Option<DrawList>,
}

impl SmallAhead {
    /// Begins the picture of this scene or looks whether it is there. Tells whether one is still
    /// to come.
    pub(crate) fn work(&mut self, gpu: &Gpu, painter: &mut Painter, scene: DrawList) -> bool {
        if let Some((scene, size, coming)) = self.coming.take() {
            match coming.done(gpu) {
                Some(Ok(pixels)) => self.ready = Some((scene, size, pixels)),
                Some(Err(error)) => {
                    tracing::warn!("no picture for the save: {error}");
                    self.failed = Some(scene);
                }
                None => {
                    self.coming = Some((scene, size, coming));
                    return true;
                }
            }
        }
        let ready = self.ready.as_ref().map(|(scene, ..)| scene);
        if [ready, self.failed.as_ref()].contains(&Some(&scene)) {
            return false;
        }
        let begun = paint_small(gpu, painter, &scene)
            .and_then(|picture| Ok((picture.size(), picture.read_later(gpu)?)));
        match begun {
            Ok((size, coming)) => {
                self.coming = Some((scene, size, coming));
                true
            }
            Err(error) => {
                tracing::warn!("no picture for the save: {error}");
                self.failed = Some(scene);
                false
            }
        }
    }

    /// The newest picture as a PNG file.
    pub(crate) fn png(&self) -> Option<Vec<u8>> {
        let (_, size, pixels) = self.ready.as_ref()?;
        rowl_render::png(*size, pixels)
            .inspect_err(|error| tracing::warn!("no picture for the save: {error}"))
            .ok()
    }
}

/// Keeps the picture of the scene before, as large as it is seen in a window of `size`.
pub(crate) fn keep_before(
    gpu: &Gpu,
    painter: &mut Painter,
    before: &DrawList,
    size: [u32; 2],
) -> Result<(), RenderError> {
    let view = Viewport::fit(before.size, size.map(|side| side as f32));
    let area = view.map_or([1.0; 2], |view| [view.area.w, view.area.h]);
    let picture = Picture::new(gpu, area.map(|side| (side.round() as u32).max(1)))?;
    painter.paint(gpu, &picture, before);
    painter.keep_picture(gpu, Motion::BEFORE, &picture);
    Ok(())
}

/// Pictures that are not shown may take so much memory of the graphics card.
const IMAGE_BUDGET: u64 = 256 << 20;

/// How long a picture waits for the videos in it.
const PATIENCE: Duration = Duration::from_secs(10);

/// Makes pictures of games without a window, one after the other. What several of them show is
/// kept, so the next picture of the same game is made quickly.
pub struct Studio {
    gpu: Gpu,
    painter: Painter,
    images: Pictures,
    talk: Talk,
    /// For [`Studio::moment`].
    motion: Motion,
    picture: Option<([u32; 2], Picture)>,
    marked: Option<usize>,
}

/// Which moment a picture shows.
#[derive(Clone, Copy)]
enum When<'a> {
    /// Everything is at rest.
    Still,
    /// One after the other, see [`Studio::moment`].
    Live(Duration),
    /// See [`Studio::at`].
    At(Duration, Option<&'a Play>),
}

/// A picture that a [`Studio`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// Width and height.
    pub size: [u32; 2],
    /// Row by row from the top, four bytes each: red, green, blue, and how solid it is.
    pub rgba: Vec<u8>,
    /// What cannot be seen as it should, in words.
    pub problems: Vec<String>,
    /// Where the objects are, from back to front.
    pub objects: Vec<Placed>,
}

impl fmt::Debug for Studio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Studio")
            .field("gpu", &self.gpu.name)
            .finish_non_exhaustive()
    }
}

impl Studio {
    /// Asks the system for a graphics card.
    pub fn open() -> Result<Self, RenderError> {
        let gpu = pollster::block_on(Gpu::without_window())?;
        tracing::info!("drawing with {}", gpu.name);
        Ok(Self {
            painter: Painter::new(&gpu)?,
            images: Pictures::new(IMAGE_BUDGET),
            talk: Talk::default(),
            motion: Motion::default(),
            picture: None,
            marked: None,
            gpu,
        })
    }

    /// The graphics card does not answer any more; a new studio is needed.
    pub fn lost(&self) -> bool {
        self.gpu.lost()
    }

    /// From here on this option looks as if a player was at it.
    pub fn mark(&mut self, option: Option<usize>) {
        self.marked = option;
    }

    /// The files of the images changed.
    pub fn forget_images(&mut self) {
        self.images.clear(&mut self.painter);
    }

    /// What a window of `size` shows at a moment, with everything that moves. The times come from
    /// any clock that never goes back; what is new since the last call begins now.
    pub fn moment(
        &mut self,
        play: &Play,
        now: Duration,
        size: [u32; 2],
    ) -> Result<Shot, RenderError> {
        let (gpu, picture, problems, objects) = self.paint(play, None, size, When::Live(now))?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
            objects,
        })
    }

    /// What a window of `size` shows so long after the scene began, with all that is said in the
    /// line. Nothing before counts: the same question has the same answer. The scene takes the
    /// place of that of `before`, or of nothing at all. A change that [`moment`](Self::moment) shows
    /// just then has to begin again.
    pub fn at(
        &mut self,
        play: &Play,
        before: Option<&Play>,
        time: Duration,
        size: [u32; 2],
    ) -> Result<Shot, RenderError> {
        let (gpu, picture, problems, objects) =
            self.paint(play, None, size, When::At(time, before))?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
            objects,
        })
    }

    /// What a window of `size` would show now, with all that is said in the line.
    pub fn shot(&mut self, play: &Play, size: [u32; 2]) -> Result<Shot, RenderError> {
        let (gpu, picture, problems, objects) = self.paint(play, None, size, When::Still)?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
            objects,
        })
    }

    /// The same with a screen of the player over it.
    pub fn shot_of(
        &mut self,
        play: &Play,
        screen: &mut ScreenView,
        size: [u32; 2],
    ) -> Result<Shot, RenderError> {
        let (gpu, picture, problems, objects) =
            self.paint(play, Some((screen, false)), size, When::Still)?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
            objects,
        })
    }

    /// The same with a screen that shows what is said by itself, so nothing else does.
    pub fn shot_of_talk(
        &mut self,
        play: &Play,
        screen: &mut ScreenView,
        size: [u32; 2],
    ) -> Result<Shot, RenderError> {
        let (gpu, picture, problems, objects) =
            self.paint(play, Some((screen, true)), size, When::Still)?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
            objects,
        })
    }

    /// What [`Studio::shot`] shows as the content of a PNG file, with a screen over it if there
    /// is one.
    pub fn png(
        &mut self,
        play: &Play,
        screen: Option<&mut ScreenView>,
        size: [u32; 2],
    ) -> Result<Vec<u8>, RenderError> {
        let screen = screen.map(|screen| (screen, false));
        let (gpu, picture, problems, _) = self.paint(play, screen, size, When::Still)?;
        for problem in problems {
            tracing::warn!("{problem}");
        }
        picture.png(gpu)
    }

    #[allow(clippy::type_complexity)]
    fn paint(
        &mut self,
        play: &Play,
        screen: Option<(&mut ScreenView, bool)>,
        size: [u32; 2],
        when: When<'_>,
    ) -> Result<(&Gpu, &Picture, Vec<String>, Vec<Placed>), RenderError> {
        let (gpu, painter) = (&self.gpu, &mut self.painter);
        let (mut screen, alone) = match screen {
            Some((screen, alone)) => (Some(screen), alone),
            None => (None, false),
        };
        let picture = match self.picture.take_if(|(was, _)| *was == size) {
            Some((_, picture)) => picture,
            None => Picture::new(gpu, size)?,
        };
        let now = match when {
            When::Still => Duration::ZERO,
            When::Live(now) | When::At(now, _) => now,
        };
        let mut own = Motion::default();
        let live = matches!(when, When::Live(_));
        let motion = if live { &mut self.motion } else { &mut own };
        if let When::At(_, Some(before)) = when {
            motion.refresh(before, |name| self.images.get(name));
            motion.finish();
            self.images.speak(painter, before.catalog().language());
            let shown = before.view().into_iter().flat_map(|view| view.images());
            let more = motion.images(Duration::ZERO);
            let shown = shown.chain(more.iter().map(String::as_str));
            // What is wrong with that scene is told where it is shown itself.
            self.images.prepare(gpu, painter, shown, before.images());
            let films = motion.films(Duration::ZERO);
            self.images.play(gpu, painter, &films, true, Some(PATIENCE));
            motion.draw(Duration::ZERO, |name| self.images.get(name));
            motion.leave();
        }
        let before = motion.refresh(play, |name| self.images.get(name));
        // A clock that anybody may turn back is not for what is said.
        let spoken = if live { now } else { Duration::ZERO };
        self.talk.refresh(play, spoken);
        if alone {
            self.talk.hush();
        }
        match when {
            When::Still => motion.finish(),
            // It begins when it is seen for the first time.
            When::At(..) => drop(motion.draw(Duration::ZERO, |_| None)),
            When::Live(_) => {}
        }
        if !live {
            self.talk.finish(spoken);
            self.talk.tick(spoken);
            self.talk.select(self.marked);
        }
        if let Some(before) = before
            && !matches!(when, When::Still)
        {
            keep_before(gpu, painter, &before, size)?;
        }
        motion.set_talking(self.talk.typing(spoken));
        let more = motion.images(now);
        let mut problems = Vec::new();
        self.images.speak(painter, play.catalog().language());
        let read = play.images();
        let view = play.view();
        {
            let shown = view.into_iter().flat_map(|view| view.images());
            let shown = shown
                .chain(self.talk.images())
                .chain(more.iter().map(String::as_str));
            let shown = shown.chain(screen.iter().flat_map(|screen| screen.images()));
            let failed = self.images.prepare(gpu, painter, shown, read);
            let films = motion.films(now);
            let still = matches!(when, When::Still);
            // Whoever sees one picture after the other does not wait for each.
            let patience = (!live).then_some(PATIENCE);
            let played = self.images.play(gpu, painter, &films, still, patience);
            let failed = failed.into_iter().chain(played.failed);
            problems.extend(failed.map(|(name, why)| format!("{name} cannot be shown: {why}")));
        }
        let scene = motion.draw(now, |name| self.images.get(name));
        let mut objects = motion.placed(|name| self.images.get(name));
        self.talk.find_places(motion, |name| self.images.get(name));
        // Nothing is seen of a place without an image, but its author wants to take hold of it.
        let story = play.story();
        let spots = story.and_then(Story::scene).into_iter().flat_map(sprites);
        for (object, spot) in spots {
            if objects.iter().all(|own| own.object != object) {
                objects.push(motion.place(&spot, object));
            }
        }
        objects.extend(self.talk.placed(play));
        for part in motion.new_parts() {
            painter.set_part(gpu, &part)?;
        }
        if !matches!(when, When::Still) && !motion.changes() {
            painter.remove_image(Motion::BEFORE);
        }
        if !live {
            // There is one vignette for all.
            self.motion.round = None;
            self.motion.shapes = false;
        }
        let (talk, images) = (&mut self.talk, &self.images);
        let mut list = compose(&scene, talk, spoken, size, images);
        for part in talk.new_parts() {
            painter.set_part(gpu, &part)?;
        }
        let mut missing = talk.missing();
        if let Some(screen) = &mut screen {
            // Its letters may be somewhere else.
            screen.forget();
            overlay(&mut list, screen, now, size, images);
            for part in screen.new_parts() {
                painter.set_part(gpu, &part)?;
            }
            missing.extend(screen.missing());
            // Its letters are in this studio, not where it is shown next.
            screen.forget();
        }
        painter.paint(gpu, &picture, &list);
        if !missing.is_empty() {
            problems.push(format!("no font has {missing:?}"));
        }
        let picture = &self.picture.insert((size, picture)).1;
        Ok((gpu, picture, problems, objects))
    }
}

#[cfg(test)]
mod tests {
    use rowl_frame::{Quad, Rect};

    use super::*;

    fn scene(color: [f32; 4]) -> DrawList {
        DrawList {
            size: [160.0, 90.0],
            quads: vec![Quad::plain(Rect::new(0.0, 0.0, 160.0, 90.0), color)],
            filter: None,
        }
    }

    /// Goes on until nothing is to come any more, and tells how many turns that took.
    fn finish(small: &mut SmallAhead, gpu: &Gpu, painter: &mut Painter, scene: &DrawList) -> u32 {
        let start = std::time::Instant::now();
        let mut turns = 0;
        while small.work(gpu, painter, scene.clone()) {
            assert!(start.elapsed().as_secs() < 20, "the picture never comes");
            turns += 1;
            std::thread::yield_now();
        }
        turns
    }

    #[test]
    fn the_small_picture_follows_the_scene_and_is_made_once() {
        let gpu = pollster::block_on(Gpu::without_window()).unwrap();
        let mut painter = Painter::new(&gpu).unwrap();
        let mut small = SmallAhead::default();
        assert!(small.png().is_none());
        for color in [[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]] {
            let scene = scene(color);
            assert!(finish(&mut small, &gpu, &mut painter, &scene) > 0);
            let right = small_picture(&gpu, &mut painter, &scene).unwrap();
            assert_eq!(small.png(), Some(right));
            assert_eq!(finish(&mut small, &gpu, &mut painter, &scene), 0);
        }
        // The scene changes while its picture is on the way: the save gets the newest one.
        assert!(small.work(&gpu, &mut painter, scene([1.0; 4])));
        let last = scene([0.0, 1.0, 0.0, 1.0]);
        finish(&mut small, &gpu, &mut painter, &last);
        let right = small_picture(&gpu, &mut painter, &last).unwrap();
        assert_eq!(small.png(), Some(right));
    }
}
