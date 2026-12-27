use rowl_frame::color;
use rowl_module::{
    Access, Module, ModuleKind, ModuleManifest, RegisterErrorKind, Registrar, SetupCtx, Stage,
    System, SystemCtx, SystemDesc, SystemError,
};
use rowl_scene::{ComponentRef, PreparedQuery, QuerySpec};
use rowl_schema::{ComponentTypeId, Field};

use crate::view::{Camera, Fit, SceneView, Sprite};

/// Brings what a scene shows into a game: each frame it puts the images and the camera into
/// the resource [`SceneView`]. It draws nothing itself, so it works without a window.
#[derive(Debug)]
pub struct RenderModule {
    manifest: ModuleManifest,
    size: [f32; 2],
}

impl RenderModule {
    /// For a project with a picture of `size` pixels.
    pub fn new(size: [u32; 2]) -> Result<Self, RegisterErrorKind> {
        let bad = |_| RegisterErrorKind::Namespace("rowl.render".to_owned());
        let manifest = ModuleManifest {
            id: "rowl.render".parse().map_err(bad)?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            // It has the component types.
            depends: vec!["rowl.engine".parse().map_err(bad)?],
            kind: ModuleKind::Builtin,
        };
        Ok(Self {
            manifest,
            size: size.map(|side| side as f32),
        })
    }
}

impl Module for RenderModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let (transform, sprite, camera) = ("rowl.transform", "rowl.sprite", "rowl.camera");
        let fields = Fields {
            position: registrar.field(transform, "position")?,
            size: registrar.field(transform, "size")?,
            scale: registrar.field(transform, "scale")?,
            rotation: registrar.field(transform, "rotation")?,
            layer: registrar.field(transform, "layer")?,
            image: registrar.field(sprite, "image")?,
            fit: registrar.field(sprite, "fit")?,
            tint: registrar.field(sprite, "tint")?,
            opacity: registrar.field(sprite, "opacity")?,
            parallax: registrar.field(sprite, "parallax")?,
            visible: registrar.field("rowl.character", "visible")?,
            looks_at: registrar.field(camera, "position")?,
            zoom: registrar.field(camera, "zoom")?,
            turned: registrar.field(camera, "rotation")?,
        };
        let [transform, sprite, camera] = [
            registrar.lookup(transform)?,
            registrar.lookup(sprite)?,
            registrar.lookup(camera)?,
        ];
        let character = registrar.lookup("rowl.character")?;
        let particles = registrar.lookup("rowl.particles")?;
        registrar.resource(SceneView {
            size: self.size,
            ..SceneView::default()
        })?;
        let access = Access::new()
            .reads(transform)
            .reads(sprite)
            .reads(camera)
            .reads(character)
            .reads(particles)
            .writes_res::<SceneView>();
        let system = Collect {
            transform,
            sprite,
            camera,
            character,
            particles,
            fields,
            sprites: None,
            cameras: None,
        };
        registrar.system(
            SystemDesc::new("rowl.render.collect", Stage::RenderPrep, access),
            system,
        )
    }
}

struct Fields {
    position: Field<[f64; 2]>,
    size: Field<[f64; 2]>,
    scale: Field<f64>,
    rotation: Field<f64>,
    layer: Field<i64>,
    image: Field<Option<String>>,
    fit: Field<String>,
    tint: Field<String>,
    opacity: Field<f64>,
    parallax: Field<[f64; 2]>,
    visible: Field<bool>,
    looks_at: Field<[f64; 2]>,
    zoom: Field<f64>,
    turned: Field<f64>,
}

struct Collect {
    transform: ComponentTypeId,
    sprite: ComponentTypeId,
    camera: ComponentTypeId,
    character: ComponentTypeId,
    particles: ComponentTypeId,
    fields: Fields,
    sprites: Option<PreparedQuery>,
    cameras: Option<PreparedQuery>,
}

fn pair(value: Option<[f64; 2]>) -> [f32; 2] {
    value.unwrap_or_default().map(|side| side as f32)
}

impl System for Collect {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        let sprites = QuerySpec::new().with(self.transform).with(self.sprite);
        self.sprites = Some(cx.prepare(sprites));
        self.cameras = Some(cx.prepare(QuerySpec::new().with(self.camera)));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let (Some(sprites), Some(cameras)) = (&mut self.sprites, &mut self.cameras) else {
            return Ok(());
        };
        let fields = &self.fields;
        let mut found = Vec::new();
        for object in cx.scene.query(sprites) {
            let place = cx.scene.get(object, self.transform)?;
            let sprite = cx.scene.get(object, self.sprite)?;
            let (Some(place), Some(sprite)) = (place, sprite) else {
                continue;
            };
            let character = cx.scene.get(object, self.character)?;
            let hidden = |data: ComponentRef<'_>| data.read(fields.visible) == Some(false);
            let image = sprite.read(fields.image).flatten().unwrap_or_default();
            // The layers of a character are pictures too, and particles need no image.
            let shows = !image.is_empty()
                || character.is_some()
                || cx.scene.get(object, self.particles)?.is_some();
            if character.is_some_and(hidden) || !shows {
                continue;
            }
            let mut color = sprite.read(fields.tint).and_then(color).unwrap_or([1.0; 4]);
            color[3] *= sprite.read(fields.opacity).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
            let fit = match sprite.read(fields.fit) {
                Some("contain") => Fit::Contain,
                Some("stretch") => Fit::Stretch,
                _ => Fit::Cover,
            };
            let layer = place.read(fields.layer).unwrap_or(0);
            found.push(Sprite {
                object: cx.scene.objects().id_of(object),
                layer,
                image: image.to_owned(),
                position: pair(place.read(fields.position)),
                size: pair(place.read(fields.size)),
                scale: place.read(fields.scale).unwrap_or(1.0) as f32,
                rotation: place.read(fields.rotation).unwrap_or(0.0) as f32,
                fit,
                color,
                parallax: pair(sprite.read(fields.parallax)),
            });
        }
        // Within a layer, what was made later is in front.
        found.sort_by_key(|sprite| sprite.layer);
        // Of several cameras the last one counts.
        let mut camera = Camera::default();
        if let Some(object) = cx.scene.query(cameras).last()
            && let Some(data) = cx.scene.get(*object, self.camera)?
        {
            camera = Camera {
                position: pair(data.read(fields.looks_at)),
                zoom: data.read(fields.zoom).unwrap_or(1.0) as f32,
                rotation: data.read(fields.turned).unwrap_or(0.0) as f32,
                shift: [0.0; 2],
            };
        }
        let view = cx.res.get_mut::<SceneView>()?;
        view.camera = camera;
        view.sprites = found;
        Ok(())
    }
}
