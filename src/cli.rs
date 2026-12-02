//! `synapso <file|folder>` from a terminal, as `zed <file>`: the terminal
//! comes back at once, and the path opens in the one Synapso window, started
//! if none is open.
//!
//! The case table is split where the processes split. The terminal's half
//! ([`classify`], [`prepare`]) runs in the process the shell started, so a
//! refusal reaches the terminal and nothing is created; the window's half
//! ([`route`]) runs in the window, the only one that knows its vault.
//!
//! One window: the first `synapso` listens ([`listen`]) and every later one
//! hands its paths over ([`send`]) and leaves. The channel is a loopback TCP
//! port with a token, both in a file only this user can read, on every
//! system: what runs on Windows is the code the tests run here.
use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use async_channel::{Receiver, Sender};

/// What the command line hands the window, one `synapso` run at a time: the
/// listener's thread sends, a task in the window receives (`main.rs`).
pub static INBOX: LazyLock<Inbox> = LazyLock::new(async_channel::unbounded);

type Inbox = (Sender<Vec<PathBuf>>, Receiver<Vec<PathBuf>>);

/// The file a window leaves in the config folder for the next `synapso`: its
/// port, then its token, a line each.
const INSTANCE: &str = "instance";

/// How long a run waits on a port before deciding no window is behind it.
/// The window answers from its own thread, so a busy window (⌘O's panel up)
/// answers at once all the same.
const WAIT: Duration = Duration::from_secs(2);

/// Hand `paths` to the window listening from `dir`. True once it answered;
/// false when no window is there (no file, a port nobody holds, or a port
/// somebody else holds and does not answer).
///
/// The message: the token, then one path per line; the answer: `ok`.
pub fn send(dir: &Path, paths: &[PathBuf]) -> bool {
    let attempt = || -> io::Result<bool> {
        let text = fs::read_to_string(dir.join(INSTANCE))?;
        let (port, token) = text
            .trim_end()
            .split_once('\n')
            .ok_or(io::ErrorKind::InvalidData)?;
        let port: u16 = port.parse().map_err(|_| io::ErrorKind::InvalidData)?;
        // ⚠️ short: a live window's port is accepted by the system, not by
        // the window's thread, so it is at once; a dead one's is refused at
        // once here, but Windows retries a refused connect for a while, and
        // the file a closed window left would cost every launch that wait
        let mut stream = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            Duration::from_millis(300),
        )?;
        stream.set_read_timeout(Some(WAIT))?;
        let mut message = format!("{token}\n");
        for path in paths {
            message.push_str(&path.to_string_lossy());
            message.push('\n');
        }
        stream.write_all(message.as_bytes())?;
        stream.shutdown(Shutdown::Write)?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer == "ok\n")
    };
    attempt().unwrap_or(false)
}

/// Be the window the next `synapso` finds: listen, leave the port and a
/// fresh token in `dir`, and forward every message that carries the token
/// into `inbox`.
///
/// ⚠️ the token is what keeps the channel this user's: any local account can
/// reach a loopback port, only this one can read the file (0600 here; the
/// user's own profile folder on Windows). Whoever binds a dead window's port
/// later receives one run's paths, never the next window's token.
pub fn listen(dir: &Path, inbox: Sender<Vec<PathBuf>>) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = token();
    fs::create_dir_all(dir)?;
    // a fresh file, so the mode below is the one it has
    let file = dir.join(INSTANCE);
    let _ = fs::remove_file(&file);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let port = listener.local_addr()?.port();
    options
        .open(&file)?
        .write_all(format!("{port}\n{token}\n").as_bytes())?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(WAIT));
            let mut text = String::new();
            // a few paths: the cap keeps a stranger from filling the memory
            if (&stream).take(1 << 20).read_to_string(&mut text).is_err() {
                continue;
            }
            let mut lines = text.lines();
            if lines.next() != Some(token.as_str()) {
                continue;
            }
            // into the inbox BEFORE the answer: a run that heard `ok` has
            // its paths on their way
            let _ = inbox.try_send(lines.map(PathBuf::from).collect());
            let _ = (&stream).write_all(b"ok\n");
        }
    });
    Ok(())
}

/// Start the window as a process of its own and return, so the shell gets its
/// prompt back: no terminal in or out, and out of the terminal's process
/// group, so ^C and closing the terminal leave the window alone. The copy is
/// told `--foreground`, or it would do this again.
pub fn detach(paths: &[PathBuf]) -> io::Result<()> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command
        .arg("--foreground")
        .args(paths)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: no console of its own,
    // and no ^C from this one (a release build has no console anyway)
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0008 | 0x0000_0200);
    command.spawn().map(drop)
}

/// 128 random bits, as hex. ⚠️ std's `RandomState` is seeded from the
/// system's random source, which is all a token needs: no crate for it.
fn token() -> String {
    let half = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", half(), half())
}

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
/// the vault when it is outside this one. `path` canonical ([`prepare`]).
///
/// ⚠️ the vault as it was picked may be spelled another way (a link, `/var`
/// for `/private/var`), and read as two folders a note would move the vault
/// to itself, or to its own subfolder: compared canonical, here, so no
/// caller can forget it.
pub fn route(path: &Path, is_dir: bool, vault: &Path) -> Route {
    let vault = &canonical(vault).unwrap_or_else(|_| vault.to_path_buf());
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
            .and_then(|()| canonical(&path))
            .map_err(|e| cant(arg, &e))
        })
        .collect()
}

/// A path as the command line hands it on: canonical, spelled as the picker
/// spells it (`crate::plain`).
pub fn canonical(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path).map(|p| PathBuf::from(crate::plain(&p.to_string_lossy())))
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

    /// The vault as ⌘O picked it, the path as `canonicalize` spells it: the
    /// temp folder is `/var/…` and `/private/var/…` on a Mac. Taken for two
    /// folders, the note would move the vault to itself.
    #[test]
    fn a_vault_spelled_another_way_is_still_the_vault() {
        let picked = scratch("spelling");
        std::fs::write(picked.join("a.md"), "").unwrap();
        assert_eq!(
            route(&canonical(&picked.join("a.md")).unwrap(), false, &picked),
            Route {
                vault: None,
                open: Some("a.md".into()),
            }
        );
        assert_eq!(
            route(&canonical(&picked).unwrap(), true, &picked).vault,
            None
        );
        std::fs::remove_dir_all(&picked).unwrap();
    }

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("synapso-cli-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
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
                canonical(&cwd.join("new.md")).unwrap(),
                canonical(&cwd.join("folder")).unwrap(),
                canonical(&cwd.join("sub")).unwrap()
            ]
        );
        assert_eq!(std::fs::read_to_string(cwd.join("new.md")).unwrap(), "");
        assert!(cwd.join("folder").is_dir());

        // an absolute path ignores `cwd`, and an existing note is left as it is
        std::fs::write(cwd.join("sub/kept.md"), "# kept").unwrap();
        let kept = prepare(&[cwd.join("sub/kept.md")], Path::new("/elsewhere")).unwrap();
        assert_eq!(kept, [canonical(&cwd.join("sub/kept.md")).unwrap()]);
        assert_eq!(
            std::fs::read_to_string(cwd.join("sub/kept.md")).unwrap(),
            "# kept"
        );
        std::fs::remove_dir_all(&cwd).unwrap();
    }

    /// The port the window in `dir` left for the next run.
    fn port_in(dir: &Path) -> u16 {
        let text = std::fs::read_to_string(dir.join("instance")).unwrap();
        text.lines().next().unwrap().parse().unwrap()
    }

    #[test]
    fn a_second_run_hands_its_paths_to_the_first() {
        let dir = scratch("handoff");
        let (tx, rx) = async_channel::unbounded();
        listen(&dir, tx).unwrap();

        // spaces and accents arrive as typed
        let paths = vec![
            dir.join("notas ç.md"),
            dir.join("Application Support").join("a b.canvas"),
        ];
        assert!(send(&dir, &paths));
        assert_eq!(rx.recv_blocking().unwrap(), paths);
        // a bare `synapso`: nothing to open, the window only comes forward
        assert!(send(&dir, &[]));
        assert_eq!(rx.recv_blocking().unwrap(), Vec::<PathBuf>::new());

        // the token is this user's alone
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("instance"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    /// A window that crashed leaves its file behind: the next run must not
    /// hang on it, and becomes the window instead.
    #[test]
    fn a_window_that_died_is_no_window() {
        let dir = scratch("stale");
        assert!(!send(&dir, &[]), "no file at all");

        let freed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = freed.local_addr().unwrap().port();
        drop(freed);
        std::fs::write(dir.join("instance"), format!("{port}\ntoken\n")).unwrap();
        let started = std::time::Instant::now();
        assert!(!send(&dir, &[dir.join("a.md")]), "a port nobody holds");
        assert!(started.elapsed() < std::time::Duration::from_secs(3));

        // the port taken since by something that never answers
        let squatter = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = squatter.local_addr().unwrap().port();
        std::fs::write(dir.join("instance"), format!("{port}\ntoken\n")).unwrap();
        let started = std::time::Instant::now();
        assert!(!send(&dir, &[dir.join("a.md")]), "a port that is not ours");
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
    }

    #[test]
    fn a_stranger_without_the_token_gets_nothing() {
        use std::io::{Read, Write};
        let dir = scratch("stranger");
        let (tx, rx) = async_channel::unbounded();
        listen(&dir, tx).unwrap();

        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port_in(&dir))).unwrap();
        stream.write_all(b"not-the-token\n/etc/passwd\n").unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert_eq!(reply, "");
        assert!(rx.try_recv().is_err());

        // and the window still answers its own user
        assert!(send(&dir, &[]));
    }

    /// The listener's thread is not the window's: what it receives must wake
    /// a task the window spawned, as `main.rs`'s inbox task is woken.
    #[test]
    fn a_handed_path_wakes_the_window_task() {
        use std::{cell::RefCell, rc::Rc};

        use freya::prelude::*;
        use freya_testing::prelude::*;

        let dir = scratch("wake");
        let (tx, rx) = async_channel::unbounded::<Vec<PathBuf>>();
        listen(&dir, tx).unwrap();
        let seen = Rc::new(RefCell::new(None));
        let (mut r, _) = TestingRunner::new(
            {
                let seen = seen.clone();
                move || {
                    use_hook(|| {
                        let (seen, rx) = (seen.clone(), rx.clone());
                        spawn(async move {
                            while let Ok(paths) = rx.recv().await {
                                *seen.borrow_mut() = Some(paths);
                            }
                        })
                    });
                    rect()
                }
            },
            (100., 100.).into(),
            |_| {},
            1.0,
        );
        r.sync_and_update();
        r.handle_events_immediately();
        assert_eq!(*seen.borrow(), None, "nothing sent yet");

        assert!(send(&dir, &[dir.join("a.md")]));
        r.handle_events_immediately();
        assert_eq!(*seen.borrow(), Some(vec![dir.join("a.md")]));
    }
}
