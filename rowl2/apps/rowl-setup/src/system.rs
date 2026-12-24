//! What Windows is asked for.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_SZ, RegDeleteTreeW,
    RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_FLAGS, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG,
    TASKDIALOGCONFIG_0, TD_INFORMATION_ICON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_CALLBACK_TIMER,
    TDF_SHOW_PROGRESS_BAR, TDF_SIZE_TO_CONTENT, TDF_USE_HICON_MAIN, TDM_CLICK_BUTTON,
    TDM_SET_PROGRESS_BAR_POS, TDN_TIMER, TaskDialogIndirect,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserProgramFiles, IShellLinkW, KF_FLAG_CREATE,
    SHGetKnownFolderPath, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{LoadIconW, SendMessageW};
use windows::core::{BOOL, HRESULT, HSTRING, Interface, PCWSTR, w};

use crate::bundle::{Info, Trouble};

/// Where Windows looks for what is installed for this user.
const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const YES: i32 = 101;
const NO: i32 = 102;

/// The folders of this user.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// For programs.
    Programs,
    /// The start menu.
    Menu,
    Desktop,
}

pub fn folder(place: Place) -> Result<PathBuf, Trouble> {
    let id = match place {
        Place::Programs => FOLDERID_UserProgramFiles,
        Place::Menu => FOLDERID_Programs,
        Place::Desktop => FOLDERID_Desktop,
    };
    // SAFETY: the text ends with a zero, and is given back after it was copied.
    let path = unsafe {
        let path = SHGetKnownFolderPath(&id, KF_FLAG_CREATE, None)?;
        let copy = path.to_string();
        CoTaskMemFree(Some(path.as_ptr().cast::<c_void>().cast_const()));
        copy
    };
    Ok(PathBuf::from(path?))
}

fn key(id: &str) -> HSTRING {
    // The id comes from the file; a sign for another key has no place in it.
    HSTRING::from(format!(r"{LIST}\rowl-{}", id.replace('\\', "_")))
}

/// Where a game with this id is installed.
pub fn installed(id: &str) -> Option<PathBuf> {
    let mut text = vec![0_u16; 32768];
    let mut size = (text.len() * 2) as u32;
    let name = HSTRING::from("InstallLocation");
    // SAFETY: `size` is the size of `text` in bytes, and both live until the call is over.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key(id),
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    found.ok().ok()?;
    let end = text.iter().position(|sign| *sign == 0)?;
    let path = PathBuf::from(String::from_utf16(&text[..end]).ok()?);
    path.is_absolute().then_some(path)
}

fn set(id: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<(), Trouble> {
    // SAFETY: the length is that of `data`.
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key(id),
            &HSTRING::from(name),
            kind.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        )
    };
    Ok(result.ok()?)
}

/// Puts the game into the list of what is installed.
pub fn register(info: &Info, folder: &Path, program: &Path, away: &Path) -> Result<(), Trouble> {
    let away = format!("\"{}\"", away.display());
    let texts = [
        ("DisplayName", info.name.clone()),
        ("DisplayVersion", info.version.clone()),
        ("DisplayIcon", format!("\"{}\"", program.display())),
        ("InstallLocation", folder.display().to_string()),
        ("QuietUninstallString", format!("{away} /S")),
        ("UninstallString", away),
    ];
    for (name, text) in texts {
        let signs = text.encode_utf16().chain([0]);
        let data: Vec<u8> = signs.flat_map(u16::to_le_bytes).collect();
        set(&info.id, name, REG_SZ, &data)?;
    }
    let size = u32::try_from(info.size / 1024).unwrap_or(u32::MAX);
    for (name, number) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        set(&info.id, name, REG_DWORD, &number.to_le_bytes())?;
    }
    Ok(())
}

pub fn forget(id: &str) {
    // SAFETY: only text goes in.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &key(id)) };
}

/// Makes a shortcut to a program.
pub fn link(at: &Path, program: &Path) -> Result<(), Trouble> {
    let folder = program.parent().unwrap_or(program);
    // SAFETY: COM is there for this thread, more than once does no harm, and all texts live until
    // the calls are over.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        link.SetWorkingDirectory(&HSTRING::from(folder))?;
        link.SetIconLocation(&HSTRING::from(program), 0)?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(at), true)?;
    }
    Ok(())
}

/// A question, or something to know if there is no `yes`.
pub struct Ask<'a> {
    /// The title of the window.
    pub window: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    pub yes: Option<&'a str>,
    pub no: &'a str,
    /// Something to choose besides, chosen already.
    pub tick: Option<&'a str>,
}

struct Buttons(Vec<(i32, HSTRING)>);

impl Buttons {
    fn list(&self) -> Vec<TASKDIALOG_BUTTON> {
        let one = |(id, text): &(i32, HSTRING)| TASKDIALOG_BUTTON {
            nButtonID: *id,
            pszButtonText: PCWSTR(text.as_ptr()),
        };
        self.0.iter().map(one).collect()
    }
}

/// The icon of the game, which this program has as its own, or else a plain one.
fn picture() -> (TASKDIALOGCONFIG_0, TASKDIALOG_FLAGS) {
    // SAFETY: only the name of the icon goes in, and Windows keeps it as long as the program runs.
    let icon = unsafe {
        let own = GetModuleHandleW(None);
        own.and_then(|own| LoadIconW(Some(own.into()), w!("MAINICON")))
    };
    match icon {
        Ok(icon) => (TASKDIALOGCONFIG_0 { hMainIcon: icon }, TDF_USE_HICON_MAIN),
        Err(_) => (
            TASKDIALOGCONFIG_0 {
                pszMainIcon: TD_INFORMATION_ICON,
            },
            TASKDIALOG_FLAGS(0),
        ),
    }
}

/// Which button it was, and whether the box is ticked.
fn show(config: &TASKDIALOGCONFIG) -> (i32, bool) {
    let (mut button, mut ticked) = (0, BOOL(0));
    // SAFETY: whoever made `config` holds everything that it points to until this returns.
    let shown =
        unsafe { TaskDialogIndirect(config, Some(&raw mut button), None, Some(&raw mut ticked)) };
    (if shown.is_ok() { button } else { 0 }, ticked.as_bool())
}

/// Whether it was `yes`, and whether the box is ticked.
pub fn ask(ask: &Ask<'_>) -> (bool, bool) {
    let [window, title, text] = [ask.window, ask.title, ask.text].map(HSTRING::from);
    let tick = ask.tick.map(HSTRING::from);
    let yes = ask.yes.map(|yes| (YES, HSTRING::from(yes)));
    let buttons = Buttons(
        yes.into_iter()
            .chain([(NO, HSTRING::from(ask.no))])
            .collect(),
    );
    let list = buttons.list();
    let mut flags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT;
    if tick.is_some() {
        flags |= windows::Win32::UI::Controls::TDF_VERIFICATION_FLAG_CHECKED;
    }
    let (picture, own) = picture();
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: flags | own,
        pszWindowTitle: PCWSTR(window.as_ptr()),
        Anonymous1: picture,
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: list.len() as u32,
        pButtons: list.as_ptr(),
        nDefaultButton: list[0].nButtonID,
        pszVerificationText: tick
            .as_ref()
            .map_or(PCWSTR::null(), |tick| PCWSTR(tick.as_ptr())),
        ..Default::default()
    };
    let (button, ticked) = show(&config);
    (button == YES, ticked && ask.tick.is_some())
}

struct Wait<'a> {
    how_far: &'a dyn Fn() -> Option<u32>,
    over: Cell<bool>,
}

extern "system" fn tick(
    window: HWND,
    what: TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    if what != TDN_TIMER {
        return S_OK;
    }
    // SAFETY: `wait` holds what `data` points to as long as the window is there, and `window` is
    // the one that calls.
    unsafe {
        let wait = &*(data as *const Wait<'_>);
        let (what, with) = match (wait.how_far)() {
            Some(part) => (TDM_SET_PROGRESS_BAR_POS, part as usize),
            None => {
                wait.over.set(true);
                (TDM_CLICK_BUTTON, NO as usize)
            }
        };
        SendMessageW(window, what.0 as u32, Some(WPARAM(with)), Some(LPARAM(0)));
    }
    S_FALSE
}

/// Shows how far something is, from 0 to 100, until there is nothing more to wait for. Tells
/// whether it came to that.
pub fn wait(
    window: &str,
    title: &str,
    text: &str,
    cancel: &str,
    how_far: &dyn Fn() -> Option<u32>,
) -> bool {
    let wait = Wait {
        how_far,
        over: Cell::new(false),
    };
    let [window, title, text] = [window, title, text].map(HSTRING::from);
    let buttons = Buttons(vec![(NO, HSTRING::from(cancel))]);
    let list = buttons.list();
    let (picture, own) = picture();
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION
            | TDF_SIZE_TO_CONTENT
            | TDF_SHOW_PROGRESS_BAR
            | TDF_CALLBACK_TIMER
            | own,
        pszWindowTitle: PCWSTR(window.as_ptr()),
        Anonymous1: picture,
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: list.len() as u32,
        pButtons: list.as_ptr(),
        pfCallback: Some(tick),
        lpCallbackData: (&raw const wait) as isize,
        ..Default::default()
    };
    show(&config);
    wait.over.get()
}
