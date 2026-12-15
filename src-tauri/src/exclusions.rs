use crate::engine::Result;
use glob::Pattern;
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default, Deserialize)]
pub struct Exclusions {
    pub hidden: bool,
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
enum Rule {
    File(PathBuf),
    Folder(PathBuf),
    Pattern(String),
}

// Restic uses Go's filepath.Match. On Windows, a backslash is a separator.
pub fn literal(value: &str) -> String {
    #[cfg(windows)]
    return value.replace('[', "[[]");
    #[cfg(unix)]
    {
        let mut pattern = String::new();
        for c in value.chars() {
            if "*?[\\]".contains(c) {
                pattern.push('\\');
            }
            pattern.push(c);
        }
        pattern
    }
}

fn exact(path: &Path) -> Result<String> {
    Ok(literal(path.to_str().ok_or("排除路径编码无效。")?))
}

#[cfg(target_os = "macos")]
fn is_hidden(metadata: &fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_HIDDEN: u32 = 0x8000;
    metadata.st_flags() & UF_HIDDEN != 0
}

#[cfg(windows)]
fn is_hidden(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

impl Exclusions {
    pub fn patterns(
        &self,
        sources: &[PathBuf],
        cancelled: impl Fn() -> bool,
    ) -> Result<Vec<String>> {
        let mut paths = HashSet::new();
        let mut names = Vec::new();
        for rule in &self.rules {
            match rule {
                Rule::File(path) | Rule::Folder(path) => {
                    if !path.is_absolute() {
                        return Err("请选择要排除的文件或文件夹。".into());
                    }
                    // Canonicalize the parent only. A selected symlink is not its target.
                    let mut path = path.clone();
                    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
                        if let Ok(parent) = dunce::canonicalize(parent) {
                            path = parent.join(name);
                        }
                    }
                    if sources.contains(&path) {
                        return Err(format!(
                            "不能排除备份来源本身，请取消勾选该来源。\n{}",
                            path.display()
                        ));
                    }
                    if !sources.iter().any(|s| path.starts_with(s)) {
                        return Err(format!(
                            "排除路径不在已选来源内，请检查排除规则。\n{}",
                            path.display()
                        ));
                    }
                    paths.insert(path);
                }
                Rule::Pattern(name) => {
                    if name.trim().is_empty()
                        || matches!(name.as_str(), "." | ".." | "*")
                        || name.contains(['/', '\\', '[', ']', '\r', '\n', '\0'])
                        || name.contains("**")
                    {
                        return Err(format!("无效的名称规则「{name}」，可用 * 或 ? 匹配名称。"));
                    }
                    names.push(Pattern::new(name).map_err(|e| e.to_string())?);
                }
            }
        }

        let mut patterns = paths.iter().map(|p| exact(p)).collect::<Result<Vec<_>>>()?;
        if self.hidden {
            names.push(Pattern::new(".*").unwrap());
        }
        // Anchor every name rule below each source, never at its ancestors.
        for source in sources {
            let prefix = exact(source)?;
            let prefix = prefix.trim_end_matches(std::path::MAIN_SEPARATOR);
            for name in &names {
                patterns.push(format!("{prefix}/**/{}", name.as_str()));
            }
        }

        // Restic has no filter for Finder's hidden flag or Windows' hidden attribute.
        // Skip excluded trees and never follow symlinks while collecting these paths.
        if self.hidden && cfg!(any(target_os = "macos", windows)) {
            let mut pending = sources.to_vec();
            while let Some(dir) = pending.pop() {
                let failure =
                    |e| format!("无法检查隐藏项目，请确认读取权限。\n{}\n{e}", dir.display());
                for entry in fs::read_dir(&dir).map_err(failure)? {
                    if cancelled() {
                        return Err("操作已取消。".into());
                    }
                    let entry = entry.map_err(failure)?;
                    let path = entry.path();
                    let filename = entry.file_name();
                    if paths.contains(&path)
                        || names.iter().any(|n| n.matches_path(Path::new(&filename)))
                    {
                        continue;
                    }
                    let metadata = match entry.metadata() {
                        Ok(metadata) => metadata,
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(failure(e)),
                    };
                    if is_hidden(&metadata) {
                        patterns.push(exact(&path)?);
                    } else if metadata.is_dir() && !metadata.is_symlink() {
                        pending.push(path);
                    }
                }
            }
        }
        Ok(patterns)
    }
}

// Spill long lists to a private, short-lived file to stay below command-line limits.
pub fn write_long_list(patterns: &mut Vec<String>) -> Result<Option<NamedTempFile>> {
    if patterns.iter().map(|p| p.len() + 14).sum::<usize>() < 12_000 {
        return Ok(None);
    }
    let mut file = NamedTempFile::new().map_err(|e| e.to_string())?;
    let needs_argument = |p: &String| p.contains(['\n', '\r']) || p.trim_end() != p;
    for pattern in patterns.iter() {
        if needs_argument(pattern) {
            continue;
        }
        // Restic expands environment variables in --exclude-file, but not --exclude.
        writeln!(file, "{}", pattern.replace('$', "$$")).map_err(|e| e.to_string())?;
    }
    patterns.retain(needs_argument);
    patterns.push(exact(
        &dunce::canonicalize(file.path()).map_err(|e| e.to_string())?,
    )?);
    Ok(Some(file))
}
