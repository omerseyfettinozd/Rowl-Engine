use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

use rowl_mods::{MANIFEST, Manifest, Mistake, Permission, Resolution, resolve};
use rowl_platform::{RandomRead, RelPath};
use rowl_schema::{ModInfo, SavedMod};
use rowl_util::Id;
use rowl_vfs::{LayerSource, Package, PackageError, PublicKey, Trust, Vfs, VfsError};
use rowl_wasm::{Limits, Plugin};

use crate::{GameError, is_script, story};

type Plugged = Result<Plugin, String>;

/// No manifest comes near this.
const MAX_MANIFEST: u64 = 1 << 20;

/// Why something is no mod.
#[derive(Debug)]
pub enum ModError {
    /// It is no package, or it is damaged.
    Package(PackageError),
    /// It does not say what it is.
    NoManifest,
    /// What it says cannot be read.
    Files(VfsError),
    /// What it says is wrong.
    Manifest(Vec<Mistake>),
}

impl fmt::Display for ModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package(error) => write!(f, "{error}"),
            Self::NoManifest => write!(f, "there is no `{MANIFEST}`"),
            Self::Files(error) => write!(f, "{error}"),
            Self::Manifest(all) => {
                for (at, one) in all.iter().enumerate() {
                    write!(f, "{}{one}", if at == 0 { "" } else { "; " })?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ModError {}

/// The name of a folder in `mods/`, and why it is no mod.
pub type BrokenMod = (String, ModError);

/// A mod that can be loaded. Cheap to share.
#[derive(Clone, Debug)]
pub struct ModFiles {
    vfs: Arc<Vfs>,
    /// Where it lies in there, such as `mods/boat/`; blank for a package of its own.
    folder: String,
    manifest: Arc<Manifest>,
    signer: Option<PublicKey>,
    /// Read when it is loaded.
    story: Arc<BTreeMap<String, Vec<u8>>>,
    info: Arc<ModInfo>,
    /// Whether anything in it runs, once somebody asked.
    code: Arc<OnceLock<bool>>,
    /// Read when it is loaded.
    plugin: Option<Arc<Plugged>>,
}

/// What the story has to know of a mod.
pub fn mod_info(manifest: &Manifest) -> ModInfo {
    ModInfo {
        id: manifest.id.clone(),
        script: manifest.script.clone(),
        persistent: manifest.permissions.contains(&Permission::PersistentVars),
    }
}

impl ModFiles {
    pub(crate) fn inside(vfs: &Arc<Vfs>, folder: String) -> Result<Self, ModError> {
        let path = RelPath::new(&format!("{folder}{MANIFEST}"));
        let path = path.map_err(|_| ModError::NoManifest)?;
        let file = vfs.read(&path, MAX_MANIFEST).map_err(|error| match error {
            VfsError::NotFound(_) => ModError::NoManifest,
            error => ModError::Files(error),
        })?;
        let manifest = Manifest::from_json(&file).map_err(ModError::Manifest)?;
        let info = mod_info(&manifest);
        Ok(Self {
            vfs: Arc::clone(vfs),
            folder,
            manifest: Arc::new(manifest),
            signer: None,
            story: Arc::default(),
            info: Arc::new(info),
            code: Arc::default(),
            plugin: None,
        })
    }

    /// A `.rowlmod` file, whoever signed it; see [`Self::signer`].
    pub fn package(source: impl RandomRead + 'static) -> Result<Self, ModError> {
        let package = Package::open(source, &Trust::AnySigner).map_err(ModError::Package)?;
        let signer = Some(*package.signer());
        let mut vfs = Vfs::new();
        vfs.push("mod", LayerSource::Package(package));
        Ok(Self {
            signer,
            ..Self::inside(&Arc::new(vfs), String::new())?
        })
    }

    /// What it says about itself.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Who signed it; `None` for one that came with the game.
    pub fn signer(&self) -> Option<&PublicKey> {
        self.signer.as_ref()
    }

    pub(crate) fn story(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.story
    }

    pub(crate) fn info(&self) -> Arc<ModInfo> {
        Arc::clone(&self.info)
    }

    /// Its plugin, or why it cannot be used.
    pub(crate) fn plugin(&self) -> Option<Arc<Plugged>> {
        self.plugin.clone()
    }

    /// Whether anything in it runs: scripts, also those in scenes, or a plugin. What cannot be
    /// read counts as such.
    pub(crate) fn has_code(&self) -> bool {
        fn has_script(value: &serde_json::Value) -> bool {
            match value {
                serde_json::Value::Object(all) => {
                    let kind = all.get("type").and_then(serde_json::Value::as_str);
                    kind == Some("rowl.script") || all.values().any(has_script)
                }
                serde_json::Value::Array(all) => all.iter().any(has_script),
                _ => false,
            }
        }
        let named = self.manifest.script.is_some() || self.manifest.plugin.is_some();
        let inside = || {
            story(&self.vfs, &self.folder).map_or(true, |story| {
                story.iter().any(|(path, file)| {
                    is_script(path)
                        || serde_json::from_slice(file).is_ok_and(|all| has_script(&all))
                })
            })
        };
        named || *self.code.get_or_init(inside)
    }

    fn read_plugin(&self) -> Option<Plugged> {
        let path = self.manifest.plugin.as_ref()?;
        let path = RelPath::new(&format!("{}assets/{path}", self.folder));
        let read = path.map_err(|error| error.to_string()).and_then(|path| {
            let file = self.vfs.read(&path, rowl_wasm::MAX_FILE as u64);
            file.map_err(|error| error.to_string())
        });
        Some(read.and_then(|file| {
            Plugin::new(&file, Limits::default()).map_err(|error| error.to_string())
        }))
    }

    pub(crate) fn layer(&self) -> (&Vfs, &str) {
        (&self.vfs, &self.folder)
    }
}

/// The mods of a game, the first loaded one first. Cheap to share.
#[derive(Clone, Debug, Default)]
pub struct Mods {
    loaded: Arc<Vec<ModFiles>>,
    resolution: Arc<Resolution>,
    broken: Arc<Vec<BrokenMod>>,
}

impl Mods {
    pub(crate) fn choose(
        there: Vec<ModFiles>,
        wanted: &[String],
        game: Id,
    ) -> Result<Self, GameError> {
        let manifests: Vec<_> = there.iter().map(|one| one.manifest().clone()).collect();
        let resolution = resolve(&manifests, wanted, game);
        let mut loaded = Vec::new();
        for id in &resolution.order {
            let Some(at) = there.iter().position(|one| one.manifest.id == *id) else {
                continue;
            };
            let one = &there[at];
            match story(&one.vfs, &one.folder) {
                Ok(story) => loaded.push(ModFiles {
                    story: Arc::new(story),
                    plugin: one.read_plugin().map(Arc::new),
                    ..one.clone()
                }),
                // The game goes on without a damaged one, and without those that need it.
                Err(GameError::Files(error)) => {
                    let mut there = there;
                    there.remove(at);
                    let mut mods = Self::choose(there, wanted, game)?;
                    mods.add_broken(vec![(id.clone(), ModError::Files(error))]);
                    return Ok(mods);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(Self {
            loaded: Arc::new(loaded),
            resolution: Arc::new(resolution),
            broken: Arc::default(),
        })
    }

    /// The project itself is a mod that somebody makes: its files are there already, and only what
    /// it says about itself is added.
    pub(crate) fn add_self(&mut self, own: ModFiles) {
        let plugin = own.read_plugin().map(Arc::new);
        let mut loaded = Vec::clone(&self.loaded);
        loaded.push(ModFiles { plugin, ..own });
        self.loaded = Arc::new(loaded);
    }

    pub(crate) fn add_broken(&mut self, mut broken: Vec<BrokenMod>) {
        if let Some(known) = Arc::get_mut(&mut self.broken) {
            known.append(&mut broken);
        }
    }

    /// Those that are loaded, as a save notes them.
    pub fn saved(&self) -> Vec<SavedMod> {
        let one = |one: &ModFiles| SavedMod {
            id: one.manifest.id.clone(),
            version: one.manifest.version.to_string(),
            extra: BTreeMap::new(),
        };
        self.iter().map(one).collect()
    }

    /// Those that cannot be used, by id or by the name of their folder.
    pub fn broken(&self) -> &[BrokenMod] {
        &self.broken
    }

    /// What is wrong with those that are wanted, a line each for the author.
    pub fn problems(&self) -> Vec<String> {
        let off = self.resolution.off.iter();
        let off = off.flat_map(|(id, all)| all.iter().map(move |why| (id, why)));
        // Why it is not there stands below.
        let off = off.filter(|(id, _)| !self.broken.iter().any(|(folder, _)| folder == *id));
        let off = off.map(|(id, why)| format!("the mod `{id}` is off: {why}"));
        let broken = self.broken.iter();
        let broken = broken.map(|(folder, why)| format!("the mod `{folder}` is off: {why}"));
        let plugins = self.loaded.iter().filter_map(|one| {
            let why = one.plugin.as_ref()?.as_ref().as_ref().err()?;
            Some(format!("the mod `{}`: {why}", one.manifest.id))
        });
        off.chain(broken).chain(plugins).collect()
    }

    /// Those that are loaded.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &ModFiles> + ExactSizeIterator {
        self.loaded.iter()
    }

    /// Their order, and why others are off that were wanted.
    pub fn resolution(&self) -> &Resolution {
        &self.resolution
    }
}
