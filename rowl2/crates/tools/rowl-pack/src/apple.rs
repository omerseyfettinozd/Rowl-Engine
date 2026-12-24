//! Games for a Mac and for an iPhone: folders with a description beside the program.
//!
//! Neither is signed. A Mac asks its owner whether such a game may run, and an iPhone does not
//! take it at all; `apps/rowl-player-ios/sign.sh` signs both on a Mac, with the account of the
//! author.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, BufWriter, Write};

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, RgbaImage};
use rowl_schema::Project;
use zip::{CompressionMethod, ZipWriter};

use crate::export::{ExportError, GAME, NOTICES, Parts, Target, copy, failed, plain};
use crate::names::{app_id, version_number};
use crate::{GoesOn, icon};

/// What the program is called inside; players only see the name of the folder.
const PROGRAM: &str = "player";

/// What the engine asks an iPhone for, which its store wants to know: how old files are, and how
/// long the phone runs.
const PRIVACY: &str = r#"<dict>
<key>NSPrivacyTracking</key><false/>
<key>NSPrivacyTrackingDomains</key><array/>
<key>NSPrivacyCollectedDataTypes</key><array/>
<key>NSPrivacyAccessedAPITypes</key><array>
<dict><key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryFileTimestamp</string>
<key>NSPrivacyAccessedAPITypeReasons</key><array><string>C617.1</string></array></dict>
<dict><key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategorySystemBootTime</string>
<key>NSPrivacyAccessedAPITypeReasons</key><array><string>35F9.1</string></array></dict>
</array>
</dict>"#;

fn plist(inside: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
        \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
        <plist version=\"1.0\">\n{inside}\n</plist>\n"
    )
}

/// A text between the signs of a description.
fn text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars().filter(|letter| !letter.is_control()) {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            letter => out.push(letter),
        }
    }
    out
}

/// Three numbers, which is all that these systems take: `1.2-beta` is `1.2.0`.
fn version(version: &str) -> String {
    let number = version_number(version);
    let (first, rest) = (number / 1_000_000, number % 1_000_000);
    // Of `0` a number that can grow was made.
    let last = if version.bytes().any(|byte| (b'1'..=b'9').contains(&byte)) {
        rest % 1000
    } else {
        0
    };
    format!("{first}.{}.{last}", rest / 1000)
}

/// What the system knows the game by. It has no `_` there.
fn identity(about: &Project) -> String {
    app_id(about).replace('_', "-")
}

fn info(about: &Project, to: Target, has_icon: bool) -> String {
    let mut inside = String::from("<dict>\n");
    let mut put = |name: &str, value: String| {
        let _ = writeln!(inside, "<key>{name}</key>{value}");
    };
    let string = |own: &str| format!("<string>{}</string>", text(own));
    put("CFBundleInfoDictionaryVersion", string("6.0"));
    put("CFBundlePackageType", string("APPL"));
    put("CFBundleExecutable", string(PROGRAM));
    put("CFBundleIdentifier", string(&identity(about)));
    put("CFBundleName", string(&about.name));
    put("CFBundleDisplayName", string(&about.name));
    put(
        "CFBundleShortVersionString",
        string(&version(&about.version)),
    );
    put(
        "CFBundleVersion",
        string(&version_number(&about.version).to_string()),
    );
    let languages: String = about.languages.iter().map(|one| string(one)).collect();
    if !languages.is_empty() {
        // The system tells a game only the languages that are named here.
        put(
            "CFBundleLocalizations",
            format!("<array>{languages}</array>"),
        );
    }
    if to == Target::Ios {
        put("MinimumOSVersion", string("15.0"));
        put(
            "CFBundleSupportedPlatforms",
            "<array><string>iPhoneOS</string></array>".into(),
        );
        put("LSRequiresIPhoneOS", "<true/>".into());
        put(
            "UIDeviceFamily",
            "<array><integer>1</integer><integer>2</integer></array>".into(),
        );
        put(
            "UIRequiredDeviceCapabilities",
            "<array><string>arm64</string><string>metal</string></array>".into(),
        );
        // Without it the game would be drawn as small as on the first phones.
        put("UILaunchScreen", "<dict/>".into());
        put("UIStatusBarHidden", "<true/>".into());
        put("UIRequiresFullScreen", "<true/>".into());
        put("ITSAppUsesNonExemptEncryption", "<false/>".into());
        let ways = match about.resolution[1] > about.resolution[0] {
            true => ["Portrait", "PortraitUpsideDown"],
            false => ["LandscapeLeft", "LandscapeRight"],
        };
        let ways = ways.map(|way| string(&format!("UIInterfaceOrientation{way}")));
        put(
            "UISupportedInterfaceOrientations",
            format!("<array>{}</array>", ways.concat()),
        );
        if has_icon {
            let icons = |files: &str| {
                format!(
                    "<dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key>\
                    <array>{files}</array><key>CFBundleIconName</key><string>AppIcon</string>\
                    </dict></dict>"
                )
            };
            let phone = string("AppIcon60x60");
            let tablet = [string("AppIcon76x76"), string("AppIcon83.5x83.5")].concat();
            put("CFBundleIcons", icons(&phone));
            put("CFBundleIcons~ipad", icons(&(phone + &tablet)));
        }
    } else {
        put("LSMinimumSystemVersion", string("11.0"));
        put(
            "LSApplicationCategoryType",
            string("public.app-category.games"),
        );
        put("NSHighResolutionCapable", "<true/>".into());
        put("NSSupportsAutomaticGraphicsSwitching", "<true/>".into());
        if has_icon {
            put("CFBundleIconFile", string("icon"));
        }
    }
    inside.push_str("</dict>");
    plist(&inside)
}

fn sized(picture: &RgbaImage, side: u32) -> Result<Vec<u8>, ExportError> {
    let sized = imageops::resize(picture, side, side, FilterType::Lanczos3);
    icon::png(&sized).map_err(ExportError::Icon)
}

/// The pictures of an icon in one file, as a Mac wants them.
fn icns(picture: &RgbaImage) -> Result<Vec<u8>, ExportError> {
    let mut inside = Vec::new();
    for (kind, side) in [
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
    ] {
        let file = sized(picture, side)?;
        inside.extend(kind);
        inside.extend((file.len() as u32 + 8).to_be_bytes());
        inside.extend(file);
    }
    let mut all = b"icns".to_vec();
    all.extend((inside.len() as u32 + 8).to_be_bytes());
    all.extend(inside);
    Ok(all)
}

/// An iPhone wants no holes in an icon, and its store not even a file that could have some.
fn solid(picture: &RgbaImage, side: u32) -> Result<Vec<u8>, ExportError> {
    let mut solid = RgbaImage::from_pixel(picture.width(), picture.height(), [255; 4].into());
    imageops::overlay(&mut solid, picture, 0, 0);
    let sized = imageops::resize(&solid, side, side, FilterType::Lanczos3);
    let sized = DynamicImage::from(sized).into_rgb8();
    let mut file = io::Cursor::new(Vec::new());
    let written = sized.write_to(&mut file, ImageFormat::Png);
    written.map_err(|error| ExportError::Icon(error.to_string()))?;
    Ok(file.into_inner())
}

/// Whether it is a program for these systems, for one kind of processor or for several.
fn is_program(program: &[u8]) -> bool {
    matches!(
        program.first_chunk(),
        Some([0xcf, 0xfa, 0xed, 0xfe] | [0xca, 0xfe, 0xba, 0xbe])
    )
}

/// Puts the game together: `<name>.app` in a zip file, or an IPA.
pub(crate) fn apple(
    to: Target,
    mut parts: Parts<'_>,
    about: &Project,
    name: &str,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    if !is_program(parts.program) {
        return Err(ExportError::BadPlayer(to));
    }
    let picture = parts.icon.map(|(picture, _)| picture);
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let info = info(about, to, picture.is_some()).into_bytes();
    // A phone has everything in one folder.
    let (program, beside) = if to == Target::Ios {
        let app = format!("Payload/{name}.app/");
        files.push((format!("{app}Info.plist"), info));
        files.push((
            format!("{app}PrivacyInfo.xcprivacy"),
            plist(PRIVACY).into_bytes(),
        ));
        if let Some(picture) = picture {
            for (icon, side) in [
                ("60x60@2x", 120),
                ("60x60@3x", 180),
                ("76x76@2x~ipad", 152),
                ("83.5x83.5@2x~ipad", 167),
                ("1024", 1024),
            ] {
                files.push((format!("{app}AppIcon{icon}.png"), solid(picture, side)?));
            }
        }
        (format!("{app}{PROGRAM}"), app)
    } else {
        let app = format!("{name}.app/Contents/");
        files.push((format!("{app}Info.plist"), info));
        let beside = format!("{app}Resources/");
        if let Some(picture) = picture {
            files.push((format!("{beside}icon.icns"), icns(picture)?));
        }
        (format!("{app}MacOS/{PROGRAM}"), beside)
    };
    if !parts.notices.is_empty() {
        files.push((format!("{beside}{NOTICES}"), parts.notices.to_vec()));
    }
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let small = plain().compression_method(CompressionMethod::Deflated);
    for (path, content) in files {
        zip.start_file(path, small).map_err(failed)?;
        copy(&mut &*content, &mut zip, goes_on)?;
    }
    zip.start_file(program, small.unix_permissions(0o755))
        .map_err(failed)?;
    copy(&mut parts.program, &mut zip, goes_on)?;
    let large = parts.game.metadata()?.len() >= u64::from(u32::MAX);
    zip.start_file(format!("{beside}{GAME}"), plain().large_file(large))
        .map_err(failed)?;
    copy(&mut parts.game, &mut zip, goes_on)?;
    let mut file = zip.finish().map_err(failed)?;
    file.flush()?;
    Ok(file.into_inner().map_err(io::IntoInnerError::into_error)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_three_numbers() {
        let made = ["1.2.3", "1.2-beta", "0", "2", "0.0.1", "x"].map(version);
        assert_eq!(made, ["1.2.3", "1.2.0", "0.0.0", "2.0.0", "0.0.1", "0.0.0"]);
    }
}
