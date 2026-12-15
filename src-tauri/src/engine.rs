use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
};
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, String>;

// execute serializes all operations. Clear the PID before wait so that a
// concurrent stop request can never target a recycled process ID.
static RUNNING: Mutex<Option<u32>> = Mutex::new(None);

pub fn interrupt() -> Result<()> {
    let running = RUNNING.lock().unwrap();
    if let Some(pid) = *running {
        let status = Command::new("/bin/kill")
            .arg("-INT")
            .arg(pid.to_string())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("操作未能取消。".into());
        }
    }
    Ok(())
}

pub struct Vault {
    pub root: PathBuf,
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
    path.canonicalize().map_err(|e| e.to_string())
}

pub fn detect() -> Option<(PathBuf, String)> {
    let mut dirs: Vec<_> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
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
    find_restic(dirs)
}

fn find_restic(dirs: Vec<PathBuf>) -> Option<(PathBuf, String)> {
    dirs.into_iter()
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| {
            let path = dir.join("restic");
            if !path.is_file() {
                return None;
            }
            let result = Command::new(&path).arg("version").output().ok()?;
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

pub fn snapshot_id(id: &str) -> Result<&str> {
    if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err("快照编号无效。".into())
    }
}

fn literal(path: &str) -> Result<String> {
    if !path.starts_with('/') || path.split('/').any(|c| c == ".." || c == ".") {
        return Err("快照内路径无效。".into());
    }
    let mut pattern = String::new();
    for c in path.chars() {
        if "*?[\\]".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    Ok(pattern)
}

impl Vault {
    pub fn new(root: &Path, password: String, binary: PathBuf) -> Result<Self> {
        let password = Zeroizing::new(password);
        if password.trim().is_empty() || password.contains(['\r', '\n', '\0']) {
            return Err("请输入有效的单行密码。".into());
        }
        Ok(Self {
            root: directory(root)?,
            binary,
            password,
        })
    }

    // Never put passwords in argv or env.
    fn run(&self, args: &[&str], progress: &impl Fn(Value)) -> Result<Value> {
        let mut command = Command::new(&self.binary);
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
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let Ok(line) = line else {
                malformed = true;
                break;
            };
            if line.is_empty() {
                continue;
            }
            let Ok(data) = serde_json::from_str::<Value>(&line) else {
                malformed = true;
                continue;
            };
            match data["message_type"].as_str() {
                Some("status") => progress(data),
                Some("node") if args.first() == Some(&"ls") && data["path"] != args[2] => {
                    nodes.push(data)
                }
                Some("summary" | "initialized") => summary = data,
                _ if data.is_array() => summary = data,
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

    pub fn init(&self) -> Result<()> {
        let entries = fs::read_dir(&self.root).map_err(|e| e.to_string())?;
        for entry in entries {
            if entry.map_err(|e| e.to_string())?.file_name() != ".DS_Store" {
                return Err("新仓库需要空文件夹。已有备份请使用「打开仓库」。".into());
            }
        }
        self.run(&["init"], &|_| {})?;
        Ok(())
    }

    pub fn snapshots(&self) -> Result<Value> {
        let data = self.run(&["snapshots"], &|_| {})?;
        if !data.is_array() {
            return Err("无法读取快照列表。".into());
        }
        Ok(data)
    }

    pub fn check(&self, progress: &impl Fn(Value)) -> Result<Value> {
        self.run(&["check"], progress)
    }

    pub fn list(&self, id: &str, path: &str) -> Result<Value> {
        literal(path)?;
        self.run(&["ls", snapshot_id(id)?, path], &|_| {})
    }

    pub fn backup(&self, paths: &[String], progress: &impl Fn(Value)) -> Result<Value> {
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
        let mut args = vec!["backup", "--"];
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
        let pattern = literal(path)?;
        let parent = directory(parent)?;
        if parent.starts_with(&self.root) {
            return Err("请在仓库外选择恢复位置。".into());
        }
        let mut target = parent.join(format!("Restic-{}", &id[..8]));
        let mut n = 1;
        loop {
            match fs::create_dir(&target) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    n += 1;
                    target = parent.join(format!("Restic-{}-{n}", &id[..8]));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let mut args = vec![
            "restore",
            id,
            "--target",
            target.to_str().ok_or("恢复位置编码无效。")?,
            "--verify",
            "--overwrite",
            "never",
        ];
        if path != "/" {
            args.extend(["--include", &pattern])
        }
        let result = self
            .run(&args, progress)
            .map_err(|e| format!("{e}\n恢复未完成，请检查 {}", target.display()))?;
        if result["files_restored"].as_u64() == Some(0) {
            return Err("未匹配到待恢复的文件。".into());
        }
        Ok(json!({"target":target,"summary":result}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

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

    #[test]
    fn reject_invalid_inputs() {
        assert!(snapshot_id("latest").is_err());
        assert!(literal("/a/../b").is_err());
        assert!(Vault::new(Path::new("s3:example"), "test".into(), PathBuf::new()).is_err());
        let dir = tempdir().unwrap();
        assert!(Vault::new(dir.path(), "a\nb".into(), PathBuf::new()).is_err());
        let vault = Vault::new(dir.path(), "pass".into(), PathBuf::new()).unwrap();
        assert!(vault
            .backup(&[dir.path().to_string_lossy().into_owned()], &|_| {})
            .is_err());
        assert!(vault.backup(&[], &|_| {}).is_err());
        fs::write(dir.path().join("important"), b"abc").unwrap();
        assert!(vault.init().is_err());
    }

    #[test]
    #[ignore = "requires a system restic executable"]
    fn real_restic_round_trip() {
        let (binary, _) = detect().expect("请先安装 Restic");
        let dir = tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let repo = base.join("仓库");
        let source = base.join("photo [2026]");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(&source).unwrap();
        let selected = source.join("星*.txt");
        let other = source.join("星空.txt");
        fs::write(&selected, "你好").unwrap();
        fs::write(&other, "other").unwrap();
        let v = Vault::new(&repo, "密码 with spaces".into(), binary.clone()).unwrap();
        v.init().unwrap();
        assert_eq!(v.snapshots().unwrap(), json!([]));
        let wrong = Vault::new(&repo, "wrong".into(), binary).unwrap();
        assert!(wrong.snapshots().unwrap_err().contains("密码"));
        let noop = |_: Value| {};
        let backup = v.backup(&[source.display().to_string()], &noop).unwrap();
        let id = backup["snapshot_id"].as_str().unwrap();
        assert_eq!(v.snapshots().unwrap()[0]["id"], id);
        assert_eq!(
            v.list(id, source.to_str().unwrap())
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(v.restore(id, "/", &repo, &noop).is_err());
        let restore = |path: &str| {
            let result = v.restore(id, path, &base, &noop).unwrap();
            PathBuf::from(result["target"].as_str().unwrap())
        };
        let one = restore(selected.to_str().unwrap());
        let all = restore("/");
        assert_ne!(one, all);
        let restored = |root: &Path, file: &Path| root.join(file.strip_prefix("/").unwrap());
        assert_eq!(
            fs::read_to_string(restored(&one, &selected)).unwrap(),
            "你好"
        );
        assert!(!restored(&one, &other).exists());
        assert_eq!(fs::read_to_string(restored(&all, &other)).unwrap(), "other");
        assert_eq!(v.check(&noop).unwrap()["num_errors"], 0);
    }
}
