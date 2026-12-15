#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;
mod exclusions;

use engine::{Result, Vault};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex};
use tauri::{ipc::Channel, Manager};
use tauri_plugin_dialog::DialogExt;

type Session = Mutex<Option<Vault>>;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Open {
        root: PathBuf,
        password: String,
        create: bool,
        expected: Option<String>,
        known: Vec<(PathBuf, String)>,
    },
    Lock,
    Snapshots,
    Backup {
        paths: Vec<String>,
        exclusions: exclusions::Exclusions,
    },
    List {
        id: String,
        path: String,
    },
    Restore {
        id: String,
        path: String,
        parent: PathBuf,
    },
    Check,
}

#[tauri::command]
async fn execute(app: tauri::AppHandle, action: Action, progress: Channel<Value>) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Session>();
        let mut session = state.try_lock().map_err(|_| "请等待当前操作完成。")?;
        let report = |data| {
            let _ = progress.send(data);
        };
        match action {
            Action::Open {
                root,
                password,
                create,
                expected,
                known,
            } => {
                let (binary, _) =
                    engine::detect().ok_or("未检测到 Restic，请先安装后重新检测。")?;
                Vault::connect(
                    &mut session,
                    &root,
                    password,
                    binary,
                    create,
                    expected,
                    known,
                )
            }
            Action::Lock => {
                *session = None;
                Ok(Value::Null)
            }
            other => {
                let vault = session.as_ref().ok_or("请先打开仓库。")?;
                let result = match other {
                    Action::Snapshots => vault.snapshots(),
                    Action::Backup { paths, exclusions } => {
                        vault.backup(&paths, &exclusions, &report)
                    }
                    Action::List { id, path } => vault.list(&id, &path),
                    Action::Restore { id, path, parent } => {
                        vault.restore(&id, &path, &parent, &report)
                    }
                    Action::Check => vault.check(&report),
                    _ => unreachable!(),
                };
                match result {
                    Err(message) if vault.invalidated() => {
                        *session = None;
                        Ok(json!({"identityError":message}))
                    }
                    result => result,
                }
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel() -> Result<()> {
    engine::interrupt()
}

#[tauri::command]
async fn folders(
    app: tauri::AppHandle,
    multiple: bool,
    title: String,
    files: bool,
) -> Result<Vec<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file().set_title(title);
        let paths = if files {
            dialog.blocking_pick_files().unwrap_or_default()
        } else if multiple {
            dialog.blocking_pick_folders().unwrap_or_default()
        } else {
            dialog.blocking_pick_folder().into_iter().collect()
        };
        paths
            .into_iter()
            .map(|p| p.into_path().map_err(|e| e.to_string()))
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn info(app: tauri::AppHandle) -> Result<Value> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let version = tauri::async_runtime::spawn_blocking(engine::detect)
        .await
        .map_err(|e| e.to_string())?
        .map(|(_, version)| version);
    Ok(json!({"version":version,"home":home,"windows":cfg!(windows)}))
}

fn main() {
    tauri::Builder::default()
        .manage(Session::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![execute, folders, info, cancel])
        .run(tauri::generate_context!())
        .expect("无法运行 ResticCabin");
}
