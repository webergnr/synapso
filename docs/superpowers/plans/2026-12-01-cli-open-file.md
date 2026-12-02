# `synapso <file|folder>` from a terminal — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `synapso <file|folder>` returns the terminal at once and opens the path in the one Synapso window, starting it if none is open.

**Architecture:** One new module, `src/cli.rs`: the case table as two pure functions (the terminal's half and the window's half), the argument preparation, and the single-instance channel (a loopback TCP listener with a token in a user-only file). `main.rs` wires it: hand off to the running window, else relaunch detached, else become the window; the window drains an async inbox from a task spawned in the root component.

**Tech Stack:** Rust 2024, Freya fork rev `155724b4` (winit), `std::net`, `async-channel` 2.5.0 (already in `Cargo.lock` with default features, through `blocking` → `freya-core`).

**Spec:** `docs/superpowers/specs/2026-12-01-cli-open-file-design.md`

## Global Constraints

- Nothing typed is lost: a vault switch from the command line goes through `app.flush("open vault")`, the ⌘O guard (`src/main.rs:499`); a refused flush stops the switch.
- `synapso x.txt` (any extension but `.md` / `.canvas`, existing or not): error on stderr, exit 1, nothing created.
- Only `.md` and `.canvas`, spelled as the index spells them (`src/index.rs:194-197`: exact, lowercase).
- A relative path is resolved against the directory the command was typed in, before it reaches the window.
- Only the same user talks to the channel.
- A channel left by a crashed app: the next `synapso` becomes the owner.
- No new crate tree. Windows keeps compiling; release builds keep `windows_subsystem` (`src/main.rs:6`).
- Code, comments, commit messages in English; no `ponytail:` comments; commits end with the one `Co-Authored-By` trailer.
- Tests never touch the real config dir, a real instance file or a running Synapso: every test passes its own temp dir; no test sets an env var.

## Builder calls (the spec's "Fica com quem constrói", settled here)

1. **Transport: loopback TCP + token on every OS** (deviation from the spec's "socket Unix"). `127.0.0.1:0`, the port and a 128-bit token written to `<config dir>/instance` (mode 0600 on Unix; the user's profile ACL on Windows). Why: the Windows path is the same code the macOS tests run, and CI's Windows job runs those tests too; a Unix socket would leave a second, untested Windows transport. Same-user rule: kept by the token file's permissions. Residual: a stale port re-bound by another local user receives one message's paths (not the next token). Loopback binds raise no firewall prompt on macOS or Windows — UNVERIFIED on screen.
2. **Message:** request = token line, then one absolute path per line, then EOF; reply = `ok\n`. The listener replies from its own thread, so a window busy in a modal (⌘O's panel) still answers at once; the paths wait in the inbox.
3. **Into app state:** an unbounded `async_channel` (`cli::INBOX`); a task spawned once in the root component awaits it. Wake chain read in the fork: task waker → `Message::PollTask` (`freya-core/src/lifecycle/task.rs:97-107`), runner waker → `EventLoopProxy` `PollRunner` (`freya-winit/src/window.rs:362-375`, polled at `renderer.rs:553`). A headless test proves a task awaiting the inbox runs after a send from a std thread; the proxy hop stays code-read.
4. **Who runs which half of the table:** the terminal process validates EVERY argument first, then creates what is missing, then canonicalises — so errors reach the terminal and a refusal creates nothing. The window routes (it alone knows its vault).
5. **Detect "no terminal":** none of stdin, stdout, stderr is a terminal (`std::io::IsTerminal`) → Finder, Dock or a GUI-subsystem exe: become the window directly, no relaunch.
6. **`--foreground`:** no relaunch. If a window is open it still hands off (two windows on one vault is what the spec rejected) and says so on stderr. The relaunched child gets `--foreground` too, so it also tries the hand-off first, which narrows the two-at-once race the spec accepts.
7. **Detach:** `current_exe() --foreground <canonical paths>`, null stdio; Unix `process_group(0)`; Windows `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`. The child keeps the cwd and environment (`SYNAPSO_VAULT` may be relative).
8. **Missing file in a missing folder** (`synapso a/b/new.md`): not created; the OS error goes to stderr, exit 1.
9. **Stale instance file:** not removed on close; a refused connect or a missing `ok` (2 s read timeout) means "no window".
10. **Raising:** `set_minimized(false)` then `focus_window()` on the window id captured at the first render.
11. **Several paths:** applied in order; the last vault wins.
12. **Developer runs:** `cargo run` detaches too; `-- --foreground` keeps the logs; `SYNAPSO_CONFIG=<dir>` gives a dev build its own instance beside an installed app (README + CONTRIBUTING lines).

## Review Focus

1. A path with spaces and non-ASCII (`~/Library/Application Support/notas ç.md`) must survive the channel intact → round-trip test sends one.
2. A crashed app's instance file → the next run must not hang or fail: `send` answers "no window" fast → stale-file test.
3. A connection without the right token (another local user) delivers nothing and gets no `ok` → wrong-token test.
4. `synapso ok.md x.txt` → nothing created, `ok.md` included → all-or-nothing `prepare` test.
5. The instance file is readable by its user only → mode 0600 assert (Unix) in the round-trip test.

---

### Task 1: The case table and the argument preparation

**Files:**
- Create: `src/cli.rs` (+ `mod cli;` in `src/main.rs`)
- Test: `src/cli.rs` `#[cfg(test)] mod tests`

**Interfaces:**
- Produces:
  - `pub enum OnDisk { Missing, File, Dir }`, `pub enum Make { File, Dir }`
  - `pub fn classify(path: &Path, on_disk: OnDisk) -> Result<Option<Make>, String>` — the terminal's half.
  - `pub struct Route { pub vault: Option<PathBuf>, pub open: Option<String> }`
  - `pub fn route(path: &Path, is_dir: bool, vault: &Path) -> Route` — the window's half; `vault: None` when the target is already the vault; `open` is vault-relative with `/`.
  - `pub fn prepare(args: &[PathBuf], cwd: &Path) -> Result<Vec<PathBuf>, String>` — validate all, create, canonicalise (`crate::plain`); `Err` text is the stderr line.

- [ ] **Step 1: failing tests**
  - `the_case_table`: one row per spec row, run as `classify` then `route` against `vault = /v`:
    - `/v/nota.md` File → `Ok(None)`, route `{vault: None, open: "nota.md"}`; `/v/sub/nota.canvas` → open `"sub/nota.canvas"`
    - `/outro/nota.md` File → route `{vault: "/outro", open: "nota.md"}`
    - `/pasta` Dir → `Ok(None)`, route `{vault: "/pasta", open: None}`; `/v` Dir → `{None, None}`
    - `/v/novo.md`, `/v/novo.canvas` Missing → `Ok(Some(Make::File))`
    - `/x.txt` Missing and File → `Err`, message contains `only .md, .canvas or a folder`; `/v/NOTA.MD` File → `Err`
    - `/nome-sem-ponto` Missing → `Ok(Some(Make::Dir))`, then route Dir → `{vault: "/nome-sem-ponto"}`
    - `/v/pasta.md` Dir → `Ok(None)` (a folder is a folder)
  - `prepare_is_all_or_nothing_and_resolves_against_cwd` (temp dir): `prepare(["new.md", "x.txt"], tmp)` is `Err` and `tmp/new.md` does not exist; `prepare(["new.md", "folder", "sub"], tmp)` with `sub/` existing returns the three canonical paths, `new.md` empty, `folder/` a directory; `prepare(["a/b/new.md"])` is `Err` and creates nothing.
- [ ] **Step 2:** `cargo test --locked cli::` → fails to compile (no `cli` items).
- [ ] **Step 3:** implement the three functions.
- [ ] **Step 4:** `cargo test --locked cli::` → pass.
- [ ] **Step 5:** commit "The command line's case table as two pure functions".

### Task 2: The single-instance channel

**Files:**
- Modify: `src/cli.rs`, `Cargo.toml` (`async-channel = "2.5"`)
- Test: `src/cli.rs` tests

**Interfaces:**
- Produces:
  - `pub fn send(dir: &Path, paths: &[PathBuf]) -> bool` — true only on the window's `ok`.
  - `pub fn listen(dir: &Path, inbox: async_channel::Sender<Vec<PathBuf>>) -> io::Result<()>` — binds, writes `dir/instance`, accepts on a thread.
  - `pub static INBOX: LazyLock<(Sender<Vec<PathBuf>>, Receiver<Vec<PathBuf>>)>`

- [ ] **Step 1: failing tests**
  - `a_second_run_hands_its_paths_to_the_first`: `listen(tmp, tx)`; `send(tmp, [tmp/"notas ç.md", tmp/"Application Support"/"a b.md"])` is `true`; `rx.recv_blocking()` equals them; `send(tmp, [])` is `true` and yields `[]`; Unix: `instance` mode `& 0o777 == 0o600`.
  - `a_dead_window_is_no_window`: an `instance` file naming a port just freed → `send` is `false` within 3 s; no file → `false`.
  - `a_stranger_without_the_token_gets_nothing`: raw `TcpStream` with `bad\n/x\n` → reply empty, `rx.try_recv()` is `Err`.
  - `the_inbox_wakes_a_window_task_from_another_thread`: freya-testing component spawns `async move { while let Ok(p) = rx.recv().await { got.set(p) } }`; a std thread sends; after `handle_events_immediately` + `sync_and_update` the state holds the paths.
- [ ] **Step 2:** `cargo test --locked cli::` → fails to compile.
- [ ] **Step 3:** implement; token = two `RandomState` hashes (std's OS-seeded keys, no crate).
- [ ] **Step 4:** `cargo test --locked cli::` → pass.
- [ ] **Step 5:** commit "A second synapso hands its paths to the first".

### Task 3: Wire it into the app

**Files:**
- Modify: `src/main.rs` (`main` argument block at :48-65, `open_vault` :498, new `take_paths` beside `take_files` :962, the root component's hooks), `crates/synapso-core/src/vault.rs:66` (`config_dir` becomes `pub`), `README.md:51`, `CONTRIBUTING.md:6-7`

**Interfaces:**
- Consumes: Task 1 and 2.
- Produces: `fn load_vault(app: App, picked: &Path) -> bool` (open_vault's tail after the panel, shared by ⌘O and the command line); `pub fn take_paths(app: App, paths: &[PathBuf])`; `pub fn detach(paths: &[PathBuf]) -> io::Result<()>` in `cli.rs`.

- [ ] **Step 1:** `main`: `prepare` (exit 1 on `Err`), `send` (exit 0), detach unless `--foreground` or no terminal (exit 0), else pre-launch `set_root` for any route that moves the vault, push the paths to `INBOX`, `listen` (a failure is a stderr warning, the app still opens), launch.
- [ ] **Step 2:** root component: `use_hook` spawns the inbox task: `take_paths`, then raise the window.
- [ ] **Step 3:** `take_paths`: per path, `route` against the canonical `app.root()`; a vault move = `app.flush("open vault")` then `load_vault`, stop on either failing; an open = `reindex` if the index lacks it, then `app.open`.
- [ ] **Step 4:** gates (below) green; commit "synapso <file|folder> opens in the window already open".

### Task 4: Gates, push, draft PR

- [ ] `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`; `cargo test --workspace --locked` (count vs. baseline on 1d48800); `cargo audit`; `cargo deny check licenses sources`.
- [ ] CI's `check` job is Windows (`windows-latest`); no Windows target is installed here → Windows UNVERIFIED locally, proved by the PR's CI run.
- [ ] `git push -u public feat/cli-open-file`; `gh pr create --draft --base dev --repo webergnr/synapso`.

## Spec checklist (requirement sentences → task)

| Spec sentence | Task |
|---|---|
| terminal returns at once | 3 (detach) |
| app open → opens in that window, comes to front | 2, 3 |
| file inside vault → `App::open` | 1 (route), 3 |
| file outside → its folder becomes the vault, ⌘O's path | 1, 3 (`load_vault`) |
| folder → vault without reopening the app | 1, 3 |
| missing `.md`/`.canvas` → created empty, opened | 1 |
| other extension → stderr, exit 1, nothing created | 1 |
| missing name without a dot → folder, vault | 1 |
| `--foreground` keeps the terminal | 3 |
| relative paths resolved where typed | 1 (`prepare(args, cwd)`) |
| Finder/Dock launch does not relaunch | 3 (builder call 5) |
| flush refused → no switch | 3 |
| same user only | 2 (token file 0600) |
| crashed owner → next run owns | 2 |
| no new crate | 2 (`async-channel` already locked) |
| Windows keeps working | 2 (same transport), 4 (CI) |
| tests for the case table, CI gates pass | 1, 4 |
