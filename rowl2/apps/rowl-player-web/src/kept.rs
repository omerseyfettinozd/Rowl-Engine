//! What a browser keeps for a game.

use std::cell::RefCell;

use js_sys::{Array, Function, Uint8Array};
use rowl_platform::{Entry, FileError, MemoryStorage, RelPath, Storage};
use rowl_util::Id;
use wasm_bindgen::{JsCast, JsValue};

/// The file with the id of this browser.
const DEVICE: &str = "device-id";

thread_local! {
    /// Gets the path and the content of every file that changes, or no content when it is gone.
    static KEEP: RefCell<Option<Function>> = const { RefCell::new(None) };
}

fn keep(path: &str, data: Option<&[u8]>) {
    let data = data.map_or(JsValue::UNDEFINED, |data| Uint8Array::from(data).into());
    KEEP.with_borrow(|keep| {
        if let Some(keep) = keep
            && let Err(error) = keep.call2(&JsValue::UNDEFINED, &path.into(), &data)
        {
            tracing::warn!("{path} is not kept: {error:?}");
        }
    });
}

/// The files are in memory, since a browser gives none at once, and the page keeps each change.
#[derive(Debug, Default)]
pub(crate) struct Kept(MemoryStorage);

impl Kept {
    /// Opens what the page kept, pairs of a path and a content, and tells the id of this browser.
    pub(crate) fn open(files: &Array, changed: Function) -> (Self, Id) {
        let new = Self::default();
        let mut device = None;
        for file in files.iter() {
            let pair: Array = file.unchecked_into();
            let (Some(path), Ok(data)) = (pair.get(0).as_string(), pair.get(1).dyn_into()) else {
                continue;
            };
            let data = Uint8Array::to_vec(&data);
            if path == DEVICE {
                device = std::str::from_utf8(&data)
                    .ok()
                    .and_then(|id| id.parse().ok());
            } else if let Ok(path) = RelPath::new(&path)
                && let Err(error) = new.0.write(&path, &data)
            {
                tracing::warn!("{error}");
            }
        }
        KEEP.set(Some(changed));
        let device = device.unwrap_or_else(|| {
            let id = Id::new_v7();
            keep(DEVICE, Some(id.to_string().as_bytes()));
            id
        });
        (new, device)
    }
}

impl Storage for Kept {
    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError> {
        self.0.read(path, max_len)
    }

    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        self.0.write(path, data)?;
        keep(path.as_str(), Some(data));
        Ok(())
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        self.0.remove(path)?;
        keep(path.as_str(), None);
        Ok(())
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        self.0.list(path)
    }
}
