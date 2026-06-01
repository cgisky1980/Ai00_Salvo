use std::io::Write as IoWrite;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use rquickjs::{
    async_with, AsyncContext, AsyncRuntime, Ctx, Function, Module, Object, Promise, Type,
    Value as JsValue, WriteOptions,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod actor;
pub mod annotation;
pub mod js_services;
pub mod modules;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptConfig {
    pub scripts_dir: String,
    pub modules_dir: String,
    pub timeout_secs: u64,
    pub js_memory_limit_mb: u64,
    pub enable_shell: bool,
    #[serde(default)]
    pub rate_limit: RateLimitConfig,
    #[serde(default)]
    pub metrics: MetricsConfig,
    pub databases: Vec<DatabaseConfig>,
}

impl Default for ScriptConfig {
    fn default() -> Self {
        Self {
            scripts_dir: "plugins".to_string(),
            modules_dir: "modules".to_string(),
            timeout_secs: 30,
            js_memory_limit_mb: 128,
            enable_shell: false,
            rate_limit: RateLimitConfig::default(),
            metrics: MetricsConfig::default(),
            databases: Vec::new(),
        }
    }
}

impl ScriptConfig {
    pub fn allowed_databases(&self) -> Vec<String> {
        self.databases.iter().map(|d| d.url.clone()).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub name: String,
    pub driver: String,
    pub url: String,
    pub max_connections: Option<u32>,
    pub min_connections: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_rate_limit_per_sec")]
    pub requests_per_sec: u32,
    #[serde(default)]
    pub per_script_enabled: bool,
    #[serde(default = "default_per_script_per_sec")]
    pub per_script_per_sec: u32,
}

fn default_rate_limit_per_sec() -> u32 { 100 }
fn default_per_script_per_sec() -> u32 { 10 }

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            requests_per_sec: 100,
            per_script_enabled: false,
            per_script_per_sec: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    #[serde(default)]
    pub enabled: bool,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self { enabled: false }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScriptMeta {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScriptResult {
    pub success: bool,
    pub data: serde_json::Value,
    pub error: Option<String>,
    pub res_status: Option<u16>,
    pub res_headers: Vec<(String, String)>,
    pub res_cookies: Vec<(String, String, String)>,
}

/// 解析后的脚本条目
#[derive(Debug, Clone)]
pub struct ScriptEntry {
    pub name: String,
    pub engine: String,
    pub desc: Option<String>,
    pub param_schema: Option<String>,
    pub response_schema: Option<String>,
    pub content: String,
}

pub struct ScriptEngine {
    scripts_dir: PathBuf,
    timeout: Duration,
    js_memory_limit_mb: u64,
    enable_shell: bool,
}

impl ScriptEngine {
    pub async fn new(config: ScriptConfig) -> Result<Self> {
        let scripts_dir = PathBuf::from(&config.scripts_dir);
        tokio::fs::create_dir_all(&scripts_dir).await.ok();
        Ok(Self {
            scripts_dir,
            timeout: Duration::from_secs(config.timeout_secs),
            js_memory_limit_mb: config.js_memory_limit_mb,
            enable_shell: config.enable_shell,
        })
    }

    pub async fn list_scripts(&self) -> Vec<ScriptMeta> {
        let mut scripts = Vec::new();
        if let Ok(mut entries) = tokio::fs::read_dir(&self.scripts_dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                if let Ok(metadata) = entry.metadata().await {
                    if metadata.is_file() {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.ends_with(".js") || name.ends_with(".ai00script") {
                                scripts.push(ScriptMeta {
                                    name: name.to_string(),
                                    description: format!("Script: {}", name),
                                });
                            }
                        }
                    }
                }
            }
        }
        scripts
    }

    pub async fn run_script(
        &self,
        name: &str,
        args: serde_json::Value,
        host_root: Option<PathBuf>,
    ) -> Result<ScriptResult> {
        let script_path = self.scripts_dir.join(name);
        let raw_content = match tokio::fs::read_to_string(&script_path).await {
            Ok(c) => c,
            Err(e) => {
                return Ok(ScriptResult {
                    success: false,
                    data: serde_json::Value::Null,
                    error: Some(format!("Failed to read script: {}", e)),
                    res_status: None,
                    res_headers: Vec::new(),
                    res_cookies: Vec::new(),
                });
            }
        };

        let entry = match parse_script_entry(name, &raw_content) {
            Some(e) => e,
            None => {
                return Ok(ScriptResult {
                    success: false,
                    data: serde_json::Value::Null,
                    error: Some("Failed to parse script entry".to_string()),
                    res_status: None,
                    res_headers: Vec::new(),
                    res_cookies: Vec::new(),
                });
            }
        };

        if entry.engine != "js" {
            return Ok(ScriptResult {
                success: false,
                data: serde_json::Value::Null,
                error: Some(format!("Unsupported engine: {}", entry.engine)),
                res_status: None,
                res_headers: Vec::new(),
                res_cookies: Vec::new(),
            });
        }

        let script_src = entry.content;
        let args_json = serde_json::to_string(&args)?;
        let timeout = self.timeout;
        let mem_limit = self.js_memory_limit_mb;
        let enable_shell = self.enable_shell;
        let host_root = host_root.map(|p| p.canonicalize().unwrap_or(p));

        let handle = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, anyhow::Error> {
            use futures::executor::block_on;
            block_on(async move {
                let rt = AsyncRuntime::new()
                    .map_err(|e| anyhow::anyhow!("JS init failed: {}", e))?;

                if mem_limit > 0 {
                    let limit = mem_limit as usize * 1024 * 1024;
                    rt.set_memory_limit(limit).await;
                }

                let js_ctx = AsyncContext::full(&rt)
                    .await
                    .map_err(|e| anyhow::anyhow!("JS context failed: {}", e))?;

                let exec_res: Result<serde_json::Value, anyhow::Error> = async_with!(js_ctx => |jsc| {
                    let global = jsc.globals();

                    // 注入 ai00 对象
                    let ai = Object::new(jsc.clone())?;
                    let jsc_for_fn = jsc.clone();

                    // ai00.call(service, payload)
                    let call_fn = Function::new(jsc.clone(), move |_jsc2: Ctx, service: String, payload: JsValue| -> rquickjs::Result<JsValue> {
                        if !enable_shell && (service.starts_with("os.shell") || service.starts_with("os.exec") || service.starts_with("os.spawn")) {
                            let err = Object::new(jsc_for_fn.clone())?;
                            err.set("code", 4609i32)?;
                            err.set("message", "Security: shell commands are disabled")?;
                            return Ok(err.into_value());
                        }
                        match service.as_str() {
                            "core.print" => {
                                let msg = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                                tracing::info!("[script] {}", msg);
                                Ok(JsValue::new_undefined(jsc_for_fn.clone()))
                            }
                            "core.env" => {
                                let name = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                                let val = std::env::var(&name).unwrap_or_default();
                                Ok(rquickjs::String::from_str(jsc_for_fn.clone(), &val)?.into_value())
                            }
                            "core.version" => {
                                let ver = env!("CARGO_PKG_VERSION");
                                Ok(rquickjs::String::from_str(jsc_for_fn.clone(), ver)?.into_value())
                            }
                            "os.info" => {
                                let mut sys = sysinfo::System::new_all();
                                sys.refresh_all();
                                let obj = Object::new(jsc_for_fn.clone())?;
                                obj.set("platform", std::env::consts::OS)?;
                                obj.set("hostname", sysinfo::System::host_name().unwrap_or_default().as_str())?;
                                obj.set("cpus", sys.cpus().len() as i32)?;
                                obj.set("memory_total", sys.total_memory() as i64)?;
                                obj.set("memory_used", sys.used_memory() as i64)?;
                                Ok(obj.into_value())
                            }
                            "db.query" => {
                                let payload_str = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                                let parsed: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
                                let sql = parsed.get("sql").and_then(|v| v.as_str()).unwrap_or("");
                                let db_path = parsed.get("db").and_then(|v| v.as_str()).unwrap_or(":memory:");
                                match rusqlite::Connection::open(db_path) {
                                    Ok(conn) => {
                                        let mut stmt = match conn.prepare(sql) {
                                            Ok(s) => s,
                                            Err(e) => {
                                                let err = Object::new(jsc_for_fn.clone())?;
                                                err.set("error", e.to_string())?;
                                                return Ok(err.into_value());
                                            }
                                        };
                                        let columns: Vec<String> = stmt.column_names().into_iter().map(|s| s.to_string()).collect();
                                        let rows = match stmt.query_map([], |row| {
                                            let mut vals = Vec::new();
                                            for i in 0..columns.len() {
                                                let val: String = row.get(i).unwrap_or_default();
                                                vals.push(val);
                                            }
                                            Ok(vals)
                                        }) {
                                            Ok(iter) => iter.filter_map(|r| r.ok()).collect::<Vec<_>>(),
                                            Err(e) => {
                                                let err = Object::new(jsc_for_fn.clone())?;
                                                err.set("error", e.to_string())?;
                                                return Ok(err.into_value());
                                            }
                                        };
                                        let obj = Object::new(jsc_for_fn.clone())?;
                                        let cols_arr = rquickjs::Array::new(jsc_for_fn.clone())?;
                                        for (i, c) in columns.into_iter().enumerate() {
                                            cols_arr.set(i, c)?;
                                        }
                                        let rows_arr = rquickjs::Array::new(jsc_for_fn.clone())?;
                                        for (i, row) in rows.into_iter().enumerate() {
                                            let row_arr = rquickjs::Array::new(jsc_for_fn.clone())?;
                                            for (j, v) in row.into_iter().enumerate() {
                                                row_arr.set(j, v)?;
                                            }
                                            rows_arr.set(i, row_arr)?;
                                        }
                                        obj.set("columns", cols_arr)?;
                                        obj.set("rows", rows_arr)?;
                                        Ok(obj.into_value())
                                    }
                                    Err(e) => {
                                        let err = Object::new(jsc_for_fn.clone())?;
                                        err.set("error", e.to_string())?;
                                        Ok(err.into_value())
                                    }
                                }
                            }
                            "db.exec" => {
                                let payload_str = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                                let parsed: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
                                let sql = parsed.get("sql").and_then(|v| v.as_str()).unwrap_or("");
                                let db_path = parsed.get("db").and_then(|v| v.as_str()).unwrap_or(":memory:");
                                match rusqlite::Connection::open(db_path) {
                                    Ok(conn) => {
                                        match conn.execute(sql, []) {
                                            Ok(rows_affected) => {
                                                let obj = Object::new(jsc_for_fn.clone())?;
                                                obj.set("rows_affected", rows_affected as i32)?;
                                                Ok(obj.into_value())
                                            }
                                            Err(e) => {
                                                let err = Object::new(jsc_for_fn.clone())?;
                                                err.set("error", e.to_string())?;
                                                Ok(err.into_value())
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        let err = Object::new(jsc_for_fn.clone())?;
                                        err.set("error", e.to_string())?;
                                        Ok(err.into_value())
                                    }
                                }
                            }
                            _ => {
                                let err = Object::new(jsc_for_fn.clone())?;
                                err.set("code", 4609i32)?;
                                err.set("message", format!("unsupported: {}", service))?;
                                Ok(err.into_value())
                            }
                        }
                    })?;
                    ai.set("call", call_fn)?;

                    ai.set("enable_shell", enable_shell)?;

                    // fs 模块
                    let fs = Object::new(jsc.clone())?;
                    let host_root_for_fs = host_root.clone();
                    let read_text_file_fn = Function::new(jsc.clone(), move |_ctx: Ctx, path: String| -> Result<String, rquickjs::Error> {
                        let target = PathBuf::from(&path);
                        if let Some(ref root) = host_root_for_fs {
                            if !validate_path_safety(&target, root) {
                                return Err(rquickjs::Error::new_from_js_message("Error", "String", "Security: path traversal denied"));
                            }
                        }
                        std::fs::read_to_string(&path).map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", e.to_string()))
                    })?;
                    fs.set("read_text_file", read_text_file_fn)?;
                    global.set("fs", fs)?;

                    global.set("ai00", ai)?;

                    // 注入 __args
                    let args_obj = json_to_jsvalue(jsc.clone(), &args_json)?;
                    global.set("__args", args_obj)?;

                    // 加载脚本为模块
                    let (module, init_promise) = Module::declare(jsc.clone(), "script", script_src.as_str())?.eval()?;
                    init_promise.finish::<()>()?;

                    // 优先 default 导出，回退 handle
                    let handle: Function = if let Ok(f) = module.get::<_, Function>("default") {
                        f
                    } else {
                        module.get::<_, Function>("handle")?
                    };

                    let p: Promise = handle.call(())?;
                    let val: JsValue = p.into_future::<JsValue>().await?;

                    let out_json = jsvalue_to_json(&jsc, val)?;
                    let _ = global.set("ai00", rquickjs::Null);
                    Ok::<serde_json::Value, anyhow::Error>(out_json)
                }).await.map_err(|e| anyhow::anyhow!("JS exec failed: {}", e));

                // 清理
                let _ = async_with!(js_ctx => |jsc| {
                    let global = jsc.globals();
                    let _ = global.set("ai00", rquickjs::Null);
                    let mut guard = 0u32;
                    while jsc.execute_pending_job() {
                        guard = guard.wrapping_add(1);
                        if guard > 10_000 { break; }
                    }
                    Ok::<(), rquickjs::Error>(())
                }).await;

                drop(js_ctx);
                rt.run_gc().await;
                exec_res
            })
        });

        let result = tokio::time::timeout(timeout, handle).await;

        match result {
            Ok(Ok(Ok(data))) => Ok(ScriptResult {
                success: true,
                data,
                error: None,
                res_status: None,
                res_headers: Vec::new(),
                res_cookies: Vec::new(),
            }),
            Ok(Ok(Err(e))) => Ok(ScriptResult {
                success: false,
                data: serde_json::Value::Null,
                error: Some(format!("Script error: {}", e)),
                res_status: None,
                res_headers: Vec::new(),
                res_cookies: Vec::new(),
            }),
            Ok(Err(_)) => Ok(ScriptResult {
                success: false,
                data: serde_json::Value::Null,
                error: Some("Script task panicked".to_string()),
                res_status: None,
                res_headers: Vec::new(),
                res_cookies: Vec::new(),
            }),
            Err(_) => Ok(ScriptResult {
                success: false,
                data: serde_json::Value::Null,
                error: Some("Script execution timed out".to_string()),
                res_status: None,
                res_headers: Vec::new(),
                res_cookies: Vec::new(),
            }),
        }
    }
}

/// 解析脚本文件内容
fn parse_script_entry(name: &str, content: &str) -> Option<ScriptEntry> {
    let ext = Path::new(name).extension().and_then(|s| s.to_str())?;
    match ext {
        "js" => Some(ScriptEntry {
            name: name.to_string(),
            engine: "js".to_string(),
            desc: None,
            param_schema: None,
            response_schema: None,
            content: content.to_string(),
        }),
        "ai00script" => {
            let mut lines = content.lines();
            let first = lines.next().unwrap_or("").trim();
            let engine = if first == "#!js" {
                "js"
            } else if first == "#!lua" {
                "lua"
            } else {
                return None;
            };
            let body_all = lines.collect::<Vec<_>>().join("\n");
            let trimmed = body_all.trim();
            const START: &str = "//script start";
            const END: &str = "//script end";
            let start = trimmed.find(START)?;
            let end = trimmed.rfind(END)?;
            if start >= end {
                return None;
            }
            let inner = trimmed[start + START.len()..end].trim().to_string();
            Some(ScriptEntry {
                name: name.to_string(),
                engine: engine.to_string(),
                desc: None,
                param_schema: None,
                response_schema: None,
                content: inner,
            })
        }
        _ => None,
    }
}

pub use crate::js_services::{jsvalue_to_json, json_to_jsvalue};

pub fn validate_path_safety(path: &Path, host_root: &Path) -> bool {
    let canonical = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let root_canonical = match host_root.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    canonical.starts_with(&root_canonical)
}

const AISE_MAGIC: &[u8; 6] = &[0xA1, 0x00, b'A', b'1', b'S', b'E'];
const AISE_VERSION: u32 = 2;

pub async fn compile_to_bytecode(source: &str, output_path: &Path) -> Result<u64> {
    let is_api = output_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e == "aise")
        .unwrap_or(false);
    let annotation = if is_api {
        crate::annotation::parse_api_annotations(source)
    } else {
        crate::annotation::parse_annotations(source)
    }
    .map_err(|e| anyhow::anyhow!("Annotation error: {}", e))?;

    let source = source.to_string();
    let output_path = output_path.to_path_buf();

    let handle = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        use futures::executor::block_on;
        block_on(async move {
            let rt = AsyncRuntime::new()
                .map_err(|e| anyhow::anyhow!("JS init failed: {}", e))?;

            let ctx = AsyncContext::full(&rt)
                .await
                .map_err(|e| anyhow::anyhow!("JS context failed: {}", e))?;

            let bytecode: Result<Vec<u8>> = async_with!(ctx => |jsc| {
                let script_src = resolve_script_source(&source);
                let (module, _init_promise) = Module::declare(jsc.clone(), "script", &*script_src)?
                    .eval()
                    .map_err(|e| anyhow::anyhow!("Module declare failed: {}", e))?;

                let bytecode = module.write(WriteOptions {
                    strip_source: true,
                    strip_debug: true,
                    ..Default::default()
                })
                .map_err(|e| anyhow::anyhow!("Bytecode write failed: {}", e))?;

                Ok::<Vec<u8>, anyhow::Error>(bytecode)
            }).await;

            drop(ctx);
            rt.run_gc().await;
            bytecode
        })
    });

    let bytecode = handle.await??;

    let full_bytecode = crate::annotation::embed_annotations_into_bytecode(&annotation, &bytecode);

    if let Some(parent) = output_path.parent() {
        tokio::fs::create_dir_all(parent).await.ok();
    }

    let tmp_ext = if is_api { "aise.tmp" } else { "ailibc.tmp" };
    let temp_path = output_path.with_extension(tmp_ext);
    std::fs::write(&temp_path, &full_bytecode)
        .map_err(|e| anyhow::anyhow!("Failed to write temp file: {}", e))?;
    std::fs::rename(&temp_path, &output_path)
        .map_err(|e| anyhow::anyhow!("Failed to rename temp file: {}", e))?;

    Ok(full_bytecode.len() as u64)
}

fn resolve_script_source(source: &str) -> String {
    let trimmed = source.trim_start();
    let without_annotation = if trimmed.starts_with("/**") {
        if let Some(end) = trimmed.find("*/") {
            trimmed[end + 2..].trim().to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    if without_annotation.starts_with("#!js") {
        let lines: Vec<&str> = without_annotation.lines().collect();
        if let Some(first) = lines.first() {
            if first.trim() == "#!js" {
                return lines[1..].join("\n");
            }
        }
    }
    without_annotation.to_string()
}
