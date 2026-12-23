use std::error::Error;
use std::time::Duration;

use rowl_render::{Gpu, Images, Painter, Picture};

use crate::play::Play;
use crate::talk::Talk;
use crate::window::compose;

/// What a window would show now, with all that is said in the line, as the content of a PNG file.
pub fn shot(play: &Play) -> Result<Vec<u8>, Box<dyn Error>> {
    let gpu = pollster::block_on(Gpu::without_window())?;
    tracing::info!("drawing with {}", gpu.name);
    let mut painter = Painter::new(&gpu)?;
    let mut images = Images::new(0);
    let view = play.view().ok_or("there is nothing to see")?;
    let files = play.files();
    let read = |name: &str| files.asset(name).map_err(|error| error.to_string());
    let mut talk = Talk::default();
    talk.refresh(play, Duration::ZERO);
    talk.finish(Duration::ZERO);
    let shown = view.images().into_iter().chain(talk.images());
    let failed = images.prepare(&gpu, &mut painter, shown, read);
    if let Some((name, why)) = failed.first() {
        return Err(format!("{name} cannot be shown: {why}").into());
    }
    let picture = Picture::new(&gpu, play.size())?;
    let scene = view.draw_list(|name| images.get(name));
    let list = compose(&scene, &mut talk, Duration::ZERO, play.size(), &images);
    for part in talk.new_parts() {
        painter.set_part(&gpu, &part)?;
    }
    painter.paint(&gpu, &picture, &list);
    let missing = talk.missing();
    if !missing.is_empty() {
        tracing::warn!("no font has {missing:?}");
    }
    Ok(picture.png(&gpu)?)
}
