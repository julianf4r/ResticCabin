use crate::exclusions::{self, Exclusions};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    fs,
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, String>;

static CANCELLED: AtomicBool = AtomicBool::new(false);

// execute serializes all operations. Clear the PID before wait so that a
// concurrent stop request can never target a recycled process ID.
static RUNNING: Mutex<Option<u32>> = Mutex::new(None);

#[cfg(windows)]
fn interrupt_process(pid: u32) -> Result<()> {
    use windows_sys::Win32::System::Console::{
        AttachConsole, FreeConsole, GenerateConsoleCtrlEvent, CTRL_BREAK_EVENT,
    };
    // Share Restic's hidden console just long enough to signal its own group.
    unsafe {
        if AttachConsole(pid) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let sent = GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid);
        FreeConsole();
        if sent == 0 {
            return Err("操作未能取消。".into());
        }
    }
    Ok(())
}

#[cfg(unix)]
fn interrupt_process(pid: u32) -> Result<()> {
    let status = Command::new("/bin/kill")
        .arg("-INT")
        .arg(pid.to_string())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("操作未能取消。".into());
    }
    Ok(())
}

pub fn interrupt() -> Result<()> {
    CANCELLED.store(true, Ordering::Relaxed);
    let running = RUNNING.lock().unwrap();
    if let Some(pid) = *running {
        interrupt_process(pid)?;
    }
    Ok(())
}

pub struct Vault {
    pub root: PathBuf,
    id: String,
    invalidated: Cell<bool>,
    password: Zeroizing<String>,
    binary: PathBuf,
}

fn directory(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!(
            "请确认文件夹存在，且磁盘已连接。\n{}",
            path.display()
        ));
    }
    dunce::canonicalize(path).map_err(|e| e.to_string())
}

fn restic_command(binary: &Path) -> Command {
    let command = Command::new(binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        command
    }
    #[cfg(unix)]
    command
}

pub fn detect() -> Option<(PathBuf, String)> {
    let mut dirs: Vec<_> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Microsoft/WinGet/Links"));
        }
        if let Some(program_files) = std::env::var_os("ProgramFiles") {
            dirs.push(PathBuf::from(program_files).join("WinGet/Links"));
        }
        if let Some(home) = std::env::home_dir() {
            dirs.push(home.join("scoop/shims"));
        }
    }
    #[cfg(unix)]
    {
        // Finder launches usually do not inherit the shell's Homebrew PATH.
        dirs.extend(
            [
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/opt/local/bin",
                "/run/current-system/sw/bin",
            ]
            .map(PathBuf::from),
        );
        if let Some(home) = std::env::home_dir() {
            dirs.extend([".local/bin", "bin", ".nix-profile/bin"].map(|dir| home.join(dir)));
        }
    }
    find_restic(dirs)
}

fn find_restic(dirs: Vec<PathBuf>) -> Option<(PathBuf, String)> {
    dirs.into_iter()
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| {
            let path = dir
                .join("restic")
                .with_extension(std::env::consts::EXE_EXTENSION);
            if !path.is_file() {
                return None;
            }
            let result = restic_command(&path).arg("version").output().ok()?;
            let stdout = std::str::from_utf8(&result.stdout).ok()?;
            let mut tokens = stdout.split_whitespace();
            if !result.status.success() || tokens.next()? != "restic" {
                return None;
            }
            let version = tokens.next()?;
            version
                .starts_with(|c: char| c.is_ascii_digit())
                .then(|| (path, version.to_string()))
        })
}

fn failure(code: Option<i32>, stderr: String) -> String {
    let messages = stderr
        .lines()
        .take(5)
        .map(|line| {
            let error = serde_json::from_str::<Value>(line).unwrap_or_default();
            error["message"]
                .as_str()
                .or_else(|| error["error"]["message"].as_str())
                .unwrap_or(line)
                .lines()
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    match code {
        Some(130) => "操作已取消。".into(),
        Some(3) => format!("部分快照内容未能备份，请检查文件访问权限。\n{messages}"),
        Some(10) => "未找到 Restic 仓库，请选择包含 config 文件的仓库目录。".into(),
        Some(11) => "仓库正在使用中，请稍后重试。".into(),
        Some(12) => "仓库密码不正确，请重新输入。".into(),
        _ if messages.is_empty() => "Restic 意外退出。".into(),
        _ => messages,
    }
}

fn valid_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn repository_id(data: &Value) -> Result<String> {
    data["id"]
        .as_str()
        .filter(|id| valid_id(id))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "无法读取有效的仓库 ID。".into())
}

pub fn snapshot_id(id: &str) -> Result<&str> {
    if valid_id(id) {
        Ok(id)
    } else {
        Err("快照编号无效。".into())
    }
}

fn validate_snapshot_path(path: &str) -> Result<()> {
    if path == "/" {
        return Ok(());
    }
    #[cfg(windows)]
    if path.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        || path.split('/').any(|s| s.ends_with(['.', ' ']))
    {
        return Err("快照路径包含 Windows 不支持的名称。".into());
    }
    if !path.starts_with('/')
        || path.contains('\0')
        || path[1..].split('/').any(|c| matches!(c, "" | "." | ".."))
    {
        return Err("快照内路径无效。".into());
    }
    Ok(())
}

fn include_name(name: &str) -> String {
    format!("/{}", exclusions::literal(name))
}

fn create_snapshot_directory(parent: &Path, id: &str) -> Result<PathBuf> {
    let base = format!("Restic-{}", &id[..8]);
    let mut target = parent.join(&base);
    let mut n = 1;
    loop {
        match fs::create_dir(&target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                n += 1;
                target = parent.join(format!("{base}-{n}"));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

impl Vault {
    fn new(root: &Path, password: String, binary: PathBuf) -> Result<Self> {
        let password = Zeroizing::new(password);
        if password.trim().is_empty() || password.contains(['\r', '\n', '\0']) {
            return Err("请输入有效的单行密码。".into());
        }
        Ok(Self {
            root: directory(root)?,
            id: String::new(),
            invalidated: Cell::new(false),
            binary,
            password,
        })
    }

    // Never put passwords in argv or env.
    fn run(&self, args: &[&str], progress: &impl Fn(Value)) -> Result<Value> {
        let mut command = restic_command(&self.binary);
        for key in std::env::vars_os().map(|(k, _)| k) {
            if key.to_string_lossy().starts_with("RESTIC_") {
                command.env_remove(key);
            }
        }
        #[cfg(test)]
        command.arg("--no-cache");
        let mut child = command
            .arg("--repo")
            .arg(&self.root)
            .arg("--json")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("无法启动 Restic，请确认已安装后重新打开仓库。{e}"))?;
        let interruptible = matches!(args[0], "backup" | "restore" | "check");
        if interruptible {
            *RUNNING.lock().unwrap() = Some(child.id());
        }
        let mut input = child.stdin.take().unwrap();
        let written = writeln!(input, "{}", self.password.as_str());
        drop(input);
        let mut errors = child.stderr.take().unwrap();
        let stderr = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = Read::by_ref(&mut errors)
                .take(32768)
                .read_to_end(&mut bytes);
            let _ = std::io::copy(&mut errors, &mut std::io::sink());
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let mut summary = Value::Null;
        let mut nodes = Vec::new();
        let mut malformed = false;
        // cat config can span several lines. Other commands stream JSON objects.
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        for item in serde_json::Deserializer::from_reader(&mut stdout).into_iter::<Value>() {
            let Ok(data) = item else {
                malformed = true;
                let _ = std::io::copy(&mut stdout, &mut std::io::sink());
                break;
            };
            match data["message_type"].as_str() {
                Some("status") => progress(data),
                Some("node") if args.first() == Some(&"ls") && data["path"] != args[2] => {
                    nodes.push(data)
                }
                Some("summary" | "initialized") => summary = data,
                _ if data.is_array() || args == ["cat", "config"] => summary = data,
                _ => {}
            }
        }
        if interruptible {
            *RUNNING.lock().unwrap() = None;
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let errors = stderr.join().unwrap_or_default();
        if !status.success() {
            return Err(failure(status.code(), errors));
        }
        written.map_err(|e| e.to_string())?;
        if malformed {
            return Err("无法解析 Restic 返回的数据。".into());
        }
        if args[0] == "ls" {
            Ok(Value::Array(nodes))
        } else {
            Ok(summary)
        }
    }

    fn open(root: &Path, password: String, binary: PathBuf, create: bool) -> Result<Self> {
        let mut vault = Self::new(root, password, binary)?;
        vault.id = if create {
            vault.init()?
        } else {
            vault.read_id()?
        };
        Ok(vault)
    }

    pub fn connect(
        session: &mut Option<Self>,
        root: &Path,
        password: String,
        binary: PathBuf,
        create: bool,
        expected: Option<String>,
        known: Vec<(PathBuf, String)>,
    ) -> Result<Value> {
        let vault = Self::open(root, password, binary, create)?;
        let snapshots = if create {
            json!([])
        } else {
            // A sidebar selection pins a specific ID, even if several disks share a path.
            let expected = expected.or_else(|| {
                known
                    .into_iter()
                    .find(|(path, _)| *path == vault.root || path == root)
                    .map(|(_, id)| id)
            });
            if let Some(expected) = expected.filter(|id| id != &vault.id) {
                return Ok(json!({"expected":expected,"id":vault.id,"root":vault.root}));
            }
            // open has just read the ID. Don't decrypt the config again here.
            vault.read_snapshots()?
        };
        let data = json!({"id":vault.id,"root":vault.root,"snapshots":snapshots});
        *session = Some(vault);
        Ok(data)
    }

    pub fn invalidated(&self) -> bool {
        self.invalidated.get()
    }

    fn read_id(&self) -> Result<String> {
        repository_id(&self.run(&["cat", "config"], &|_| {})?)
    }

    fn verify_identity(&self) -> Result<()> {
        if self.invalidated.get() {
            return Err("请重新打开仓库。".into());
        }
        let message = match self.read_id() {
            Ok(id) if id == self.id => return Ok(()),
            Ok(_) => "仓库 ID 已变化，操作已停止，仓库已锁定。请检查磁盘并重新打开仓库。".into(),
            Err(e) => format!("无法核对仓库 ID，仓库已锁定。请检查磁盘并重新打开仓库。\n{e}"),
        };
        self.invalidated.set(true);
        Err(message)
    }

    fn init(&self) -> Result<String> {
        let entries = fs::read_dir(&self.root).map_err(|e| e.to_string())?;
        for entry in entries {
            if entry.map_err(|e| e.to_string())?.file_name() != ".DS_Store" {
                return Err("新仓库需要空文件夹。已有备份请使用「打开仓库」。".into());
            }
        }
        repository_id(&self.run(&["init"], &|_| {})?)
    }

    pub fn snapshots(&self) -> Result<Value> {
        self.verify_identity()?;
        self.read_snapshots()
    }

    fn read_snapshots(&self) -> Result<Value> {
        let data = self.run(&["snapshots"], &|_| {})?;
        if !data.is_array() {
            return Err("无法读取快照列表。".into());
        }
        Ok(data)
    }

    pub fn check(&self, progress: &impl Fn(Value)) -> Result<Value> {
        self.verify_identity()?;
        self.run(&["check"], progress)
    }

    pub fn list(&self, id: &str, path: &str) -> Result<Value> {
        validate_snapshot_path(path)?;
        self.verify_identity()?;
        self.run(&["ls", snapshot_id(id)?, path], &|_| {})
    }

    pub fn backup(
        &self,
        paths: &[String],
        exclusions: &Exclusions,
        progress: &impl Fn(Value),
    ) -> Result<Value> {
        CANCELLED.store(false, Ordering::Relaxed);
        if paths.is_empty() {
            return Err("请至少选择一个文件夹。".into());
        }
        let mut sources: Vec<PathBuf> = Vec::new();
        for path in paths {
            let source = directory(Path::new(path))?;
            if source.starts_with(&self.root) || self.root.starts_with(&source) {
                return Err(format!("备份来源与仓库不能互相包含。\n{path}"));
            }
            if sources
                .iter()
                .any(|p| source.starts_with(p) || p.starts_with(&source))
            {
                return Err(format!("所选文件夹存在重叠，请只保留上级文件夹。\n{path}"));
            }
            sources.push(source);
        }
        if exclusions.hidden {
            progress(json!({"current_files":["正在检查隐藏文件和文件夹…"]}));
        }
        let cancelled = || CANCELLED.load(Ordering::Relaxed);
        let mut patterns = exclusions.patterns(&sources, cancelled)?;
        let file = exclusions::write_long_list(&mut patterns)?;
        let mut args = vec!["backup"];
        if let Some(file) = &file {
            args.extend([
                "--exclude-file",
                file.path().to_str().ok_or("临时目录编码无效。")?,
            ]);
        }
        for pattern in &patterns {
            args.extend(["--exclude", pattern]);
        }
        args.push("--");
        // Hidden-file scanning may take minutes. Check the disk after that scan.
        self.verify_identity()?;
        if cancelled() {
            return Err("操作已取消。".into());
        }
        for source in &sources {
            args.push(source.to_str().ok_or("文件夹名称编码无效。")?);
        }
        self.run(&args, progress)
    }

    pub fn restore(
        &self,
        id: &str,
        path: &str,
        parent: &Path,
        progress: &impl Fn(Value),
    ) -> Result<Value> {
        let id = snapshot_id(id)?;
        validate_snapshot_path(path)?;
        let parent = directory(parent)?;
        if parent.starts_with(&self.root) {
            return Err("请在仓库外选择恢复位置。".into());
        }

        self.verify_identity()?;
        let (snapshot, destination, target, include) = if path == "/" {
            let target = create_snapshot_directory(&parent, id)?;
            (id.to_owned(), target.clone(), target, None)
        } else {
            // Root the restore at the item's parent, then select just its literal name.
            let (folder, name) = path.rsplit_once('/').ok_or("快照内路径无效。")?;
            let target = parent.join(name);
            // A dangling symlink also occupies the name. Never merge existing directories.
            match fs::symlink_metadata(&target) {
                Ok(_) => return Err(format!("恢复位置中已存在「{name}」，请选择其他文件夹。")),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.to_string()),
            }
            let snapshot = if folder.is_empty() {
                id.to_owned()
            } else {
                format!("{id}:{folder}")
            };
            (snapshot, parent, target, Some(include_name(name)))
        };

        let mut args = vec![
            "restore",
            &snapshot,
            "--target",
            destination.to_str().ok_or("恢复位置编码无效。")?,
            "--verify",
            "--overwrite",
            "never",
        ];
        if let Some(pattern) = include.as_deref() {
            args.extend(["--include", pattern]);
        }
        let result = self
            .run(&args, progress)
            .map_err(|e| format!("{e}\n恢复未完成，请检查 {}", target.display()))?;
        if result["files_restored"].as_u64() == Some(0) || fs::symlink_metadata(&target).is_err() {
            return Err("未恢复所选内容，请检查快照路径和恢复位置。".into());
        }
        Ok(json!({"target":target,"summary":result}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[cfg(unix)]
    #[test]
    fn detection_requires_a_working_restic() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().unwrap();
        let path = dir.path().join("restic");
        let probe = || find_restic(vec![PathBuf::from("."), dir.path().to_owned()]);
        assert_eq!(probe(), None);
        fs::write(&path, "#!/bin/sh\necho unrelated").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(probe(), None);
        fs::write(&path, "#!/bin/sh\necho restic 1.2.3\nexit 1").unwrap();
        assert_eq!(probe(), None);
        fs::write(
            &path,
            "#!/bin/sh\ntest \"$1\" = version && echo restic 1.2.3",
        )
        .unwrap();
        assert_eq!(probe(), Some((path, "1.2.3".into())));
    }

    #[cfg(windows)]
    #[test]
    fn windows_restore_names_are_literal() {
        for path in ["/C/..\\folder", "/C/D:other", "/C/*.txt", "/C/folder."] {
            assert!(validate_snapshot_path(path).is_err());
        }
        assert_eq!(include_name("照片 [1]"), "/照片 [[]1]");
    }

    #[test]
    fn reject_invalid_inputs() {
        assert!(snapshot_id("latest").is_err());
        for id in [Value::Null, json!("abcd"), json!("g".repeat(64)), json!(42)] {
            assert!(repository_id(&json!({"id":id})).is_err());
        }
        for path in [
            "", "relative", "/a/../b", "/./b", "//", "/a/", "/a//b", "/a\0b",
        ] {
            assert!(validate_snapshot_path(path).is_err());
        }
        assert!(Vault::new(Path::new("s3:example"), "test".into(), PathBuf::new()).is_err());
        let dir = tempdir().unwrap();
        assert!(Vault::new(dir.path(), "a\nb".into(), PathBuf::new()).is_err());
        let vault = Vault::new(dir.path(), "pass".into(), PathBuf::new()).unwrap();
        assert!(vault
            .backup(
                &[dir.path().to_string_lossy().into_owned()],
                &Exclusions::default(),
                &|_| {}
            )
            .is_err());
        assert!(vault.backup(&[], &Exclusions::default(), &|_| {}).is_err());
        fs::write(dir.path().join("important"), b"abc").unwrap();
        assert!(vault.init().is_err());
    }

    #[test]
    #[ignore = "requires a system restic executable"]
    fn real_restic_replaced_repository() {
        let binary = detect().unwrap().0;
        let temp = tempdir().unwrap();
        let mount = temp.path().join("disk");
        let moved = temp.path().join("moved");
        let source = temp.path().join("source");
        fs::create_dir(&mount).unwrap();
        fs::create_dir(&source).unwrap();
        fs::write(source.join("private.txt"), "test").unwrap();
        let open = |path: &Path, create| {
            Vault::open(path, "same password".into(), binary.clone(), create).unwrap()
        };
        let original = open(&mount, true);
        fs::rename(&mount, &moved).unwrap();
        fs::create_dir(&mount).unwrap();
        let replacement = open(&mount, true);
        assert_ne!(original.id, replacement.id);
        let result = original.backup(
            &[source.display().to_string()],
            &Exclusions::default(),
            &|_| {},
        );
        assert!(result.unwrap_err().contains("ID 已变化"));
        assert!(original.invalidated.get());
        assert_eq!(replacement.snapshots().unwrap(), json!([]));
        let reopened = open(&moved, false);
        assert_eq!(reopened.id, original.id);
        assert_eq!(reopened.snapshots().unwrap(), json!([]));
        let mut session = Some(reopened);
        let connect = |session: &mut Option<Vault>, expected| {
            Vault::connect(
                session,
                &mount,
                "same password".into(),
                binary.clone(),
                false,
                expected,
                vec![(mount.clone(), original.id.clone())],
            )
            .unwrap()
        };
        let change = connect(&mut session, None);
        assert_eq!(change["expected"], original.id);
        assert_eq!(change["id"], replacement.id);
        assert!(change.get("snapshots").is_none());
        assert_eq!(session.as_ref().unwrap().id, original.id);
        let connected = connect(&mut session, Some(replacement.id.clone()));
        assert_eq!(connected["snapshots"], json!([]));
        assert_eq!(session.unwrap().id, replacement.id);
        let reopened = open(&moved, false);
        fs::rename(&moved, temp.path().join("removed")).unwrap();
        assert!(reopened.snapshots().unwrap_err().contains("无法核对"));
        assert!(reopened.invalidated.get());
    }

    #[test]
    #[ignore = "requires a system restic executable"]
    fn real_restic_round_trip() {
        let (binary, _) = detect().expect("请先安装 Restic");
        let dir = tempdir().unwrap();
        let base = directory(dir.path()).unwrap();
        let repo = base.join("仓库");
        let source = base.join("photo [2026]");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(&source).unwrap();
        let filename = if cfg!(windows) {
            "星[空].txt"
        } else {
            "星*.txt"
        };
        let selected = source.join(filename);
        let other = source.join("星空.txt");
        fs::write(&selected, "你好").unwrap();
        fs::write(&other, "other").unwrap();
        let photos = source.join("照片 [1]");
        let nested = photos.join("2026");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("海边.jpg"), "photo").unwrap();
        fs::create_dir(source.join("照片 1")).unwrap();
        let empty = source.join("空目录");
        fs::create_dir(&empty).unwrap();
        let v = Vault::open(&repo, "密码 with spaces".into(), binary.clone(), true).unwrap();
        assert_eq!(v.snapshots().unwrap(), json!([]));
        let wrong = Vault::open(&repo, "wrong".into(), binary, false);
        assert!(wrong.err().unwrap().contains("密码"));
        let noop = |_: Value| {};
        let backup = v
            .backup(
                &[source.display().to_string()],
                &Exclusions::default(),
                &noop,
            )
            .unwrap();
        let id = backup["snapshot_id"].as_str().unwrap();
        // Restic stores Windows drive C: under /C in the snapshot.
        let source_path = if cfg!(windows) {
            format!(
                "/{}",
                source
                    .display()
                    .to_string()
                    .replace(':', "")
                    .replace('\\', "/")
            )
        } else {
            source.display().to_string()
        };
        let selected_path = format!("{source_path}/{filename}");
        let photos_path = format!("{source_path}/照片 [1]");
        assert_eq!(v.snapshots().unwrap()[0]["id"], id);
        assert_eq!(
            v.list(id, &source_path).unwrap().as_array().unwrap().len(),
            5
        );
        assert!(v.restore(id, "/", &repo, &noop).is_err());
        let output = base.join("恢复位置");
        fs::create_dir(&output).unwrap();
        let restore = |path: &str| {
            let result = v.restore(id, path, &output, &noop).unwrap();
            PathBuf::from(result["target"].as_str().unwrap())
        };
        let one = restore(&selected_path);
        assert_eq!(one, output.join(filename));
        assert_eq!(fs::read_to_string(&one).unwrap(), "你好");
        assert_eq!(fs::read_dir(&output).unwrap().count(), 1);

        let folder = restore(&photos_path);
        assert_eq!(folder, output.join("照片 [1]"));
        assert_eq!(
            fs::read_to_string(folder.join("2026/海边.jpg")).unwrap(),
            "photo"
        );
        assert_eq!(fs::read_dir(&output).unwrap().count(), 2);
        assert!(restore(&format!("{source_path}/空目录")).is_dir());

        // Conflicts must neither overwrite a file nor merge into an existing folder.
        fs::write(&one, "keep").unwrap();
        assert!(v
            .restore(id, &selected_path, &output, &noop)
            .unwrap_err()
            .contains("已存在"));
        assert_eq!(fs::read_to_string(&one).unwrap(), "keep");
        assert!(v
            .restore(id, &photos_path, &output, &noop)
            .unwrap_err()
            .contains("已存在"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("missing", output.join("星空.txt")).unwrap();
            assert!(v
                .restore(id, other.to_str().unwrap(), &output, &noop)
                .unwrap_err()
                .contains("已存在"));
        }
        let all = restore("/");
        assert_eq!(all, output.join(format!("Restic-{}", &id[..8])));
        assert_eq!(
            fs::read_to_string(
                all.join(source_path.trim_start_matches('/'))
                    .join("星空.txt")
            )
            .unwrap(),
            "other"
        );
        assert_eq!(restore("/"), output.join(format!("Restic-{}-2", &id[..8])));
        assert_eq!(v.check(&noop).unwrap()["num_errors"], 0);
    }

    #[test]
    #[ignore = "requires a system restic executable"]
    fn real_restic_exclusions() {
        let temp = tempdir().unwrap();
        let base = directory(temp.path()).unwrap();
        let source = base.join("src [1]");
        let second = base.join("second");
        let repo = base.join("repo");
        for dir in [&repo, &source, &second] {
            fs::create_dir(dir).unwrap();
        }
        let keep = [
            "normal.txt",
            "copy/file [1].txt",
            "file 1.txt",
            "cache 1/x",
            "深层/keep",
        ];
        let skip = [
            ".env",
            ".git/HEAD",
            "深层/.private/token",
            "深层/.local",
            "file [1].txt",
            "cache [1]/x",
            "node_modules/a",
            "深层/node_modules/b",
            "深层/a.log",
            "a.log",
            "secret$/note",
            "flagged",
            "hidden-folder/file",
        ];
        for name in keep.iter().chain(&skip) {
            let path = source.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, name).unwrap();
        }
        for name in ["flagged", "hidden-folder"] {
            #[cfg(target_os = "macos")]
            assert!(Command::new("chflags")
                .arg("hidden")
                .arg(source.join(name))
                .status()
                .unwrap()
                .success());
            #[cfg(windows)]
            assert!(Command::new("attrib")
                .arg("+H")
                .arg(source.join(name))
                .status()
                .unwrap()
                .success());
        }
        fs::write(second.join("a.log"), "ignore").unwrap();
        fs::write(second.join("file [1].txt"), "keep").unwrap();
        let v = Vault::open(&repo, "test".into(), detect().unwrap().0, true).unwrap();
        let noop = |_: Value| {};
        let sources = [source.display().to_string(), second.display().to_string()];
        let backup = |exclusions: &Exclusions| {
            let data = v.backup(&sources, exclusions, &noop).unwrap();
            let id = data["snapshot_id"].as_str().unwrap();
            let entries = v.run(&["ls", id, "--recursive"], &noop).unwrap();
            entries
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["path"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let mut rules = vec![
            json!({"kind":"file","value":source.join("file [1].txt")}),
            json!({"kind":"folder","value":source.join("cache [1]")}),
            json!({"kind":"folder","value":source.join("secret$")}),
            json!({"kind":"pattern","value":"*.log"}),
            json!({"kind":"pattern","value":"node_modules"}),
        ];
        for long_list in [false, true] {
            if long_list {
                rules.extend(
                    (0..160).map(|i| json!({"kind":"pattern","value":format!("unused-{i}")})),
                );
            }
            let exclusions = serde_json::from_value(json!({"hidden":true, "rules":rules})).unwrap();
            let result = backup(&exclusions);
            for name in keep {
                assert!(
                    result
                        .iter()
                        .any(|p| p.ends_with(&format!("/src [1]/{name}"))),
                    "{name}: {result:?}"
                );
            }
            for name in skip {
                assert!(
                    !result
                        .iter()
                        .any(|p| p.ends_with(&format!("/src [1]/{name}"))),
                    "{name}: {result:?}"
                );
            }
            assert!(result.iter().any(|p| p.ends_with("/second/file [1].txt")));
            assert!(!result.iter().any(|p| p.ends_with("/second/a.log")));
            assert!(!result
                .iter()
                .any(|p| p.ends_with("/.git") || p.ends_with("/hidden-folder")));
        }
        let unfiltered = backup(&Exclusions::default());
        for name in skip {
            assert!(
                unfiltered
                    .iter()
                    .any(|p| p.ends_with(&format!("/src [1]/{name}"))),
                "{name}"
            );
        }
    }
}
