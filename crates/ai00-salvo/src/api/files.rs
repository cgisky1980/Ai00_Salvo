use std::collections::HashMap;
use std::path::{Path, PathBuf};

use salvo::prelude::*;
use salvo::http::StatusCode;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

use crate::auth::Claims;
use crate::models::VHostConfig;
use crate::AppState;

const MAX_UPLOAD_SIZE: u64 = 10 * 1024 * 1024;
const ALLOWED_EXTENSIONS: &[&str] = &[
    "ais", "aise", "ailib", "ailibc",
    "html", "htm", "css", "js", "mjs",
    "json", "xml", "txt", "md", "csv",
    "png", "jpg", "jpeg", "gif", "svg", "ico", "webp",
    "woff", "woff2", "ttf", "eot",
];

#[derive(Debug, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: String,
}

#[derive(Debug, Serialize)]
pub struct FileContent {
    pub content: String,
    pub size: u64,
    pub modified: String,
}

#[derive(Debug, Deserialize)]
pub struct WriteFileBody {
    pub vhost: String,
    pub path: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct MkdirBody {
    pub vhost: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct RenameBody {
    pub vhost: String,
    pub old_path: String,
    pub new_path: String,
}

pub fn resolve_vhost_path(vhost_name: &str, sites_dir: &str, vhosts: &[VHostConfig], path: &str) -> Option<PathBuf> {
    let vhost = vhosts.iter().find(|v| v.name == vhost_name)?;
    let root = vhost.root.as_deref().unwrap_or("");
    let root_path = if root.is_empty() {
        PathBuf::from(sites_dir).join(vhost_name)
    } else if Path::new(root).is_absolute() {
        PathBuf::from(root)
    } else {
        PathBuf::from(sites_dir).join(root)
    };
    let clean_path = path.trim_start_matches('/');
    if clean_path.is_empty() {
        Some(root_path)
    } else {
        Some(root_path.join(clean_path))
    }
}

pub fn validate_path(root: &Path, target: &Path) -> bool {
    let target_canonical = match target.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let root_canonical = match root.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    target_canonical.starts_with(&root_canonical)
}

fn format_modified(metadata: &std::fs::Metadata) -> String {
    metadata
        .modified()
        .ok()
        .and_then(|t| {
            let datetime: DateTime<Utc> = t.into();
            Some(datetime.format("%Y-%m-%d %H:%M:%S").to_string())
        })
        .unwrap_or_default()
}

fn dir_size(path: &Path, depth: usize, max_depth: usize) -> u64 {
    if depth > max_depth {
        return 0;
    }
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_dir() {
                total += dir_size(&entry_path, depth + 1, max_depth);
            } else if entry_path.is_file() {
                total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    total
}

fn find_vhost_root(vhost_name: &str, sites_dir: &str, vhosts: &[VHostConfig]) -> Option<PathBuf> {
    let vhost = vhosts.iter().find(|v| v.name == vhost_name)?;
    let root = vhost.root.as_deref().unwrap_or("");
    let root_path = if root.is_empty() {
        PathBuf::from(sites_dir).join(vhost_name)
    } else if Path::new(root).is_absolute() {
        PathBuf::from(root)
    } else {
        PathBuf::from(sites_dir).join(root)
    };
    Some(root_path)
}

#[handler]
pub async fn list_files(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let vhost: String = req.query("vhost").unwrap_or_default();
    let path: String = req.query("path").unwrap_or("/".into());

    if vhost.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost parameter");
        return;
    }

    let root = match find_vhost_root(&vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = if path == "/" || path.is_empty() {
        root.clone()
    } else {
        root.join(path.trim_start_matches('/'))
    };

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if !target.exists() {
        res.status_code(StatusCode::NOT_FOUND);
        res.render("Path not found");
        return;
    }

    if !target.is_dir() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Path is not a directory");
        return;
    }

    let mut entries = Vec::new();
    if let Ok(dir) = std::fs::read_dir(&target) {
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let metadata = entry.metadata().ok();
            let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = if is_dir {
                let full_path = target.join(&name);
                tokio::task::spawn_blocking(move || {
                    dir_size(&full_path, 0, 10)
                }).await.unwrap_or(0)
            } else {
                metadata.as_ref().map(|m| m.len()).unwrap_or(0)
            };
            let modified = metadata
                .as_ref()
                .map(|m| format_modified(m))
                .unwrap_or_default();
            entries.push(FileEntry {
                name,
                is_dir,
                size,
                modified,
            });
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    res.render(Json(entries));
}

#[handler]
pub async fn read_file(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let vhost: String = req.query("vhost").unwrap_or_default();
    let path: String = req.query("path").unwrap_or_default();

    if vhost.is_empty() || path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost or path parameter");
        return;
    }

    let root = match find_vhost_root(&vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = root.join(path.trim_start_matches('/'));

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if !target.exists() || !target.is_file() {
        res.status_code(StatusCode::NOT_FOUND);
        res.render("File not found");
        return;
    }

    match std::fs::read_to_string(&target) {
        Ok(content) => {
            let metadata = target.metadata().ok();
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata.as_ref().map(|m| format_modified(m)).unwrap_or_default();
            res.render(Json(FileContent {
                content,
                size,
                modified,
            }));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to read file: {}", e));
        }
    }
}

#[handler]
pub async fn write_file(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let claims = depot.obtain::<Claims>().cloned().unwrap();
    if claims.role != "admin" && claims.role != "operator" {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json(serde_json::json!({
            "error": "Permission denied: viewer cannot write files"
        })));
        return;
    }

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let body: WriteFileBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    if body.vhost.is_empty() || body.path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost or path");
        return;
    }

    let root = match find_vhost_root(&body.vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = root.join(body.path.trim_start_matches('/'));

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if let Some(parent) = target.parent() {
        if !parent.exists() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render(format!("Failed to create parent directory: {}", e));
                return;
            }
        }
    }

    match std::fs::write(&target, &body.content) {
        Ok(_) => {
            res.render(Json(serde_json::json!({"status": "ok", "path": body.path})));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to write file: {}", e));
        }
    }
}

#[handler]
pub async fn delete_file(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let claims = depot.obtain::<Claims>().cloned().unwrap();
    if claims.role != "admin" && claims.role != "operator" {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json(serde_json::json!({
            "error": "Permission denied: viewer cannot write files"
        })));
        return;
    }

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let vhost: String = req.query("vhost").unwrap_or_default();
    let path: String = req.query("path").unwrap_or_default();

    if vhost.is_empty() || path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost or path parameter");
        return;
    }

    let root = match find_vhost_root(&vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = root.join(path.trim_start_matches('/'));

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if !target.exists() {
        res.status_code(StatusCode::NOT_FOUND);
        res.render("Path not found");
        return;
    }

    if target == root {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Cannot delete vhost root directory");
        return;
    }

    let result = if target.is_dir() {
        std::fs::remove_dir(&target)
    } else {
        std::fs::remove_file(&target)
    };

    match result {
        Ok(_) => {
            res.render(Json(serde_json::json!({"status": "ok", "path": path})));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to delete: {}", e));
        }
    }
}

#[handler]
pub async fn create_dir(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let claims = depot.obtain::<Claims>().cloned().unwrap();
    if claims.role != "admin" && claims.role != "operator" {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json(serde_json::json!({
            "error": "Permission denied: viewer cannot write files"
        })));
        return;
    }

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let body: MkdirBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    if body.vhost.is_empty() || body.path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost or path");
        return;
    }

    let root = match find_vhost_root(&body.vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = root.join(body.path.trim_start_matches('/'));

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    match std::fs::create_dir_all(&target) {
        Ok(_) => {
            res.render(Json(serde_json::json!({"status": "ok", "path": body.path})));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to create directory: {}", e));
        }
    }
}

#[handler]
pub async fn rename_file(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let claims = depot.obtain::<Claims>().cloned().unwrap();
    if claims.role != "admin" && claims.role != "operator" {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json(serde_json::json!({
            "error": "Permission denied: viewer cannot write files"
        })));
        return;
    }

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let body: RenameBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    if body.vhost.is_empty() || body.old_path.is_empty() || body.new_path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing required fields");
        return;
    }

    let root = match find_vhost_root(&body.vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let old_target = root.join(body.old_path.trim_start_matches('/'));
    let new_target = root.join(body.new_path.trim_start_matches('/'));

    if !validate_path(&root, &old_target) || !validate_path(&root, &new_target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if !old_target.exists() {
        res.status_code(StatusCode::NOT_FOUND);
        res.render("Source path not found");
        return;
    }

    if new_target.exists() {
        res.status_code(StatusCode::CONFLICT);
        res.render("Destination path already exists");
        return;
    }

    if let Some(parent) = new_target.parent() {
        if !parent.exists() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render(format!("Failed to create parent directory: {}", e));
                return;
            }
        }
    }

    match std::fs::rename(&old_target, &new_target) {
        Ok(_) => {
            res.render(Json(serde_json::json!({
                "status": "ok",
                "old_path": body.old_path,
                "new_path": body.new_path
            })));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to rename: {}", e));
        }
    }
}

#[handler]
pub async fn upload_file(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let claims = depot.obtain::<Claims>().cloned().unwrap();
    if claims.role != "admin" && claims.role != "operator" {
        res.status_code(StatusCode::FORBIDDEN);
        res.render(Json(serde_json::json!({
            "error": "Permission denied: viewer cannot write files"
        })));
        return;
    }

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let sites_dir = state.config.vhost.sites_dir.clone();
    let vhosts = state.vhosts.read().await.clone();

    let form_data = match req.form_data().await {
        Ok(fd) => fd,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(format!("Failed to parse form: {}", e));
            return;
        }
    };

    let vhost = form_data.fields.get("vhost").cloned().unwrap_or_default();
    let path = form_data.fields.get("path").cloned().unwrap_or_default();

    let file = match form_data.files.get("file") {
        Some(f) => f,
        None => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Missing file");
            return;
        }
    };

    if vhost.is_empty() || path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("Missing vhost or path");
        return;
    }

    let root = match find_vhost_root(&vhost, &sites_dir, &vhosts) {
        Some(r) => r,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let target = root.join(path.trim_start_matches('/'));

    if !validate_path(&root, &target) {
        res.status_code(StatusCode::FORBIDDEN);
        res.render("Path traversal detected");
        return;
    }

    if let Some(parent) = target.parent() {
        if !parent.exists() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render(format!("Failed to create parent directory: {}", e));
                return;
            }
        }
    }

    let file_name = file.name().unwrap_or("uploaded_file").to_string();
    let ext = std::path::Path::new(&file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if !ALLOWED_EXTENSIONS.contains(&ext) {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("File type not allowed");
        return;
    }
    let file_size = std::fs::metadata(file.path())
        .map(|m| m.len())
        .unwrap_or(0);
    if file_size > MAX_UPLOAD_SIZE {
        res.status_code(StatusCode::PAYLOAD_TOO_LARGE);
        res.render("File too large");
        return;
    }
    match std::fs::copy(file.path(), &target) {
        Ok(_) => {
            res.render(Json(serde_json::json!({
                "status": "ok",
                "path": path,
                "file_name": file_name
            })));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Failed to save file: {}", e));
        }
    }
}

#[derive(Debug, Deserialize)]
struct TestScriptRequest {
    vhost: String,
    path: String,
    method: String,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    body: Option<serde_json::Value>,
}

#[handler]
pub async fn test_script(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: TestScriptRequest = match req.parse_json().await {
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

    if !vhost.api_enabled {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("API is not enabled for this vhost");
        return;
    }

    let method = match reqwest::Method::from_bytes(body.method.as_bytes()) {
        Ok(m) => m,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(format!("Invalid method: {}", body.method));
            return;
        }
    };

    let url = format!("http://127.0.0.1:{}{}", vhost.listen, body.path);

    let client = reqwest::Client::new();
    let mut request = client.request(method, &url);

    for (k, v) in &body.headers {
        request = request.header(k.as_str(), v.as_str());
    }

    if let Some(ref json_body) = body.body {
        request = request.json(json_body);
    }

    let response = match request.send().await {
        Ok(r) => r,
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("Proxy request failed: {}", e));
            return;
        }
    };

    let status = response.status().as_u16();
    let mut response_headers = HashMap::new();
    for (k, v) in response.headers().iter() {
        response_headers.insert(k.to_string(), v.to_str().unwrap_or("").to_string());
    }

    let resp_body = response.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null);

    let result = serde_json::json!({
        "status": status,
        "headers": response_headers,
        "body": resp_body,
    });

    res.render(Json(result));
}

#[handler]
pub async fn get_annotations(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhost: String = req.query("vhost").unwrap_or_default();
    let path: String = req.query("path").unwrap_or_default();

    if vhost.is_empty() || path.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render("vhost and path are required");
        return;
    }

    let vhosts = state.vhosts.read().await;

    let vhost_config = match vhosts.iter().find(|v| v.name == vhost) {
        Some(v) => v.clone(),
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(format!("vhost not found: {}", vhost));
            return;
        }
    };

    let root = match &vhost_config.root {
        Some(r) => r.clone(),
        None => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("VHost has no root directory configured");
            return;
        }
    };

    let full_path = std::path::Path::new(&root).join(&path);

    let content = match tokio::fs::read_to_string(&full_path).await {
        Ok(c) => c,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(format!("Cannot read file: {}", e));
            return;
        }
    };

    let is_api = full_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e == "ais" || e == "aise")
        .unwrap_or(false);
    let annotation = if is_api {
        ai00_script::annotation::parse_api_annotations(&content)
    } else {
        ai00_script::annotation::parse_annotations(&content)
    };
    let annotation = match annotation {
        Ok(a) => a,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(format!("Annotation parse error: {}", e));
            return;
        }
    };

    res.render(Json(annotation));
}

#[derive(Debug, Deserialize)]
struct ParseAnnotationsBody {
    content: String,
}

#[handler]
pub async fn parse_annotations(req: &mut Request, _depot: &mut Depot, res: &mut Response) {
    let body: ParseAnnotationsBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let annotation = match ai00_script::annotation::parse_annotations(&body.content) {
        Ok(a) => a,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(format!("Annotation parse error: {}", e));
            return;
        }
    };

    res.render(Json(annotation));
}