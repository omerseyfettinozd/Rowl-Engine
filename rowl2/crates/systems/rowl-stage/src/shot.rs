use std::fmt;
use std::time::Duration;

use rowl_frame::{DrawList, Viewport};
use rowl_render::{Gpu, Images, Painter, Picture, RenderError};

use crate::play::Play;
use crate::screen::ScreenView;
use crate::talk::Talk;

/// Puts what is said over a scene, for a window of a size.
pub fn compose(
    scene: &DrawList,
    talk: &mut Talk,
    now: Duration,
    size: [u32; 2],
    images: &Images,
) -> DrawList {
    let mut list = scene.clone();
    if let Some(view) = Viewport::fit(scene.size, size.map(|side| side as f32)) {
        talk.lay_out(scene.size, |name| images.get(name).map(|(_, size)| size));
        talk.draw(now, view.scale, |name| images.get(name), &mut list.quads);
    }
    list
}

/// Puts a screen of the player over everything else.
pub fn overlay(
    list: &mut DrawList,
    screen: &mut ScreenView,
    now: Duration,
    size: [u32; 2],
    images: &Images,
) {
    if let Some(view) = Viewport::fit(list.size, size.map(|side| side as f32)) {
        screen.lay_out(list.size, |name| images.get(name).map(|(_, size)| size));
        screen.draw(now, view.scale, |name| images.get(name), &mut list.quads);
    }
}

/// How wide the pictures of saves are.
const SMALL: u32 = 480;

/// A small picture of a scene for its save, as a PNG file.
pub fn small_picture(
    gpu: &Gpu,
    painter: &mut Painter,
    scene: &DrawList,
) -> Result<Vec<u8>, RenderError> {
    let [wide, high] = scene.size;
    let high = (SMALL as f32 * high / wide.max(1.0)).round();
    let picture = Picture::new(gpu, [SMALL, (high as u32).clamp(1, 4 * SMALL)])?;
    painter.paint(gpu, &picture, scene);
    picture.png(gpu)
}

/// Pictures that are not shown may take so much memory of the graphics card.
const IMAGE_BUDGET: u64 = 256 << 20;

/// Makes pictures of games without a window, one after the other. What several of them show is
/// kept, so the next picture of the same game is made quickly.
pub struct Studio {
    gpu: Gpu,
    painter: Painter,
    images: Images,
    talk: Talk,
    picture: Option<([u32; 2], Picture)>,
}

/// A picture that a [`Studio`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    /// Width and height.
    pub size: [u32; 2],
    /// Row by row from the top, four bytes each: red, green, blue, and how solid it is.
    pub rgba: Vec<u8>,
    /// What cannot be seen as it should, in words.
    pub problems: Vec<String>,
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
            images: Images::new(IMAGE_BUDGET),
            talk: Talk::default(),
            picture: None,
            gpu,
        })
    }

    /// The graphics card does not answer any more; a new studio is needed.
    pub fn lost(&self) -> bool {
        self.gpu.lost()
    }

    /// The files of the images changed.
    pub fn forget_images(&mut self) {
        self.images.clear(&mut self.painter);
    }

    /// What a window of `size` would show now, with all that is said in the line.
    pub fn shot(&mut self, play: &Play, size: [u32; 2]) -> Result<Shot, RenderError> {
        let (gpu, picture, problems) = self.paint(play, None, size)?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
        })
    }

    /// The same with a screen of the player over it.
    pub fn shot_of(
        &mut self,
        play: &Play,
        screen: &mut ScreenView,
        size: [u32; 2],
    ) -> Result<Shot, RenderError> {
        let (gpu, picture, problems) = self.paint(play, Some(screen), size)?;
        Ok(Shot {
            size,
            rgba: picture.read(gpu)?,
            problems,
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
        let (gpu, picture, problems) = self.paint(play, screen, size)?;
        for problem in problems {
            tracing::warn!("{problem}");
        }
        picture.png(gpu)
    }

    fn paint(
        &mut self,
        play: &Play,
        mut screen: Option<&mut ScreenView>,
        size: [u32; 2],
    ) -> Result<(&Gpu, &Picture, Vec<String>), RenderError> {
        let (gpu, painter) = (&self.gpu, &mut self.painter);
        let picture = match self.picture.take_if(|(was, _)| *was == size) {
            Some((_, picture)) => picture,
            None => Picture::new(gpu, size)?,
        };
        self.talk.refresh(play, Duration::ZERO);
        self.talk.finish(Duration::ZERO);
        let mut problems = Vec::new();
        // A screen can be there without a scene.
        let mut scene = DrawList {
            size: play.size().map(|side| side as f32),
            quads: Vec::new(),
        };
        let read = play.images();
        let view = play.view();
        {
            let shown = view.into_iter().flat_map(|view| view.images());
            let shown = shown.chain(self.talk.images());
            let shown = shown.chain(screen.iter().flat_map(|screen| screen.images()));
            let failed = self.images.prepare(gpu, painter, shown, read);
            let failed = failed.into_iter();
            problems.extend(failed.map(|(name, why)| format!("{name} cannot be shown: {why}")));
        }
        if let Some(view) = view {
            scene = view.draw_list(|name| self.images.get(name));
        }
        let (talk, images) = (&mut self.talk, &self.images);
        let mut list = compose(&scene, talk, Duration::ZERO, size, images);
        for part in talk.new_parts() {
            painter.set_part(gpu, &part)?;
        }
        let mut missing = talk.missing();
        if let Some(screen) = &mut screen {
            // Its letters may be somewhere else.
            screen.forget();
            overlay(&mut list, screen, Duration::ZERO, size, images);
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
        Ok((gpu, &self.picture.insert((size, picture)).1, problems))
    }
}
