//! icm-files: `uploads/`, `deliverables/` and `deliverables.yaml` of an epic.
//!
//! Every name that comes from the UI is checked as one plain path part, so no
//! call can leave the epic folder. Symlinks are never followed: a symlink is
//! not listed, not opened, not removed and not copied into the epic.
//! See `docs/API.md`.
use icm_core::workspace as ws;
use icm_core::{
    valid_file_name, Ctx, EpicFiles, Error, Event, EventKind, FileEntry, FileKind, FilePreview, Result, Upload,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A folder name for a kind.
fn kind_dir(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Deliverable => ws::DELIVERABLES,
        FileKind::Upload => ws::UPLOADS,
    }
}

/// The epic folder, when it exists.
fn epic_dir(ctx: &Ctx, epic: &str) -> Result<PathBuf> {
    let dir = ctx.epic_dir(epic)?;
    if !dir.is_dir() {
        return Err(Error::NotFound(format!("epic {epic}")));
    }
    Ok(dir)
}

/// A name from the UI: one visible path part.
fn check_name(name: &str) -> Result<()> {
    if !valid_file_name(name) || name.starts_with('.') {
        return Err(Error::Invalid(format!("bad file name: {name:?}")));
    }
    Ok(())
}

/// The path of a regular file in `kind`'s folder. Symlinks do not count.
fn regular_file(dir: &Path, kind: FileKind, name: &str) -> Result<PathBuf> {
    check_name(name)?;
    let p = dir.join(kind_dir(kind)).join(name);
    match fs::symlink_metadata(&p) {
        Ok(m) if m.is_file() => Ok(p),
        Ok(_) => Err(Error::Invalid(format!("not a regular file: {name}"))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(Error::NotFound(format!("{} {name}", kind.as_str()))),
        Err(e) => Err(e.into()),
    }
}

fn entry(dir: &Path, name: &str, purpose: String) -> Result<FileEntry> {
    let sz = fs::metadata(dir.join(ws::DELIVERABLES).join(name))?.len();
    Ok(FileEntry {
        n: name.to_string(),
        p: purpose,
        sz,
        d: ws::today(),
    })
}

/// The history line is best effort: the file work is already done.
fn log(dir: &Path, t: String, s: &str) {
    let _ = ws::append_history(
        dir,
        &Event {
            d: ws::today(),
            k: EventKind::File,
            t,
            s: s.into(),
            plan: false,
        },
    );
}

/// Deliverables (newest first) and uploads (newest first).
pub fn list_files(ctx: &Ctx, epic: &str) -> Result<EpicFiles> {
    ws::list_epic_files(&epic_dir(ctx, epic)?)
}

/// `a.pdf` -> `a (2).pdf`. A name without a dot gets the counter at the end.
fn numbered(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{} ({n}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({n})"),
    }
}

/// Copies one file to a free name in `uploads/`. `create_new` makes the
/// check and the claim of the name one step.
fn copy_free(src: &Path, uploads: &Path, deliverables: &Path, name: &str) -> Result<(String, u64)> {
    let mut n = 1;
    loop {
        let cand = if n == 1 { name.to_string() } else { numbered(name, n) };
        n += 1;
        if fs::symlink_metadata(deliverables.join(&cand)).is_ok() {
            continue;
        }
        let dest = uploads.join(&cand);
        let mut out = match fs::OpenOptions::new().write(true).create_new(true).open(&dest) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        let mut input = fs::File::open(src)?;
        return match io::copy(&mut input, &mut out).and_then(|sz| out.sync_all().map(|_| sz)) {
            Ok(sz) => Ok((cand, sz)),
            Err(e) => {
                drop(out);
                let _ = fs::remove_file(&dest);
                Err(e.into())
            }
        };
    }
}

/// Copies files into `uploads/` and adds one `file` event. All paths are
/// checked first: when one is bad, nothing is copied.
pub fn upload_files(ctx: &Ctx, epic: &str, paths: &[PathBuf]) -> Result<Vec<Upload>> {
    let dir = epic_dir(ctx, epic)?;
    if paths.is_empty() {
        return Err(Error::Invalid("no files".into()));
    }
    let mut names = Vec::with_capacity(paths.len());
    for p in paths {
        let shown = p.display();
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| Error::Invalid(format!("not a file: {shown}")))?;
        let md = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Error::NotFound(shown.to_string())),
            Err(e) => return Err(e.into()),
        };
        if md.file_type().is_symlink() {
            return Err(Error::Invalid(format!("{name} is a symlink")));
        }
        if !md.is_file() {
            return Err(Error::Invalid(format!("{name} is not a file")));
        }
        check_name(&name)?;
        names.push(name);
    }
    let up = dir.join(ws::UPLOADS);
    let del = dir.join(ws::DELIVERABLES);
    fs::create_dir_all(&up)?;
    let d = ws::today();
    let mut done: Vec<Upload> = Vec::with_capacity(paths.len());
    for (p, name) in paths.iter().zip(&names) {
        match copy_free(p, &up, &del, name) {
            Ok((n, sz)) => done.push(Upload { n, sz, d: d.clone() }),
            Err(e) => {
                for u in &done {
                    let _ = fs::remove_file(up.join(&u.n));
                }
                return Err(e);
            }
        }
    }
    let title = if done.len() == 1 {
        done[0].n.clone()
    } else {
        format!("{} files uploaded", done.len())
    };
    log(&dir, title, "Uploaded");
    Ok(done)
}

/// The largest image that `paste_image` takes.
pub const PASTE_LIMIT: usize = 20 * 1024 * 1024;

/// Standard base64 (RFC 4648) to bytes. Padding and line breaks are allowed.
fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\r' | b'\n' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// True when the bytes start like an image of this extension.
fn looks_like(ext: &str, b: &[u8]) -> bool {
    match ext {
        "png" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => b.starts_with(&[0xFF, 0xD8, 0xFF]),
        "gif" => b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a"),
        "webp" => b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP",
        _ => false,
    }
}

/// Saves a pasted image (base64) as `uploads/pasted-<date>-<time>.<ext>` and
/// adds one `file` event. `ext` is `png`, `jpg`, `gif` or `webp`, and the
/// bytes must be that kind of image.
pub fn paste_image(ctx: &Ctx, epic: &str, ext: &str, data: &str) -> Result<Upload> {
    let dir = epic_dir(ctx, epic)?;
    let ext = if ext == "jpeg" { "jpg" } else { ext };
    if !["png", "jpg", "gif", "webp"].contains(&ext) {
        return Err(Error::Invalid(format!("image type {ext:?}")));
    }
    if data.len() / 4 * 3 > PASTE_LIMIT + 3 {
        return Err(Error::Invalid("the image is larger than 20 MB".into()));
    }
    let bytes = unbase64(data).ok_or_else(|| Error::Invalid("bad image data".into()))?;
    if !looks_like(ext, &bytes) {
        return Err(Error::Invalid(format!("the data is not a {ext} image")));
    }
    let up = dir.join(ws::UPLOADS);
    let del = dir.join(ws::DELIVERABLES);
    fs::create_dir_all(&up)?;
    let name = chrono::Local::now().format("pasted-%Y-%m-%d-%H%M%S").to_string() + "." + ext;
    let mut n = 1;
    let dest_name = loop {
        let cand = if n == 1 { name.clone() } else { numbered(&name, n) };
        n += 1;
        if fs::symlink_metadata(del.join(&cand)).is_ok() {
            continue;
        }
        let dest = up.join(&cand);
        let mut out = match fs::OpenOptions::new().write(true).create_new(true).open(&dest) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = io::Write::write_all(&mut out, &bytes).and_then(|_| out.sync_all()) {
            drop(out);
            let _ = fs::remove_file(&dest);
            return Err(e.into());
        }
        break cand;
    };
    log(&dir, dest_name.clone(), "Pasted");
    Ok(Upload {
        n: dest_name,
        sz: bytes.len() as u64,
        d: ws::today(),
    })
}

/// Writes or clears one purpose in `deliverables.yaml`.
fn store_purpose(dir: &Path, name: &str, purpose: &str) -> Result<()> {
    let mut m = ws::read_purposes(dir)?;
    if purpose.is_empty() {
        m.remove(name);
    } else {
        m.insert(name.to_string(), purpose.to_string());
    }
    ws::write_purposes(dir, &m)
}

/// Moves `uploads/<name>` to `deliverables/<name>` and records its purpose.
pub fn make_deliverable(ctx: &Ctx, epic: &str, name: &str, purpose: &str) -> Result<FileEntry> {
    let dir = epic_dir(ctx, epic)?;
    let src = regular_file(&dir, FileKind::Upload, name)?;
    let dest_dir = dir.join(ws::DELIVERABLES);
    fs::create_dir_all(&dest_dir)?;
    let dest = dest_dir.join(name);
    // `hard_link` fails when the name is taken, so a deliverable is never overwritten.
    match fs::hard_link(&src, &dest) {
        Ok(()) => fs::remove_file(&src)?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(Error::Exists(name.to_string())),
        Err(_) => {
            if fs::symlink_metadata(&dest).is_ok() {
                return Err(Error::Exists(name.to_string()));
            }
            fs::rename(&src, &dest)?;
        }
    }
    let purpose = purpose.trim();
    store_purpose(&dir, name, purpose)?;
    log(&dir, name.to_string(), "Deliverable");
    entry(&dir, name, purpose.to_string())
}

/// Sets the purpose of a deliverable in `deliverables.yaml`. An empty text clears it.
pub fn set_purpose(ctx: &Ctx, epic: &str, name: &str, purpose: &str) -> Result<FileEntry> {
    let dir = epic_dir(ctx, epic)?;
    regular_file(&dir, FileKind::Deliverable, name)?;
    let purpose = purpose.trim();
    store_purpose(&dir, name, purpose)?;
    entry(&dir, name, purpose.to_string())
}

/// Deletes a deliverable (and its purpose) or an upload.
pub fn remove_file(ctx: &Ctx, epic: &str, kind: FileKind, name: &str) -> Result<()> {
    let dir = epic_dir(ctx, epic)?;
    let p = regular_file(&dir, kind, name)?;
    fs::remove_file(p)?;
    if kind == FileKind::Deliverable {
        store_purpose(&dir, name, "")?;
    }
    Ok(())
}

/// The checked absolute path of a file, for open and reveal.
pub fn file_path(ctx: &Ctx, epic: &str, kind: FileKind, name: &str) -> Result<PathBuf> {
    regular_file(&epic_dir(ctx, epic)?, kind, name)
}

/// The viewer shows at most this much text.
pub const TEXT_LIMIT: u64 = 512 * 1024;
/// The viewer shows images up to this size.
pub const IMAGE_LIMIT: u64 = 10 * 1024 * 1024;

/// The MIME type of an image the webview can show, from the extension.
fn image_mime(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => return None,
    })
}

/// Cuts UTF-8 bytes at the last full character. `None` when the bytes are
/// not text (a NUL byte, or bad UTF-8 before the cut).
fn as_text(bytes: &[u8], cut: bool) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Some(s.to_string()),
        // A cut can split one character: at most 3 bytes are left over.
        Err(e) if cut && e.error_len().is_none() && bytes.len() - e.valid_up_to() < 4 => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

/// Reads a file for the in-app viewer: text (cut at `TEXT_LIMIT`), an image
/// as a `data:` URL, or `other` with no body.
pub fn read_file(ctx: &Ctx, epic: &str, kind: FileKind, name: &str) -> Result<FilePreview> {
    use std::io::Read;
    let p = regular_file(&epic_dir(ctx, epic)?, kind, name)?;
    let sz = fs::metadata(&p)?.len();
    let mut out = FilePreview {
        n: name.to_string(),
        sz,
        kind: "other".into(),
        body: String::new(),
        cut: false,
    };
    if let Some(mime) = image_mime(name) {
        if sz <= IMAGE_LIMIT {
            out.kind = "image".into();
            out.body = format!("data:{mime};base64,{}", icm_core::base64(&fs::read(&p)?));
        }
        return Ok(out);
    }
    let mut buf = Vec::new();
    fs::File::open(&p)?.take(TEXT_LIMIT).read_to_end(&mut buf)?;
    let cut = sz > buf.len() as u64;
    if let Some(text) = as_text(&buf, cut) {
        out.kind = "text".into();
        out.body = text;
        out.cut = cut;
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
