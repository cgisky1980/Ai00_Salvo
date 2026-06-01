use std::path::Path;

use salvo::prelude::*;
use salvo::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;

#[derive(Debug, Deserialize)]
struct CompileRequest {
    vhost: String,
    path: String,
}

#[derive(Debug, Deserialize)]
struct CompileAllRequest {
    vhost: String,
    dir: String,
}

#[derive(Debug, Serialize)]
struct CompileResult {
    success: bool,
    output: Option<String>,
    size: Option<u64>,
    error: Option<String>,
    file: Option<String>,
}

#[handler]
pub async fn compile_script(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: CompileRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await;

    let vhost = match vhosts.iter().find(|v| v.name == body.vhost) {
        Some(v) => v.clone(),
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(format!("VHost '{}' not found", body.vhost));
            return;
        }
    };

    let root = match &vhost.root {
        Some(r) => r.clone(),
        None => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("VHost has no root directory configured");
            return;
        }
    };

    let ais_path = Path::new(&root).join(&body.path);

    let ext = std::path::Path::new(&body.path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if ext != "ais" && ext != "ailib" {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Only .ais and .ailib files can be compiled");
        return;
    }

    let source = match tokio::fs::read_to_string(&ais_path).await {
        Ok(s) => s,
        Err(e) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(format!("Failed to read .ais file: {}", e));
            return;
        }
    };

    let is_ais = ais_path.extension().and_then(|e| e.to_str()) == Some("ais");
    let out_ext = if is_ais { "aise" } else { "ailibc" };
    let out_path = ais_path.with_extension(out_ext);

    match ai00_script::compile_to_bytecode(&source, &out_path).await {
        Ok(size) => {
            res.render(Json(CompileResult {
                success: true,
                output: Some(out_path.to_string_lossy().to_string()),
                size: Some(size),
                error: None,
                file: Some(body.path.replace(
                    if is_ais { ".ais" } else { ".ailib" },
                    if is_ais { ".aise" } else { ".ailibc" },
                )),
            }));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(CompileResult {
                success: false,
                output: None,
                size: None,
                error: Some(format!("Compilation failed: {}", e)),
                file: Some(body.path),
            }));
        }
    }
}

#[handler]
pub async fn compile_all(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: CompileAllRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await;

    let vhost = match vhosts.iter().find(|v| v.name == body.vhost) {
        Some(v) => v.clone(),
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(format!("VHost '{}' not found", body.vhost));
            return;
        }
    };

    let root = match &vhost.root {
        Some(r) => r.clone(),
        None => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("VHost has no root directory configured");
            return;
        }
    };

    let dir_path = Path::new(&root).join(&body.dir);

    // Validate source directory exists
    if !dir_path.exists() || !dir_path.is_dir() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(format!("Directory not found: {}", body.dir));
        return;
    }

    let mut ais_files = Vec::new();
    match collect_ais_files(&dir_path, &mut ais_files).await {
        Ok(_) => {}
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to scan directory: {}", e));
            return;
        }
    }

    let mut results = Vec::new();
    for ais_path in &ais_files {
        let source = match tokio::fs::read_to_string(ais_path).await {
            Ok(s) => s,
            Err(e) => {
                results.push(CompileResult {
                    success: false,
                    output: None,
                    size: None,
                    error: Some(format!("Read failed: {}", e)),
                    file: Some(ais_path.to_string_lossy().to_string()),
                });
                continue;
            }
        };

        let is_ais = ais_path.extension().and_then(|e| e.to_str()) == Some("ais");
        let out_ext = if is_ais { "aise" } else { "ailibc" };
        let out_path = ais_path.with_extension(out_ext);
        let relative = ais_path
            .strip_prefix(&root)
            .unwrap_or(ais_path)
            .to_string_lossy()
            .to_string();

        match ai00_script::compile_to_bytecode(&source, &out_path).await {
            Ok(size) => {
                results.push(CompileResult {
                    success: true,
                    output: Some(out_path.to_string_lossy().to_string()),
                    size: Some(size),
                    error: None,
                    file: Some(relative.replace(".ais", ".aise")),
                });
            }
            Err(e) => {
                results.push(CompileResult {
                    success: false,
                    output: None,
                    size: None,
                    error: Some(format!("Compilation failed: {}", e)),
                    file: Some(relative),
                });
            }
        }
    }

    res.render(Json(results));
}

async fn collect_ais_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), std::io::Error> {
    let mut entries = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.is_dir() {
            Box::pin(collect_ais_files(&path, out)).await?;
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if ext == "ais" || ext == "ailib" {
                out.push(path);
            }
        }
    }
    Ok(())
}

#[handler]
pub async fn get_metrics(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let actor_count = state.script_scheduler.actor_count();
    let snapshot = state.script_scheduler.metrics.snapshot(actor_count);
    res.render(Json(snapshot));
}