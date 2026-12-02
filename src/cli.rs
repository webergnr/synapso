//! `synapso <file|folder>` from a terminal, as `zed <file>`: the terminal
//! comes back at once, and the path opens in the one Synapso window, started
//! if none is open.
//!
//! The case table is split where the processes split. The terminal's half
//! ([`classify`], [`prepare`]) runs in the process the shell started, so a
//! refusal reaches the terminal and nothing is created; the window's half
//! ([`route`]) runs in the window, the only one that knows its vault.
use std::path::{Path, PathBuf};

/// What a path names on disk, as the terminal found it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OnDisk {
    Missing,
    File,
    Dir,
}

/// What the terminal makes before handing a missing path on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Make {
    File,
    Dir,
}

/// The terminal's half of the case table: refused (the message after
/// "can't open <path>: "), or what to create first, if anything.
///
/// ⚠️ a missing path is refused BEFORE anything is made: `synapso x.txt` once
/// made a FOLDER `x.txt` and remembered it as the vault. Only `.md` and
/// `.canvas`, spelled as the index spells them (`index.rs`): a `NOTA.MD`
/// would open as a note the tree never lists.
pub fn classify(path: &Path, on_disk: OnDisk) -> Result<Option<Make>, String> {
    let doc = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("md" | "canvas")
    );
    match on_disk {
        OnDisk::Dir => Ok(None),
        OnDisk::File if doc => Ok(None),
        OnDisk::Missing if doc => Ok(Some(Make::File)),
        OnDisk::Missing if path.extension().is_none() => Ok(Some(Make::Dir)),
        _ => Err("only .md, .canvas or a folder".into()),
    }
}

/// What a path that exists does to the window.
#[derive(Clone, PartialEq, Debug)]
pub struct Route {
    /// The folder that becomes the vault; `None` when it already is.
    pub vault: Option<PathBuf>,
    /// The document to open, relative to the vault it lands in, `/`-separated.
    pub open: Option<String>,
}

/// The window's half of the case table, against the vault on screen: a folder
/// becomes the vault; a document opens where it is, its own folder becoming
/// the vault when it is outside this one. Both paths canonical.
pub fn route(path: &Path, is_dir: bool, vault: &Path) -> Route {
    if is_dir {
        return Route {
            vault: (path != vault).then(|| path.to_path_buf()),
            open: None,
        };
    }
    let rel = |p: &Path| p.to_string_lossy().replace('\\', "/");
    match path.strip_prefix(vault) {
        Ok(inside) => Route {
            vault: None,
            open: Some(rel(inside)),
        },
        Err(_) => Route {
            vault: path.parent().map(Path::to_path_buf),
            open: path.file_name().map(|n| rel(Path::new(n))),
        },
    }
}

/// The command line's paths, ready for the window: every one checked before
/// any is created (so a refusal creates nothing), the missing ones made, all
/// absolute (a relative one against `cwd`, where it was typed: the window
/// has a working directory of its own) and canonical. `Err` is the line for
/// stderr.
pub fn prepare(args: &[PathBuf], cwd: &Path) -> Result<Vec<PathBuf>, String> {
    let cant =
        |arg: &Path, why: &dyn std::fmt::Display| format!("can't open {}: {why}", arg.display());
    let mut checked = vec![];
    for arg in args {
        let path = cwd.join(arg);
        let on_disk = match std::fs::metadata(&path) {
            Ok(m) if m.is_dir() => OnDisk::Dir,
            Ok(_) => OnDisk::File,
            Err(_) => OnDisk::Missing,
        };
        let make = classify(&path, on_disk).map_err(|why| cant(arg, &why))?;
        checked.push((arg, path, make));
    }
    checked
        .into_iter()
        .map(|(arg, path, make)| {
            match make {
                // `create_new`: never over a file that appeared meanwhile
                Some(Make::File) => std::fs::File::create_new(&path).map(drop),
                Some(Make::Dir) => std::fs::create_dir_all(&path),
                None => Ok(()),
            }
            .and_then(|()| std::fs::canonicalize(&path))
            .map(|p| PathBuf::from(crate::plain(&p.to_string_lossy())))
            .map_err(|e| cant(arg, &e))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The design's table, one row each: the terminal's half, then the
    /// window's against a vault at `/v`.
    #[test]
    fn the_case_table() {
        let v = Path::new("/v");
        let opens = |path: &str, on_disk, vault: Option<&str>, open: Option<&str>| {
            let path = Path::new(path);
            assert_eq!(classify(path, on_disk), Ok(None), "{}", path.display());
            assert_eq!(
                route(path, on_disk == OnDisk::Dir, v),
                Route {
                    vault: vault.map(PathBuf::from),
                    open: open.map(String::from),
                },
                "{}",
                path.display()
            );
        };
        // a note or board inside the vault opens there, as `App::open`
        opens("/v/nota.md", OnDisk::File, None, Some("nota.md"));
        opens(
            "/v/sub/plan.canvas",
            OnDisk::File,
            None,
            Some("sub/plan.canvas"),
        );
        // outside it, its folder becomes the vault and it opens there
        opens(
            "/outro/nota.md",
            OnDisk::File,
            Some("/outro"),
            Some("nota.md"),
        );
        // a folder becomes the vault; the vault itself changes nothing
        opens("/pasta", OnDisk::Dir, Some("/pasta"), None);
        opens("/v", OnDisk::Dir, None, None);
        // a folder is a folder, whatever its name says
        opens("/v/pasta.md", OnDisk::Dir, Some("/v/pasta.md"), None);

        // a missing note or board is created empty, a missing dotless name
        // is a folder (as before)
        for new in ["/v/novo.md", "/v/novo.canvas"] {
            assert_eq!(
                classify(Path::new(new), OnDisk::Missing),
                Ok(Some(Make::File))
            );
        }
        assert_eq!(
            classify(Path::new("/nome-sem-ponto"), OnDisk::Missing),
            Ok(Some(Make::Dir))
        );

        // anything else is refused, existing or not, and the index's spelling
        // rules: `NOTA.MD` is not a note it would list
        for (path, on_disk) in [
            ("/x.txt", OnDisk::Missing),
            ("/x.txt", OnDisk::File),
            ("/v/Makefile", OnDisk::File),
            ("/v/NOTA.MD", OnDisk::File),
        ] {
            let refused = classify(Path::new(path), on_disk).unwrap_err();
            assert!(
                refused.contains("only .md, .canvas or a folder"),
                "{path}: {refused}"
            );
        }
    }

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("synapso-cli-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn canonical(path: &Path) -> PathBuf {
        PathBuf::from(crate::plain(
            &std::fs::canonicalize(path).unwrap().to_string_lossy(),
        ))
    }

    #[test]
    fn prepare_is_all_or_nothing_and_resolves_against_cwd() {
        let cwd = scratch("prepare");
        let args = |a: &[&str]| a.iter().map(PathBuf::from).collect::<Vec<_>>();

        // one refusal and nothing is made, the good one included
        let refused = prepare(&args(&["new.md", "x.txt"]), &cwd).unwrap_err();
        assert!(refused.contains("x.txt"), "{refused}");
        assert!(!cwd.join("new.md").exists());

        // a missing folder on the way is not made either
        assert!(prepare(&args(&["a/b/new.md"]), &cwd).is_err());
        assert!(!cwd.join("a").exists());

        std::fs::create_dir(cwd.join("sub")).unwrap();
        let ready = prepare(&args(&["new.md", "folder", "sub"]), &cwd).unwrap();
        assert_eq!(
            ready,
            [
                canonical(&cwd.join("new.md")),
                canonical(&cwd.join("folder")),
                canonical(&cwd.join("sub"))
            ]
        );
        assert_eq!(std::fs::read_to_string(cwd.join("new.md")).unwrap(), "");
        assert!(cwd.join("folder").is_dir());

        // an absolute path ignores `cwd`, and an existing note is left as it is
        std::fs::write(cwd.join("sub/kept.md"), "# kept").unwrap();
        let kept = prepare(&[cwd.join("sub/kept.md")], Path::new("/elsewhere")).unwrap();
        assert_eq!(kept, [canonical(&cwd.join("sub/kept.md"))]);
        assert_eq!(
            std::fs::read_to_string(cwd.join("sub/kept.md")).unwrap(),
            "# kept"
        );
        std::fs::remove_dir_all(&cwd).unwrap();
    }
}
