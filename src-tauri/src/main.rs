#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

#[derive(Default)]
struct Pty(Mutex<Option<Session>>);

#[derive(Clone, serde::Serialize)]
struct Output {
    id: u32,
    data: Vec<u8>,
}

const INSTALL: &str = "irm https://raw.githubusercontent.com/zerodha/kite-cli/main/scripts/install.ps1 | iex";

fn kite_path() -> Option<PathBuf> {
    let default = std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("Programs").join("kite").join("kite.exe"));
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join("kite.exe"));
    default.into_iter().chain(on_path).find(|p| p.is_file())
}

#[tauri::command]
fn kite_installed() -> bool {
    kite_path().is_some()
}

fn command(mode: &str) -> Result<CommandBuilder, String> {
    // Fixed modes only: the web view can never choose what gets executed.
    let powershell = |args: &[&str]| {
        let mut c = CommandBuilder::new("powershell.exe");
        c.arg("-NoLogo");
        c.args(args);
        c
    };
    if mode == "install" {
        return Ok(powershell(&["-NoExit", "-Command", INSTALL]));
    }
    let kite = kite_path().ok_or("Kite CLI is not installed yet.")?;
    let args: &[&str] = match mode {
        "tui" => &[],
        "login" => &["auth", "login"],
        "doctor" => &["doctor"],
        "upgrade" => &["upgrade"],
        "shell" => {
            let mut c = powershell(&["-NoExit", "-Command", "kite --help"]);
            let mut paths = vec![kite.parent().unwrap().to_path_buf()];
            paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
            c.env("PATH", std::env::join_paths(paths).map_err(|e| e.to_string())?);
            return Ok(c);
        }
        _ => return Err("unknown mode".into()),
    };
    let mut c = CommandBuilder::new(kite);
    c.args(args);
    Ok(c)
}

#[tauri::command]
fn start(app: AppHandle, pty: State<Pty>, id: u32, mode: String, cols: u16, rows: u16) -> Result<(), String> {
    let mut slot = pty.0.lock().unwrap();
    if let Some(mut old) = slot.take() {
        let _ = old.killer.kill();
    }
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let mut cmd = command(&mode)?;
    if let Some(home) = std::env::var_os("USERPROFILE") {
        cmd.cwd(home);
    }
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let killer = child.clone_killer();

    let output = app.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let _ = output.emit("pty-output", Output { id, data: buf[..n].to_vec() });
        }
    });
    std::thread::spawn(move || {
        let _ = child.wait();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = app.emit("pty-exit", id);
    });

    *slot = Some(Session { master: pair.master, writer, killer });
    Ok(())
}

#[tauri::command]
fn write(pty: State<Pty>, data: String) -> Result<(), String> {
    match pty.0.lock().unwrap().as_mut() {
        Some(s) => s.writer.write_all(data.as_bytes()).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
fn resize(pty: State<Pty>, cols: u16, rows: u16) -> Result<(), String> {
    match pty.0.lock().unwrap().as_ref() {
        Some(s) => s
            .master
            .resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| u.version))
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    if let Some(u) = update {
        u.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Pty::default())
        .invoke_handler(tauri::generate_handler![kite_installed, start, write, resize, check_update, install_update])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(mut s) = window.state::<Pty>().0.lock().unwrap().take() {
                    let _ = s.killer.kill();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start CLI Desk");
}
