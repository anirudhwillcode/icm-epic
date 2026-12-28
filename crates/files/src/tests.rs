use super::*;
use icm_core::{noop_sink, workspace as ws, Config, EventKind};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

struct Fx {
    _root: TempDir,
    src: TempDir,
    ctx: Ctx,
    dir: PathBuf,
}

fn fx() -> Fx {
    let root = tempfile::tempdir().unwrap();
    let cfg = Config {
        root: root.path().to_path_buf(),
        home: root.path().join("home"),
        ..Config::default()
    };
    let ctx = Ctx::new(cfg, noop_sink());
    let e = icm_core::epics::create_epic(&ctx, "Demo", None, &[]).unwrap();
    let dir = ctx.epic_dir(&e.id).unwrap();
    Fx {
        _root: root,
        src: tempfile::tempdir().unwrap(),
        ctx,
        dir,
    }
}

impl Fx {
    fn id(&self) -> String {
        self.dir.file_name().unwrap().to_string_lossy().into_owned()
    }
    fn src_file(&self, name: &str, body: &str) -> PathBuf {
        let p = self.src.path().join(name);
        fs::write(&p, body).unwrap();
        p
    }
    fn up(&self, paths: &[PathBuf]) -> Result<Vec<Upload>> {
        upload_files(&self.ctx, &self.id(), paths)
    }
    fn events(&self) -> Vec<icm_core::Event> {
        ws::read_history(&self.dir).unwrap()
    }
    fn file_events(&self) -> Vec<icm_core::Event> {
        self.events().into_iter().filter(|e| e.k == EventKind::File).collect()
    }
    fn names(&self, d: &str) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(self.dir.join(d))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }
}

#[test]
fn list_files_of_a_new_epic_is_empty() {
    let f = fx();
    let l = list_files(&f.ctx, &f.id()).unwrap();
    assert!(l.files.is_empty() && l.uploads.is_empty());
}

#[test]
fn list_files_unknown_epic_is_not_found() {
    let f = fx();
    assert!(matches!(list_files(&f.ctx, "nope"), Err(Error::NotFound(_))));
}

#[test]
fn list_files_bad_epic_id_is_invalid() {
    let f = fx();
    assert!(matches!(list_files(&f.ctx, "../x"), Err(Error::Invalid(_))));
}

#[test]
fn upload_copies_and_keeps_the_source() {
    let f = fx();
    let p = f.src_file("spec.pdf", "hello");
    let r = f.up(std::slice::from_ref(&p)).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].n.as_str(), r[0].sz), ("spec.pdf", 5));
    assert_eq!(r[0].d, ws::today());
    assert!(p.exists(), "source stays");
    assert_eq!(fs::read_to_string(f.dir.join("uploads/spec.pdf")).unwrap(), "hello");
}

#[test]
fn upload_dedups_with_a_counter_before_the_extension() {
    let f = fx();
    let p = f.src_file("a.pdf", "1");
    let n: Vec<_> = (0..3)
        .map(|_| f.up(std::slice::from_ref(&p)).unwrap().remove(0).n)
        .collect();
    assert_eq!(n, ["a.pdf", "a (2).pdf", "a (3).pdf"]);
}

#[test]
fn upload_dedups_without_extension() {
    let f = fx();
    let p = f.src_file("README", "1");
    f.up(std::slice::from_ref(&p)).unwrap();
    assert_eq!(f.up(&[p]).unwrap()[0].n, "README (2)");
}

#[test]
fn upload_dedups_against_deliverables_too() {
    let f = fx();
    fs::write(f.dir.join("deliverables/a.pdf"), "d").unwrap();
    let p = f.src_file("a.pdf", "1");
    assert_eq!(f.up(&[p]).unwrap()[0].n, "a (2).pdf");
}

#[test]
fn upload_same_name_twice_in_one_call() {
    let f = fx();
    let a = f.src_file("x.txt", "1");
    let other = tempfile::tempdir().unwrap();
    let b = other.path().join("x.txt");
    fs::write(&b, "22").unwrap();
    let r = f.up(&[a, b]).unwrap();
    assert_eq!(
        r.iter().map(|u| u.n.as_str()).collect::<Vec<_>>(),
        ["x.txt", "x (2).txt"]
    );
}

#[test]
fn upload_rejects_a_directory_and_copies_nothing() {
    let f = fx();
    let ok = f.src_file("ok.txt", "1");
    let d = f.src.path().join("folder");
    fs::create_dir(&d).unwrap();
    let e = f.up(&[ok, d]).unwrap_err();
    assert!(matches!(e, Error::Invalid(m) if m.contains("folder")));
    assert!(f.names("uploads").is_empty(), "all or nothing");
    assert_eq!(f.events().len(), 2, "no file event");
}

#[test]
fn upload_rejects_a_missing_file() {
    let f = fx();
    let e = f.up(&[f.src.path().join("ghost.txt")]).unwrap_err();
    assert!(matches!(e, Error::NotFound(_)));
}

#[cfg(unix)]
#[test]
fn upload_rejects_a_symlink() {
    let f = fx();
    let secret = f.src_file("secret", "key");
    let link = f.src.path().join("link.txt");
    std::os::unix::fs::symlink(&secret, &link).unwrap();
    let e = f.up(&[link]).unwrap_err();
    assert!(matches!(e, Error::Invalid(m) if m.contains("symlink")));
    assert!(f.names("uploads").is_empty());
}

#[test]
fn upload_rejects_empty_list_and_empty_path() {
    let f = fx();
    assert!(matches!(f.up(&[]), Err(Error::Invalid(_))));
    assert!(f.up(&[PathBuf::new()]).is_err());
    assert!(f.up(&[PathBuf::from("/")]).is_err());
}

#[test]
fn upload_rejects_a_hidden_file() {
    let f = fx();
    let p = f.src_file(".env", "x");
    assert!(matches!(f.up(&[p]), Err(Error::Invalid(_))));
}

#[test]
fn upload_keeps_unicode_and_odd_names() {
    let f = fx();
    let p = f.src_file("Übersicht 📊 (final) 'q'.txt", "ü");
    let r = f.up(&[p]).unwrap();
    assert_eq!(r[0].n, "Übersicht 📊 (final) 'q'.txt");
    assert_eq!(r[0].sz, 2);
}

#[test]
fn upload_empty_file_works() {
    let f = fx();
    let p = f.src_file("empty", "");
    assert_eq!(f.up(&[p]).unwrap()[0].sz, 0);
}

#[test]
fn upload_into_an_unknown_epic_is_not_found() {
    let f = fx();
    let p = f.src_file("a", "1");
    assert!(matches!(upload_files(&f.ctx, "nope", &[p]), Err(Error::NotFound(_))));
}

#[test]
fn upload_recreates_a_missing_uploads_folder() {
    let f = fx();
    fs::remove_dir(f.dir.join("uploads")).unwrap();
    let p = f.src_file("a", "1");
    assert_eq!(f.up(&[p]).unwrap().len(), 1);
}

#[test]
fn upload_adds_one_file_event_with_the_name() {
    let f = fx();
    let p = f.src_file("spec.pdf", "1");
    f.up(&[p]).unwrap();
    let ev = f.file_events().pop().unwrap();
    assert_eq!(
        (ev.k, ev.t.as_str(), ev.s.as_str()),
        (EventKind::File, "spec.pdf", "Uploaded")
    );
    assert_eq!(ev.d, ws::today());
    assert!(!ev.plan);
}

#[test]
fn upload_many_adds_one_event_with_a_count() {
    let f = fx();
    let a = f.src_file("a", "1");
    let b = f.src_file("b", "1");
    let before = f.events().len();
    f.up(&[a, b]).unwrap();
    assert_eq!(f.events().len(), before + 1);
    let ev = f.file_events();
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].t, "2 files uploaded");
}

#[test]
fn list_shows_uploads_newest_first_with_size_and_date() {
    let f = fx();
    f.up(&[f.src_file("a", "1")]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    f.up(&[f.src_file("b", "22")]).unwrap();
    let l = list_files(&f.ctx, &f.id()).unwrap();
    assert_eq!(l.uploads.iter().map(|u| u.n.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(l.uploads[0].sz, 2);
    assert_eq!(l.uploads[0].d, ws::today());
}

/* ---- make_deliverable ---- */

fn with_upload(f: &Fx, name: &str) {
    f.up(&[f.src_file(name, "data")]).unwrap();
}

#[test]
fn make_deliverable_moves_and_records_the_purpose() {
    let f = fx();
    with_upload(&f, "r.pdf");
    let e = make_deliverable(&f.ctx, &f.id(), "r.pdf", "  For the client  ").unwrap();
    assert_eq!((e.n.as_str(), e.p.as_str(), e.sz), ("r.pdf", "For the client", 4));
    assert!(!f.dir.join("uploads/r.pdf").exists());
    assert!(f.dir.join("deliverables/r.pdf").exists());
    assert_eq!(ws::read_purposes(&f.dir).unwrap()["r.pdf"], "For the client");
    let l = list_files(&f.ctx, &f.id()).unwrap();
    assert_eq!(l.files[0].p, "For the client");
    assert!(l.uploads.is_empty());
}

#[test]
fn make_deliverable_adds_a_deliverable_event() {
    let f = fx();
    with_upload(&f, "r.pdf");
    make_deliverable(&f.ctx, &f.id(), "r.pdf", "").unwrap();
    let ev = f.file_events().pop().unwrap();
    assert_eq!(
        (ev.k, ev.t.as_str(), ev.s.as_str()),
        (EventKind::File, "r.pdf", "Deliverable")
    );
}

#[test]
fn make_deliverable_allows_an_empty_purpose() {
    let f = fx();
    with_upload(&f, "r.pdf");
    let e = make_deliverable(&f.ctx, &f.id(), "r.pdf", "").unwrap();
    assert_eq!(e.p, "");
    assert!(!ws::read_purposes(&f.dir).unwrap().contains_key("r.pdf"));
}

#[test]
fn make_deliverable_keeps_other_purposes_and_special_characters() {
    let f = fx();
    with_upload(&f, "a.pdf");
    with_upload(&f, "b.pdf");
    make_deliverable(&f.ctx, &f.id(), "a.pdf", "first: \"x\" # y").unwrap();
    make_deliverable(&f.ctx, &f.id(), "b.pdf", "second").unwrap();
    let m = ws::read_purposes(&f.dir).unwrap();
    assert_eq!(m["a.pdf"], "first: \"x\" # y");
    assert_eq!(m["b.pdf"], "second");
}

#[test]
fn make_deliverable_missing_upload_is_not_found() {
    let f = fx();
    assert!(matches!(
        make_deliverable(&f.ctx, &f.id(), "ghost", "x"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn make_deliverable_refuses_to_overwrite() {
    let f = fx();
    with_upload(&f, "r.pdf");
    fs::write(f.dir.join("deliverables/r.pdf"), "old").unwrap();
    let e = make_deliverable(&f.ctx, &f.id(), "r.pdf", "").unwrap_err();
    assert!(matches!(e, Error::Exists(_)));
    assert_eq!(fs::read_to_string(f.dir.join("deliverables/r.pdf")).unwrap(), "old");
    assert!(f.dir.join("uploads/r.pdf").exists());
}

#[test]
fn make_deliverable_recreates_a_missing_deliverables_folder() {
    let f = fx();
    with_upload(&f, "r.pdf");
    fs::remove_dir(f.dir.join("deliverables")).unwrap();
    assert!(make_deliverable(&f.ctx, &f.id(), "r.pdf", "").is_ok());
}

/* ---- set_purpose ---- */

#[test]
fn set_purpose_updates_and_clears() {
    let f = fx();
    with_upload(&f, "r.pdf");
    make_deliverable(&f.ctx, &f.id(), "r.pdf", "old").unwrap();
    let e = set_purpose(&f.ctx, &f.id(), "r.pdf", " new ").unwrap();
    assert_eq!(e.p, "new");
    assert_eq!(ws::read_purposes(&f.dir).unwrap()["r.pdf"], "new");
    let e = set_purpose(&f.ctx, &f.id(), "r.pdf", "  ").unwrap();
    assert_eq!(e.p, "");
    assert!(ws::read_purposes(&f.dir).unwrap().is_empty());
}

#[test]
fn set_purpose_on_an_unknown_file_is_not_found() {
    let f = fx();
    assert!(matches!(
        set_purpose(&f.ctx, &f.id(), "x", "p"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn set_purpose_does_not_work_on_an_upload() {
    let f = fx();
    with_upload(&f, "r.pdf");
    assert!(matches!(
        set_purpose(&f.ctx, &f.id(), "r.pdf", "p"),
        Err(Error::NotFound(_))
    ));
}

/* ---- remove_file ---- */

#[test]
fn remove_upload_deletes_the_file() {
    let f = fx();
    with_upload(&f, "r.pdf");
    remove_file(&f.ctx, &f.id(), FileKind::Upload, "r.pdf").unwrap();
    assert!(f.names("uploads").is_empty());
}

#[test]
fn remove_deliverable_deletes_file_and_purpose() {
    let f = fx();
    with_upload(&f, "r.pdf");
    with_upload(&f, "k.pdf");
    make_deliverable(&f.ctx, &f.id(), "r.pdf", "p").unwrap();
    make_deliverable(&f.ctx, &f.id(), "k.pdf", "keep").unwrap();
    remove_file(&f.ctx, &f.id(), FileKind::Deliverable, "r.pdf").unwrap();
    assert_eq!(f.names("deliverables"), ["k.pdf"]);
    let m = ws::read_purposes(&f.dir).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m["k.pdf"], "keep");
}

#[test]
fn remove_unknown_file_is_not_found_and_kind_matters() {
    let f = fx();
    with_upload(&f, "r.pdf");
    assert!(matches!(
        remove_file(&f.ctx, &f.id(), FileKind::Deliverable, "r.pdf"),
        Err(Error::NotFound(_))
    ));
    assert!(f.dir.join("uploads/r.pdf").exists());
}

#[test]
fn remove_does_not_delete_a_folder() {
    let f = fx();
    fs::create_dir(f.dir.join("uploads/sub")).unwrap();
    assert!(remove_file(&f.ctx, &f.id(), FileKind::Upload, "sub").is_err());
    assert!(f.dir.join("uploads/sub").exists());
}

/* ---- file_path and name safety ---- */

#[test]
fn file_path_returns_the_checked_path() {
    let f = fx();
    with_upload(&f, "r.pdf");
    let p = file_path(&f.ctx, &f.id(), FileKind::Upload, "r.pdf").unwrap();
    assert_eq!(p, f.dir.join("uploads/r.pdf"));
    assert!(matches!(
        file_path(&f.ctx, &f.id(), FileKind::Deliverable, "r.pdf"),
        Err(Error::NotFound(_))
    ));
}

#[cfg(unix)]
#[test]
fn file_path_refuses_a_symlink_inside_the_epic() {
    let f = fx();
    let secret = f.src_file("secret", "k");
    std::os::unix::fs::symlink(&secret, f.dir.join("uploads/l")).unwrap();
    assert!(file_path(&f.ctx, &f.id(), FileKind::Upload, "l").is_err());
    assert!(remove_file(&f.ctx, &f.id(), FileKind::Upload, "l").is_err());
    assert!(secret.exists());
}

const BAD: &[&str] = &[
    "",
    ".",
    "..",
    "../x",
    "a/b",
    "a\\b",
    "/etc/passwd",
    "..\\x",
    "x\0y",
    ".hidden",
    "a/../b",
];

#[test]
fn every_name_taking_function_rejects_unsafe_names() {
    let f = fx();
    fs::write(f.dir.join("outside.txt"), "keep").unwrap();
    for bad in BAD {
        let id = f.id();
        assert!(
            matches!(make_deliverable(&f.ctx, &id, bad, ""), Err(Error::Invalid(_))),
            "make {bad:?}"
        );
        assert!(
            matches!(set_purpose(&f.ctx, &id, bad, "p"), Err(Error::Invalid(_))),
            "set {bad:?}"
        );
        for k in [FileKind::Upload, FileKind::Deliverable] {
            assert!(
                matches!(remove_file(&f.ctx, &id, k, bad), Err(Error::Invalid(_))),
                "rm {bad:?}"
            );
            assert!(
                matches!(file_path(&f.ctx, &id, k, bad), Err(Error::Invalid(_))),
                "path {bad:?}"
            );
        }
    }
    assert!(f.dir.join("outside.txt").exists());
    assert!(Path::new(&f.dir).join("epic.yaml").exists());
}

#[test]
fn unsafe_epic_ids_are_rejected() {
    let f = fx();
    for id in ["..", "../x", "a/b", ""] {
        assert!(matches!(
            remove_file(&f.ctx, id, FileKind::Upload, "x"),
            Err(Error::Invalid(_))
        ));
    }
}

#[test]
fn large_batch_of_files() {
    let f = fx();
    let paths: Vec<_> = (0..300).map(|i| f.src_file(&format!("f{i}.txt"), "x")).collect();
    let r = f.up(&paths).unwrap();
    assert_eq!(r.len(), 300);
    assert_eq!(list_files(&f.ctx, &f.id()).unwrap().uploads.len(), 300);
}

#[test]
fn unbase64_reads_what_base64_writes() {
    let cases: [&[u8]; 5] = [b"", b"a", b"ab", b"abc", b"\x89PNG\r\n\x1a\n\0\xff"];
    for b in cases {
        assert_eq!(unbase64(&icm_core::base64(b)).unwrap(), b);
    }
    assert!(unbase64("ab$c").is_none());
}

#[test]
fn paste_image_saves_an_upload_and_an_event() {
    let f = fx();
    let png = icm_core::base64(b"\x89PNG\r\n\x1a\nrest");
    let a = paste_image(&f.ctx, &f.id(), "png", &png).unwrap();
    let b = paste_image(&f.ctx, &f.id(), "png", &png).unwrap();
    assert!(a.n.starts_with("pasted-") && a.n.ends_with(".png"), "{}", a.n);
    assert_ne!(a.n, b.n, "a second paste in the same second gets a number");
    assert_eq!(a.sz, 12);
    assert_eq!(
        fs::read(f.dir.join("uploads").join(&a.n)).unwrap(),
        b"\x89PNG\r\n\x1a\nrest"
    );
    assert_eq!(f.file_events().last().unwrap().s, "Pasted");
    let jpg = icm_core::base64(&[0xFF, 0xD8, 0xFF, 0xE0]);
    assert!(paste_image(&f.ctx, &f.id(), "jpeg", &jpg).unwrap().n.ends_with(".jpg"));
}

#[test]
fn paste_image_refuses_bad_input() {
    let f = fx();
    let png = icm_core::base64(b"\x89PNG\r\n\x1a\nrest");
    for (ext, data) in [
        ("svg", png.as_str()),
        ("../x", png.as_str()),
        ("png", "%%%"),
        ("gif", png.as_str()),
    ] {
        assert!(
            matches!(paste_image(&f.ctx, &f.id(), ext, data), Err(Error::Invalid(_))),
            "{ext}"
        );
    }
    assert!(matches!(
        paste_image(&f.ctx, "nope", "png", &png),
        Err(Error::NotFound(_))
    ));
}

fn put(f: &Fx, kind: &str, name: &str, body: &[u8]) {
    fs::create_dir_all(f.dir.join(kind)).unwrap();
    fs::write(f.dir.join(kind).join(name), body).unwrap();
}

#[test]
fn read_file_returns_text() {
    let f = fx();
    put(&f, "deliverables", "plan.md", "# Plan\n- Übersicht 📊\n".as_bytes());
    let r = read_file(&f.ctx, &f.id(), FileKind::Deliverable, "plan.md").unwrap();
    assert_eq!(r.kind, "text");
    assert_eq!(r.body, "# Plan\n- Übersicht 📊\n");
    assert_eq!(r.sz, r.body.len() as u64);
    assert!(!r.cut);
}

#[test]
fn read_file_cuts_long_text_at_a_full_character() {
    let f = fx();
    let mut body = vec![b'a'; TEXT_LIMIT as usize - 1];
    body.extend("é and more".as_bytes());
    put(&f, "uploads", "long.txt", &body);
    let r = read_file(&f.ctx, &f.id(), FileKind::Upload, "long.txt").unwrap();
    assert_eq!(r.kind, "text");
    assert!(r.cut);
    assert_eq!(r.body.len(), TEXT_LIMIT as usize - 1);
}

#[test]
fn read_file_returns_an_image_as_a_data_url() {
    let f = fx();
    put(&f, "uploads", "dot.PNG", b"\x89PNG\r\n");
    let r = read_file(&f.ctx, &f.id(), FileKind::Upload, "dot.PNG").unwrap();
    assert_eq!(r.kind, "image");
    assert_eq!(r.body, "data:image/png;base64,iVBORw0K");
}

#[test]
fn read_file_gives_other_for_binary_data() {
    let f = fx();
    put(&f, "uploads", "a.bin", b"ab\0cd");
    put(&f, "uploads", "b.pdf", b"%PDF-1.7 \xff\xfe");
    for n in ["a.bin", "b.pdf"] {
        let r = read_file(&f.ctx, &f.id(), FileKind::Upload, n).unwrap();
        assert_eq!((r.kind.as_str(), r.body.as_str()), ("other", ""), "{n}");
    }
}

#[test]
fn read_file_checks_the_name_and_the_kind() {
    let f = fx();
    put(&f, "uploads", "a.txt", b"x");
    assert!(matches!(
        read_file(&f.ctx, &f.id(), FileKind::Deliverable, "a.txt"),
        Err(Error::NotFound(_))
    ));
    for bad in BAD {
        assert!(matches!(
            read_file(&f.ctx, &f.id(), FileKind::Upload, bad),
            Err(Error::Invalid(_))
        ));
    }
}

#[cfg(unix)]
#[test]
fn read_file_refuses_a_symlink() {
    let f = fx();
    let secret = f.src_file("secret", "k");
    std::os::unix::fs::symlink(&secret, f.dir.join("uploads/l")).unwrap();
    assert!(read_file(&f.ctx, &f.id(), FileKind::Upload, "l").is_err());
}
