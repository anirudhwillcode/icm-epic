//! icm-files: `uploads/`, `deliverables/` and `deliverables.yaml` of an epic.
//!
//! Every name that comes from the UI is checked as one plain path part, so no
//! call can leave the epic folder. Symlinks are never followed: a symlink is
//! not listed, not opened, not removed and not copied into the epic.
//! See `docs/API.md`.
use icm_core::workspace as ws;
use icm_core::{valid_file_name, Ctx, EpicFiles, Error, Event, EventKind, FileEntry, FileKind, Result, Upload};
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

#[cfg(test)]
mod tests;
