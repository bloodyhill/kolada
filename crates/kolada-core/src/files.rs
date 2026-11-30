//! Files written where the user picks, or put on the clipboard as files:
//! never over one already there.

use std::path::{Path, PathBuf};

/// Where `name` can go in `dir` without overwriting anything: as it is,
/// else with " (2)", " (3)"… before its extension.
pub fn unique(dir: &Path, name: &str) -> PathBuf {
    let name = clean(name);
    let first = dir.join(&name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// The furthest into a file its `ftyp` box's brands are read.
const BRANDS_MOST: usize = 256;

/// A picture's type from its first bytes, as its usual extension: None if
/// they are not a picture's.
pub fn picture_ext_of(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [b'B', b'M', ..] => "bmp",
        [b'I', b'I', 0x2A, 0x00, ..] | [b'M', b'M', 0x00, 0x2A, ..] => "tiff",
        [a, b, c, d, b'f', b't', b'y', b'p', _, _, _, _, ..] => {
            // Its major brand, then the compatible ones its box lists: an
            // AVIF often leads with `mif1`, as a HEIC may, and says `avif`
            // after it.
            // The box's own size, within its first 256 bytes whatever it
            // claims: a made-up size never walks the whole file.
            let end = (u32::from_be_bytes([*a, *b, *c, *d]) as usize).clamp(12, bytes.len().min(BRANDS_MOST));
            let brands: Vec<&[u8]> = std::iter::once(&bytes[8..12]).chain(bytes.get(16..end).unwrap_or(&[]).chunks_exact(4)).collect();
            if brands.iter().any(|b| matches!(*b, b"avif" | b"avis")) {
                "avif"
            } else if brands.iter().any(|b| matches!(*b, b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1")) {
                "heic"
            } else {
                return None;
            }
        }
        _ => return None,
    })
}

/// A picture's usual extension from its type (`image/jpeg`): None for
/// what isn't a picture.
pub fn picture_ext_for(mime: &str) -> Option<&'static str> {
    Some(match mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" | "image/pjpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" | "image/x-bmp" => "bmp",
        "image/tiff" => "tiff",
        "image/heic" | "image/heif" => "heic",
        "image/avif" => "avif",
        _ => return None,
    })
}

/// Whether `ext` (lower case) names the type whose usual extension is `of`.
fn same_type(ext: &str, of: &str) -> bool {
    ext == of
        || matches!((of, ext), ("jpg", "jpeg" | "jpe" | "jfif") | ("tiff", "tif") | ("heic", "heif") | ("bmp", "dib"))
}

/// The extensions that say a file is a picture.
const PICTURE_EXTS: [&str; 15] = ["png", "jpg", "jpeg", "jpe", "jfif", "gif", "webp", "bmp", "dib", "tif", "tiff", "heic", "heif", "avif", "svg"];

/// `name` ending in the extension of the picture type `ext`: kept when it
/// already says that type (`.jpeg` for a JPEG too); a picture extension
/// that says another type, put right; else `ext` added after the whole
/// name ("Picture" is "Picture.png", "Screenshot 12.30" is
/// "Screenshot 12.30.png"), so the OS knows what it opens. One with no
/// name of its own ("", ".", ".png", "png") is "Picture.png".
fn with_ext(name: &str, ext: &str) -> String {
    let (stem, own) = match name.rsplit_once('.') {
        Some((s, e)) => (s, e.to_ascii_lowercase()),
        None => (name, String::new()),
    };
    let base = stem.rsplit(['/', '\\']).next().unwrap_or(stem);
    let bare = base.trim().trim_matches('.').trim();
    // After a leading dot, words that are no extension are its name.
    let named_after_dot = bare.is_empty() && !own.trim().is_empty() && !PICTURE_EXTS.contains(&own.trim());
    if !named_after_dot && (bare.is_empty() || (own.is_empty() && PICTURE_EXTS.contains(&bare.to_ascii_lowercase().as_str()))) {
        return format!("{}Picture.{ext}", &stem[..stem.len() - base.len()]);
    }
    if same_type(&own, ext) {
        name.to_string()
    } else if PICTURE_EXTS.contains(&own.as_str()) {
        format!("{stem}.{ext}")
    } else {
        format!("{name}.{ext}")
    }
}

/// A picture's file name as Kolada writes or hands it on: with the
/// extension its bytes say it is (their first bytes), however it was named
/// (a beamed "Picture", a page's "image?id=7"). A name for what isn't a
/// picture is kept.
pub fn picture_named(name: &str, bytes: &[u8]) -> String {
    match picture_ext_of(bytes) {
        Some(ext) => with_ext(name, ext),
        None => name.to_string(),
    }
}

/// A picture's file name with the extension of its type `mime`, for a
/// picture whose bytes are not here yet: a picture extension it has is
/// trusted (its bytes, once here, settle it: `picture_named`); without
/// one, its type's is added.
pub fn picture_named_as(name: &str, mime: &str) -> String {
    let own = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match picture_ext_for(mime) {
        Some(ext) if !PICTURE_EXTS.contains(&own.as_str()) => with_ext(name, ext),
        _ => name.to_string(),
    }
}

/// Each of `files` (a name and its bytes) written into `dir`, none over
/// another, each picture named with its right extension
/// (`picture_named`): where each went, in order.
pub fn save_all(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut out = Vec::with_capacity(files.len());
    for (name, bytes) in files {
        let to = unique(dir, &picture_named(&clean(name), bytes));
        std::fs::write(&to, bytes)?;
        out.push(to);
    }
    Ok(out)
}

/// Pictures to put on the clipboard as files: written fresh into `dir`
/// (Kolada's own folder for copies, never the vault), last time's gone.
/// Where each is, in order.
pub fn copies(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<Vec<PathBuf>> {
    let _ = std::fs::remove_dir_all(dir);
    save_all(dir, files)
}

/// A file name as it may be written: no folders, nothing a file system
/// refuses; "Picture" if nothing is left.
fn clean(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let s: String = base.chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "Picture".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F'];

    /// A picture Kolada writes or hands on is named for what it is, from
    /// its first bytes (or its type, before they come), whatever name it
    /// came with: a beamed "Picture" never reaches the OS without an
    /// extension (Windows asked which app should open it, in 0.5.0).
    #[test]
    fn a_picture_keeps_its_right_extension() {
        assert_eq!(picture_named("Picture", PNG), "Picture.png");
        assert_eq!(picture_named("Picture", JPEG), "Picture.jpg");
        assert_eq!(picture_named("IMG_4410.JPEG", JPEG), "IMG_4410.JPEG", "a name that says it already is kept");
        assert_eq!(picture_named("shot.png", JPEG), "shot.jpg", "a picture extension that lies is put right");
        assert_eq!(picture_named("Screenshot 12.30", PNG), "Screenshot 12.30.png");
        assert_eq!(picture_named("image?id=7", PNG), "image?id=7.png");
        assert_eq!(picture_named("notes.txt", b"hello"), "notes.txt", "not a picture: as it was");
        let webp = [b"RIFF".as_slice(), &[0; 4], b"WEBPVP8 "].concat();
        let heic = [&[0, 0, 0, 0x18][..], b"ftypheic", &[0; 4]].concat();
        for (bytes, ext) in [(&b"GIF89a.."[..], "gif"), (&webp[..], "webp"), (&b"BM......"[..], "bmp"), (&b"II*\0...."[..], "tiff"), (&heic[..], "heic")] {
            assert_eq!(picture_ext_of(bytes), Some(ext));
        }
        assert_eq!(picture_named_as("Picture", "image/jpeg"), "Picture.jpg");
        assert_eq!(picture_named_as("Photo.heif", "image/heic"), "Photo.heif");
        assert_eq!(picture_named_as("shot.png", "image/jpeg"), "shot.png", "its own picture extension is trusted until its bytes come");
        assert_eq!(picture_named_as("Picture", "application/octet-stream"), "Picture");
        // Saved or copied as files: each with its extension.
        let dir = std::env::temp_dir().join(format!("kolada-picture-names-{}", std::process::id()));
        let went = copies(&dir, &[("Picture".into(), PNG.to_vec()), ("Picture".into(), JPEG.to_vec()), ("".into(), PNG.to_vec())]).unwrap();
        let names: Vec<String> = went.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["Picture.png", "Picture.jpg", "Picture (2).png"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A picture with no name of its own (empty, dots, or only an
    /// extension) is "Picture" with its extension: never ".png" or
    /// "png.png", saved or copied either.
    #[test]
    fn a_picture_with_no_name_is_called_picture() {
        for name in ["", ".", "..", ".png", ".jpg", "png", " . "] {
            assert_eq!(picture_named(name, PNG), "Picture.png", "{name:?}");
            assert_eq!(picture_named_as(name, "image/png"), "Picture.png", "{name:?}");
        }
        assert_eq!(picture_named("maps/.png", PNG), "maps/Picture.png", "its folder kept");
        assert_eq!(picture_named(".hidden cat", PNG), ".hidden cat.png", "a name after the dot is a name");
        let dir = std::env::temp_dir().join(format!("kolada-no-name-{}", std::process::id()));
        let went = copies(&dir, &[(".png".into(), PNG.to_vec()), ("".into(), JPEG.to_vec()), ("a.png/".into(), PNG.to_vec()), ("shots/.jpg".into(), JPEG.to_vec())]).unwrap();
        let names: Vec<String> = went.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["Picture.png", "Picture.jpg", "Picture (2).png", "Picture (2).jpg"], "a folder's name ending in a slash is no name either");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An AVIF often leads with the `mif1` brand a HEIC may have, and says
    /// `avif` among its compatible brands: it is an AVIF. A HEIC says none.
    #[test]
    fn an_avif_is_told_from_a_heic_by_its_brands() {
        let ftyp = |major: &[u8], compatible: &[&[u8]]| {
            let size = 16 + 4 * compatible.len() as u32;
            [&size.to_be_bytes()[..], b"ftyp", major, &[0, 0, 0, 0], &compatible.concat(), &[0; 8]].concat()
        };
        assert_eq!(picture_ext_of(&ftyp(b"mif1", &[b"mif1", b"miaf", b"avif"])), Some("avif"));
        assert_eq!(picture_ext_of(&ftyp(b"avif", &[b"mif1"])), Some("avif"));
        assert_eq!(picture_ext_of(&ftyp(b"mif1", &[b"mif1", b"heic"])), Some("heic"));
        assert_eq!(picture_ext_of(&ftyp(b"heic", &[])), Some("heic"));
        assert_eq!(picture_ext_of(&ftyp(b"isom", &[b"mp41"])), None, "a video is not a picture");
        assert_eq!(picture_named("Picture", &ftyp(b"mif1", &[b"avif"])), "Picture.avif");
        // A box claiming to be huge is read in its first 256 bytes only: a
        // brand past them doesn't count.
        let mut long = [&u32::MAX.to_be_bytes()[..], b"ftypmif1", &[0, 0, 0, 0]].concat();
        long.extend(std::iter::repeat_n(b"mif1".as_slice(), 2000).flatten());
        long.extend_from_slice(b"avif");
        assert_eq!(picture_ext_of(&long), Some("heic"));
        let near = [&u32::MAX.to_be_bytes()[..], b"ftypmif1", &[0, 0, 0, 0], b"avif", &[0; 4000]].concat();
        assert_eq!(picture_ext_of(&near), Some("avif"));
    }

    /// Saving all never overwrites: a name already there, or twice among
    /// them, gets " (2)", " (3)"; folders in a name never lead out.
    #[test]
    fn saving_all_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("kolada-save-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("IMG_1.jpg"), b"old").unwrap();
        let files = vec![("IMG_1.jpg".to_string(), b"a".to_vec()), ("IMG_1.jpg".to_string(), b"b".to_vec()), ("../up.png".to_string(), b"c".to_vec()), ("".to_string(), b"d".to_vec())];
        let went = save_all(&dir, &files).unwrap();
        let names: Vec<String> = went.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["IMG_1 (2).jpg", "IMG_1 (3).jpg", "up.png", "Picture"]);
        assert_eq!(std::fs::read(dir.join("IMG_1.jpg")).unwrap(), b"old", "never overwritten");
        assert!(went.iter().all(|p| p.parent() == Some(dir.as_path())));
        // Copies: only these, each once, last time's gone.
        let copied = dir.join("copied");
        copies(&copied, &[("a.png".into(), b"1".to_vec())]).unwrap();
        let now = copies(&copied, &[("b.png".into(), b"2".to_vec()), ("b.png".into(), b"3".to_vec())]).unwrap();
        let mut left: Vec<String> = std::fs::read_dir(&copied).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, vec!["b (2).png", "b.png"]);
        assert_eq!(now.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
