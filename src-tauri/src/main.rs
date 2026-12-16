#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(target_os = "macos")]
mod gpu;
use optica::{
    studio::{Action, Studio},
    Answer, LensDrag,
};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
type Shared = Mutex<Studio>;
#[tauri::command]
fn snapshot(state: State<Shared>) -> Value {
    state.lock().unwrap().snapshot()
}
#[tauri::command]
async fn dispatch(app: AppHandle, action: Action) -> Answer<()> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<Shared>();
        // Search on a copy so the editor and floating views remain responsive.
        if matches!(action, Action::Explore { .. } | Action::Optimize { .. }) {
            let mut copy = state.lock().unwrap().clone();
            copy.dispatch(action)?;
            let mut s = state.lock().unwrap();
            if s.revision != copy.revision || s.mode != copy.mode {
                return Err("stale".to_string());
            }
            s.candidates = copy.candidates;
        } else {
            let mut s = state.lock().unwrap();
            let persist = !matches!(
                action,
                Action::Workspace { .. } | Action::Select { .. } | Action::InspectCamera { .. }
            );
            s.dispatch(action)?;
            if persist {
                checkpoint(&handle, &s)?
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| "worker")??;
    app.emit("changed", ()).map_err(|_| "event".into())
}
#[derive(serde::Deserialize)]
struct DrawRequest {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    viewport: f64,
    preview: Option<LensDrag>,
}

#[tauri::command]
fn draw(window: WebviewWindow, state: State<Shared>, spec: DrawRequest) -> Answer<Value> {
    if window.label() != "main" {
        return Err("window".into());
    }
    let DrawRequest {
        x,
        y,
        w,
        h,
        viewport,
        preview,
    } = spec;
    let scene = state.lock().unwrap().scene_preview(w, h, preview);
    #[cfg(target_os = "macos")]
    let native = gpu::draw(&window, &scene, x, y, viewport).is_some();
    #[cfg(not(target_os = "macos"))]
    let native = {
        let _ = (x, y, viewport);
        false
    };
    Ok(json!({"layout":scene.layout,"native":native}))
}
#[tauri::command]
async fn panel(app: AppHandle, name: String, open: bool) -> Answer<()> {
    if !["system", "inspector", "analysis"].contains(&name.as_str()) {
        return Err("panel".into());
    }
    if let Some(win) = app.get_webview_window(&name) {
        if open {
            win.set_focus().map_err(|_| "window")?
        } else {
            win.close().map_err(|_| "window")?
        }
    } else if open {
        let (w, h) = if name == "analysis" {
            (1080., 340.)
        } else {
            (320., 660.)
        };
        WebviewWindowBuilder::new(
            &app,
            &name,
            WebviewUrl::App(format!("index.html?panel={name}").into()),
        )
        .title(format!("Optica Studio · {name}"))
        .inner_size(w, h)
        .min_inner_size(255., 280.)
        .build()
        .map_err(|e| e.to_string())?;
        app.state::<Shared>().lock().unwrap().floating.push(name);
        app.emit("changed", ()).map_err(|_| "event")?;
    }
    Ok(())
}
#[tauri::command]
async fn file(app: AppHandle, kind: String) -> Answer<bool> {
    let state = app.state::<Shared>();
    if kind == "open" {
        let Some(file) = rfd::AsyncFileDialog::new()
            .add_filter("Optica", &["json"])
            .pick_file()
            .await
        else {
            return Ok(false);
        };
        let path = file.path();
        if std::fs::metadata(path).map_err(|_| "file")?.len() > 1024 * 1024 {
            return Err("document".into());
        }
        let doc = serde_json::from_slice(&std::fs::read(path).map_err(|_| "file")?)
            .map_err(|_| "document")?;
        {
            let mut s = state.lock().unwrap();
            s.dispatch(Action::Load { doc })?;
            checkpoint(&app, &s)?;
        }
        app.emit("changed", ()).map_err(|_| "event")?;
    } else {
        let data = state.lock().unwrap().export(&kind)?;
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(format!("Optica.{kind}"))
            .add_filter("Optica", &[&kind])
            .save_file()
            .await
        else {
            return Ok(false);
        };
        std::fs::write(file.path(), data).map_err(|_| "file")?;
    }
    Ok(true)
}
fn checkpoint(app: &AppHandle, s: &Studio) -> Answer<()> {
    let dir = app.path().app_local_data_dir().map_err(|_| "file")?;
    std::fs::create_dir_all(&dir).map_err(|_| "file")?;
    let tmp = dir.join("session.tmp");
    std::fs::write(&tmp, s.session()?).map_err(|_| "file")?;
    std::fs::rename(tmp, dir.join("session.json")).map_err(|_| "file".into())
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let session = app.path().app_local_data_dir()?.join("session.json");
            let initial = std::fs::read(session)
                .ok()
                .and_then(|data| Studio::restore(&data).ok())
                .unwrap_or_default();
            app.manage(Mutex::new(initial));
            Ok(())
        })
        .register_uri_scheme_protocol("scene", |ctx, req| {
            let path: Vec<_> = req
                .uri()
                .path()
                .trim_start_matches('/')
                .split('/')
                .collect();
            let s = ctx.app_handle().state::<Shared>();
            let svg = match path.as_slice() {
                [w, h, tail @ ..] => w
                    .parse()
                    .ok()
                    .zip(h.parse().ok())
                    .map(|(w, h)| {
                        s.lock()
                            .unwrap()
                            .scene_preview(w, h, LensDrag::from_path(tail))
                            .editor_svg()
                    })
                    .unwrap_or_default(),
                _ => String::new(),
            };
            tauri::http::Response::builder()
                .header("Content-Type", "image/svg+xml")
                .header("Cache-Control", "no-store")
                .body(svg.into_bytes())
                .unwrap()
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let app = window.app_handle();
                if window.label() == "main" {
                    app.exit(0);
                    return;
                }
                app.state::<Shared>()
                    .lock()
                    .unwrap()
                    .floating
                    .retain(|p| p != window.label());
                let _ = app.emit("changed", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot, dispatch, draw, panel, file
        ])
        .run(tauri::generate_context!())
        .expect("Optica Studio");
}
