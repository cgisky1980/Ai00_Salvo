use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use rquickjs::{
    async_with, AsyncContext, AsyncRuntime, Ctx, Function, Module, Object, Promise, Type,
    Value as JsValue,
};
use rusqlite::Connection;
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use crate::{ScriptConfig, ScriptResult};

const AISE_MAGIC: &[u8; 6] = &[0xA1, 0x00, b'A', b'1', b'S', b'E'];

#[derive(Debug, Clone)]
pub struct RequestContext {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body_json: Option<serde_json::Value>,
    pub body_raw: Option<String>,
    pub cookies: HashMap<String, String>,
    pub params: HashMap<String, String>,
    pub host_root: PathBuf,
    pub remote_addr: String,
}

pub struct ScriptTask {
    pub req_ctx: RequestContext,
    pub resp_tx: oneshot::Sender<ScriptResult>,
}

pub struct ActorState {
    pub db_pools: HashMap<String, Arc<Mutex<Connection>>>,
    pub config: serde_json::Value,
    pub allowed_databases: Vec<String>,
}

impl ActorState {
    pub fn new(config: serde_json::Value, allowed_databases: Vec<String>) -> Self {
        Self {
            db_pools: HashMap::new(),
            config,
            allowed_databases,
        }
    }
}

pub struct ScriptActor {
    pub path: String,
    pub state: ActorState,
    pub request_tx: tokio::sync::mpsc::Sender<ScriptTask>,
    pub created_at: Instant,
    pub last_used: Arc<RwLock<Instant>>,
    pub cancel_token: tokio_util::sync::CancellationToken,
}

impl ScriptActor {
    pub fn spawn(
        path: String,
        state: ActorState,
        max_pending: usize,
        memory_limit_mb: u64,
    ) -> Result<Arc<Self>> {
        let (tx, mut rx) = mpsc::channel::<ScriptTask>(max_pending.max(1));
        let cancel_token = CancellationToken::new();
        let cancel = cancel_token.clone();
        let last_used = Arc::new(RwLock::new(Instant::now()));
        let last_used_clone = last_used.clone();
        let path_clone = path.clone();
        let path_clone2 = path.clone();
        let bytecode_path = PathBuf::from(&path);
        let allowed_databases = state.allowed_databases.clone();
        let db_pools: Arc<RwLock<HashMap<String, Arc<Mutex<Connection>>>>> =
            Arc::new(RwLock::new(HashMap::new()));
        {
            let mut pools = db_pools.write().unwrap();
            for db_path in &allowed_databases {
                if let Ok(conn) = Connection::open(db_path) {
                    pools.insert(db_path.clone(), Arc::new(Mutex::new(conn)));
                }
            }
        }

        let actor = Arc::new(Self {
            path,
            state,
            request_tx: tx,
            created_at: Instant::now(),
            last_used,
            cancel_token,
        });

        tokio::task::spawn_blocking(move || {
            let handle = tokio::runtime::Handle::current();
            let result: Result<()> = handle.block_on(async move {
                let rt = AsyncRuntime::new()
                    .map_err(|e| anyhow::anyhow!("JS init failed: {}", e))?;

                if memory_limit_mb > 0 {
                    let limit = memory_limit_mb as usize * 1024 * 1024;
                    rt.set_memory_limit(limit).await;
                }

                let js_bytecode = match load_and_verify_bytecode(&bytecode_path) {
                    Ok(bc) => bc,
                    Err(e) => {
                        tracing::error!("Failed to load bytecode {}: {}", path_clone, e);
                        return Err(e);
                    }
                };

                loop {
                    tokio::select! {
                        _ = cancel.cancelled() => {
                            break;
                        }
                        task = rx.recv() => {
                            match task {
                                Some(task) => {
                                    *last_used_clone.write().unwrap() = Instant::now();
                                    let _ = Self::execute_one(
                                        &rt,
                                        &js_bytecode,
                                        &allowed_databases,
                                        &db_pools,
                                        task,
                                        &path_clone,
                                    ).await;
                                }
                                None => {
                                    break;
                                }
                            }
                        }
                    }
                }

                rt.run_gc().await;
                Ok(())
            });

            if let Err(e) = result {
                tracing::error!("ScriptActor loop error for {}: {}", path_clone2, e);
            }

            let _ = handle.block_on(async {
                let rt = AsyncRuntime::new().ok();
                drop(rt);
            });
        });

        Ok(actor)
    }

    async fn execute_one(
        rt: &AsyncRuntime,
        js_bytecode: &[u8],
        allowed_databases: &[String],
        db_pools: &Arc<RwLock<HashMap<String, Arc<Mutex<Connection>>>>>,
        task: ScriptTask,
        script_path: &str,
    ) -> Result<()> {
        let ScriptTask { req_ctx, resp_tx } = task;

        let annotation = crate::annotation::extract_annotations_from_bytecode(js_bytecode)
            .unwrap_or_default();

        let route_prefix = compute_route_prefix(script_path, &req_ctx.host_root);
        let remaining = compute_remaining_path(&req_ctx.path, &route_prefix);

        let mut req_ctx = req_ctx;
        match extract_params_from_context(&annotation.params, &req_ctx, &remaining) {
            Ok(params) => {
                req_ctx.params = params;
            }
            Err(errors) => {
                let _ = resp_tx.send(ScriptResult {
                    success: false,
                    data: serde_json::json!({
                        "error": "Parameter validation failed",
                        "details": errors
                    }),
                    error: Some("Parameter validation failed".to_string()),
                    res_status: Some(400),
                    res_headers: Vec::new(),
                    res_cookies: Vec::new(),
                });
                return Ok(());
            }
        }

        let ctx = AsyncContext::full(rt)
            .await
            .map_err(|e| anyhow::anyhow!("JS context failed: {}", e))?;

        let result: Result<ScriptResult> = async_with!(ctx => |jsc| {
            let global = jsc.globals();

            let module = unsafe { Module::load(jsc.clone(), js_bytecode) }
                .map_err(|e| anyhow::anyhow!("Module load failed: {}", e))?;

            let handle_fn: Function = if let Ok(f) = module.get::<_, Function>("default") {
                f
            } else {
                module.get::<_, Function>("handle")
                    .map_err(|e| anyhow::anyhow!("No default or handle export: {}", e))?
            };

            let res_state = inject_ai00_objects(&jsc, &req_ctx, allowed_databases, db_pools)?;

            let p: Promise = handle_fn.call(())
                .map_err(|e| anyhow::anyhow!("Handle call failed: {}", e))?;
            let val: JsValue = p.into_future::<JsValue>().await
                .map_err(|e| anyhow::anyhow!("Promise resolution failed: {}", e))?;

            let out_json = jsvalue_to_json(&jsc, val)?;

            let _ = global.set("ai00", rquickjs::Null);

            let rs = res_state.borrow();
            let res_status = Some(rs.status);
            let res_headers = rs.headers.clone();
            let res_cookies = rs.cookies.clone();
            drop(rs);

            Ok::<ScriptResult, anyhow::Error>(ScriptResult {
                success: true,
                data: out_json,
                error: None,
                res_status,
                res_headers,
                res_cookies,
            })
        }).await;

        let final_result = match result {
            Ok(r) => r,
            Err(e) => {
                async_with!(ctx => |jsc| {
                    let global = jsc.globals();
                    let _ = global.set("ai00", rquickjs::Null);
                    let mut guard = 0u32;
                    while jsc.execute_pending_job() {
                        guard = guard.wrapping_add(1);
                        if guard > 10_000 { break; }
                    }
                    Ok::<(), rquickjs::Error>(())
                }).await.ok();

                ScriptResult {
                    success: false,
                    data: serde_json::Value::Null,
                    error: Some(format!("Script error: {}", e)),
                    res_status: None,
                    res_headers: Vec::new(),
                    res_cookies: Vec::new(),
                }
            }
        };

        let _ = resp_tx.send(final_result);

        drop(ctx);
        rt.run_gc().await;

        Ok(())
    }
}

fn load_and_verify_bytecode(path: &std::path::Path) -> Result<Vec<u8>> {
    let raw = std::fs::read(path)
        .map_err(|e| anyhow::anyhow!("Failed to read bytecode file {}: {}", path.display(), e))?;

    if raw.len() < AISE_MAGIC.len() + 4 + 32 {
        anyhow::bail!("Bytecode file too short: {}", path.display());
    }

    if &raw[..AISE_MAGIC.len()] != AISE_MAGIC {
        anyhow::bail!("Invalid AISE magic in: {}", path.display());
    }

    let offset = AISE_MAGIC.len() + 4 + 32;
    Ok(raw[offset..].to_vec())
}

fn resolve_module_path(current_script: &str, import_specifier: &str, host_root: &PathBuf, dev_mode: bool) -> Option<PathBuf> {
    let current_dir = PathBuf::from(current_script).parent().unwrap_or(Path::new("/")).to_path_buf();
    
    let resolved = if import_specifier.starts_with("./") || import_specifier.starts_with("../") {
        current_dir.join(import_specifier)
    } else {
        return None;
    };

    let resolved = resolved.canonicalize().ok()?;
    
    if !resolved.starts_with(host_root.canonicalize().ok()?) {
        return None;
    }

    let ext = resolved.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext == "ais" || ext == "aise" || ext == "ailib" || ext == "ailibc" {
        return Some(resolved);
    }

    if dev_mode {
        let aise_path = resolved.with_extension("aise");
        if aise_path.exists() {
            return Some(aise_path);
        }
        let ais_path = resolved.with_extension("ais");
        if ais_path.exists() {
            return Some(ais_path);
        }
        let ailibc_path = resolved.with_extension("ailibc");
        if ailibc_path.exists() {
            return Some(ailibc_path);
        }
        let ailib_path = resolved.with_extension("ailib");
        if ailib_path.exists() {
            return Some(ailib_path);
        }
    } else {
        let aise_path = resolved.with_extension("aise");
        if aise_path.exists() {
            return Some(aise_path);
        }
        let ailibc_path = resolved.with_extension("ailibc");
        if ailibc_path.exists() {
            return Some(ailibc_path);
        }
    }

    None
}

fn compute_route_prefix(script_path: &str, host_root: &Path) -> String {
    let script = Path::new(script_path);
    let rel = script.strip_prefix(host_root).unwrap_or(script);
    let stem = rel.with_extension("");
    let route = format!("/{}", stem.display());
    let route = route.replace('\\', "/");
    if route == "/index" {
        "/".to_string()
    } else if route.ends_with("/index") {
        route[..route.len() - 6].to_string()
    } else {
        route
    }
}

fn compute_remaining_path(request_path: &str, route_prefix: &str) -> Vec<String> {
    let route = route_prefix.trim_end_matches('/');
    let path = request_path.trim_end_matches('/');

    if path == route || path.is_empty() {
        return Vec::new();
    }

    if let Some(rest) = path.strip_prefix(route) {
        let rest = rest.trim_start_matches('/');
        if rest.is_empty() {
            return Vec::new();
        }
        rest.split('/').map(|s| s.to_string()).collect()
    } else {
        Vec::new()
    }
}

fn apply_sanitizers(value: &mut String, sanitizers: &[crate::annotation::Sanitizer]) {
    for sanitizer in sanitizers {
        match sanitizer {
            crate::annotation::Sanitizer::Trim => {
                *value = value.trim().to_string();
            }
            crate::annotation::Sanitizer::Lower => {
                *value = value.to_lowercase();
            }
            crate::annotation::Sanitizer::Upper => {
                *value = value.to_uppercase();
            }
            crate::annotation::Sanitizer::Allow(chars) => {
                let mut allowed = String::new();
                for ch in value.chars() {
                    let ch_str = ch.to_string();
                    let mut keep = false;
                    for pattern in chars {
                        if pattern == &ch_str {
                            keep = true;
                            break;
                        }
                        if pattern == "a-z" && ch.is_ascii_lowercase() {
                            keep = true;
                            break;
                        }
                        if pattern == "A-Z" && ch.is_ascii_uppercase() {
                            keep = true;
                            break;
                        }
                        if pattern == "0-9" && ch.is_ascii_digit() {
                            keep = true;
                            break;
                        }
                        if pattern.len() == 1 && pattern.contains(ch) {
                            keep = true;
                            break;
                        }
                    }
                    if keep {
                        allowed.push(ch);
                    }
                }
                *value = allowed;
            }
            crate::annotation::Sanitizer::Block(chars) => {
                for ch in chars {
                    *value = value.replace(ch.as_str(), "");
                }
            }
            crate::annotation::Sanitizer::Escape(kind) => {
                match kind {
                    crate::annotation::EscapeKind::Html => {
                        *value = value
                            .replace('&', "&amp;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;")
                            .replace('"', "&quot;")
                            .replace('\'', "&#39;");
                    }
                    crate::annotation::EscapeKind::Url => {
                        *value = urlencoding(value);
                    }
                    crate::annotation::EscapeKind::Js => {
                        let mut escaped = String::new();
                        for ch in value.chars() {
                            match ch {
                                '\\' => escaped.push_str("\\\\"),
                                '\'' => escaped.push_str("\\'"),
                                '"' => escaped.push_str("\\\""),
                                '\n' => escaped.push_str("\\n"),
                                '\r' => escaped.push_str("\\r"),
                                _ => escaped.push(ch),
                            }
                        }
                        *value = escaped;
                    }
                }
            }
        }
    }
}

fn urlencoding(input: &str) -> String {
    let mut result = String::new();
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            b' ' => result.push('+'),
            _ => {
                result.push('%');
                result.push_str(&format!("{:02X}", byte));
            }
        }
    }
    result
}

fn apply_validators(
    value: &str,
    param_name: &str,
    param_type: &crate::annotation::ParamType,
    validators: &[crate::annotation::Validator],
) -> Vec<String> {
    let mut errors = Vec::new();

    for validator in validators {
        match validator {
            crate::annotation::Validator::Min(v) => {
                if let Ok(num) = value.parse::<f64>() {
                    if num < *v {
                        errors.push(format!("{}: min: expected >= {}, got {}", param_name, v, num));
                    }
                } else {
                    errors.push(format!("{}: min: not a valid number", param_name));
                }
            }
            crate::annotation::Validator::Max(v) => {
                if let Ok(num) = value.parse::<f64>() {
                    if num > *v {
                        errors.push(format!("{}: max: expected <= {}, got {}", param_name, v, num));
                    }
                } else {
                    errors.push(format!("{}: max: not a valid number", param_name));
                }
            }
            crate::annotation::Validator::MinLen(v) => {
                let len = value.chars().count();
                if len < *v {
                    errors.push(format!("{}: minLen: expected >= {}, got {}", param_name, v, len));
                }
            }
            crate::annotation::Validator::MaxLen(v) => {
                let len = value.chars().count();
                if len > *v {
                    errors.push(format!("{}: maxLen: expected <= {}, got {}", param_name, v, len));
                }
            }
            crate::annotation::Validator::Pattern(re) => {
                match regex::Regex::new(re) {
                    Ok(rx) => {
                        if !rx.is_match(value) {
                            errors.push(format!("{}: pattern: value does not match {}", param_name, re));
                        }
                    }
                    Err(e) => {
                        errors.push(format!("{}: pattern: invalid regex '{}': {}", param_name, re, e));
                    }
                }
            }
            crate::annotation::Validator::Enum(vals) => {
                if !vals.iter().any(|v| v == value) {
                    errors.push(format!(
                        "{}: enum: must be one of [{}], got '{}'",
                        param_name,
                        vals.join(", "),
                        value
                    ));
                }
            }
            crate::annotation::Validator::MinItems(_) | crate::annotation::Validator::MaxItems(_) => {
                let _ = param_type;
            }
        }
    }

    errors
}

fn extract_params_from_context(
    params: &[crate::annotation::ParamDef],
    req_ctx: &RequestContext,
    remaining_path: &[String],
) -> Result<HashMap<String, String>, Vec<String>> {
    let mut result = HashMap::new();
    let mut errors = Vec::new();
    let mut path_idx = 0usize;

    for param in params {
        let mut raw_value: Option<String> = match &param.source {
            crate::annotation::ParamSource::Path => {
                if path_idx < remaining_path.len() {
                    let v = remaining_path[path_idx].clone();
                    path_idx += 1;
                    Some(v)
                } else {
                    None
                }
            }
            crate::annotation::ParamSource::Query => {
                req_ctx.query.get(&param.name).cloned()
            }
            crate::annotation::ParamSource::Header => {
                req_ctx.headers.get(&param.name.to_lowercase()).cloned()
            }
            crate::annotation::ParamSource::Body => {
                req_ctx.body_json.as_ref().map(|v| v.to_string())
            }
            crate::annotation::ParamSource::BodyField(field) => {
                req_ctx.body_json.as_ref().and_then(|v| {
                    v.get(field).map(|val| {
                        if val.is_string() {
                            val.as_str().unwrap_or("").to_string()
                        } else {
                            val.to_string()
                        }
                    })
                })
            }
            crate::annotation::ParamSource::Cookie => {
                req_ctx.cookies.get(&param.name).cloned()
            }
        };

        if raw_value.is_none() {
            if param.required && param.default_value.is_none() {
                errors.push(format!("{}: required parameter is missing", param.name));
                continue;
            }
            if let Some(ref default) = param.default_value {
                raw_value = Some(default.clone());
            } else {
                continue;
            }
        }

        let mut value = raw_value.unwrap();

        apply_sanitizers(&mut value, &param.constraints.sanitizers);

        if value.is_empty() && param.required {
            errors.push(format!("{}: required parameter is empty after sanitization", param.name));
            continue;
        }

        let validator_errors = apply_validators(&value, &param.name, &param.param_type, &param.constraints.validators);
        errors.extend(validator_errors);

        result.insert(param.name.clone(), value);
    }

    if errors.is_empty() {
        Ok(result)
    } else {
        Err(errors)
    }
}

fn inject_ai00_objects<'js>(
    jsc: &Ctx<'js>,
    req_ctx: &RequestContext,
    allowed_databases: &[String],
    db_pools: &Arc<RwLock<HashMap<String, Arc<Mutex<Connection>>>>>,
) -> Result<Rc<RefCell<ResState>>, anyhow::Error> {
    let global = jsc.globals();
    let ai00 = Object::new(jsc.clone())?;

    let req_obj = Object::new(jsc.clone())?;
    req_obj.set("method", req_ctx.method.clone())?;
    req_obj.set("path", req_ctx.path.clone())?;
    req_obj.set("remoteAddr", req_ctx.remote_addr.clone())?;
    req_obj.set("hostRoot", req_ctx.host_root.to_string_lossy().to_string())?;

    let query_obj = Object::new(jsc.clone())?;
    for (k, v) in &req_ctx.query {
        query_obj.set(k.as_str(), v.clone())?;
    }
    req_obj.set("query", query_obj)?;

    let headers_obj = Object::new(jsc.clone())?;
    for (k, v) in &req_ctx.headers {
        headers_obj.set(k.as_str(), v.clone())?;
    }
    req_obj.set("headers", headers_obj)?;

    let cookies_obj = Object::new(jsc.clone())?;
    for (k, v) in &req_ctx.cookies {
        cookies_obj.set(k.as_str(), v.clone())?;
    }
    req_obj.set("cookies", cookies_obj)?;

    let params_obj = Object::new(jsc.clone())?;
    for (k, v) in &req_ctx.params {
        params_obj.set(k.as_str(), v.clone())?;
    }
    req_obj.set("params", params_obj)?;

    if let Some(ref body_json) = req_ctx.body_json {
        let body_str = serde_json::to_string(body_json).unwrap_or_default();
        let js_body = json_to_jsvalue(jsc.clone(), &body_str)?;
        req_obj.set("body", js_body)?;
    } else if let Some(ref body_raw) = req_ctx.body_raw {
        req_obj.set("body", body_raw.clone())?;
    } else {
        req_obj.set("body", rquickjs::Null)?;
    }

    ai00.set("req", req_obj)?;

    let res_state = Rc::new(RefCell::new(ResState::default()));

    let res_obj = Object::new(jsc.clone())?;

    let jsc_for_status = jsc.clone();
    let res_state_for_status = res_state.clone();
    let status_fn = Function::new(jsc.clone(), move |code: i32| {
        res_state_for_status.borrow_mut().status = code as u16;
        let res = Object::new(jsc_for_status.clone()).unwrap();
        res.set("status", rquickjs::Null).ok();
        Ok::<_, rquickjs::Error>(res)
    })?;

    let res_state_for_header = res_state.clone();
    let header_fn = Function::new(jsc.clone(), move |key: String, value: String| {
        res_state_for_header.borrow_mut().headers.push((key, value));
        Ok::<_, rquickjs::Error>(rquickjs::Null)
    })?;

    let jsc_for_body = jsc.clone();
    let res_state_for_body = res_state.clone();
    let body_fn = Function::new(jsc.clone(), move |data: JsValue| {
        let jsc_ref = &jsc_for_body;
        let json = jsvalue_to_json(jsc_ref, data).unwrap_or(serde_json::Value::Null);
        res_state_for_body.borrow_mut().body = Some(json);
        Ok::<_, rquickjs::Error>(rquickjs::Null)
    })?;

    res_obj.set("status", status_fn)?;
    res_obj.set("header", header_fn)?;
    res_obj.set("body", body_fn)?;

    let jsc_for_cookie = jsc.clone();
    let res_state_for_cookie = res_state.clone();
    let cookie_fn = Function::new(jsc.clone(), move |name: String, value: String, options: JsValue| {
        let mut cookie_opts = jsvalue_to_json(&jsc_for_cookie, options).unwrap_or(serde_json::Value::Object(Default::default()));
        if !cookie_opts.is_object() {
            cookie_opts = serde_json::Value::Object(Default::default());
        }
        if !cookie_opts.get("httpOnly").map_or(false, |v| v.is_boolean()) {
            cookie_opts["httpOnly"] = serde_json::Value::Bool(true);
        }
        if !cookie_opts.get("sameSite").map_or(false, |v| v.is_string()) {
            cookie_opts["sameSite"] = serde_json::Value::String("Lax".to_string());
        }
        let opts_str = cookie_opts.to_string();
        res_state_for_cookie.borrow_mut().cookies.push((name, value, opts_str));
        Ok::<_, rquickjs::Error>(rquickjs::Null)
    })?;
    res_obj.set("cookie", cookie_fn)?;

    ai00.set("res", res_obj)?;

    let jsc_for_call = jsc.clone();
    let allowed_db = allowed_databases.to_vec();
    let db_pools_for_call = db_pools.clone();
    let call_fn = Function::new(jsc.clone(), move |service: String, payload: JsValue| {
        match service.as_str() {
            "core.print" => {
                let msg = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                tracing::info!("[script] {}", msg);
                Ok::<JsValue, rquickjs::Error>(JsValue::new_undefined(jsc_for_call.clone()))
            }
            "core.env" => {
                let name = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                let val = std::env::var(&name).unwrap_or_default();
                Ok(rquickjs::String::from_str(jsc_for_call.clone(), &val)?.into_value())
            }
            "core.version" => {
                let ver = env!("CARGO_PKG_VERSION");
                Ok(rquickjs::String::from_str(jsc_for_call.clone(), ver)?.into_value())
            }
            "os.info" => {
                let mut sys = sysinfo::System::new_all();
                sys.refresh_all();
                let obj = Object::new(jsc_for_call.clone())?;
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
                let db_path = parsed.get("db").and_then(|v| v.as_str()).unwrap_or(":memory:").to_string();
                if !allowed_db.is_empty() && db_path != ":memory:" {
                    if !allowed_db.iter().any(|a| a == &db_path) {
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", "Security: database not in whitelist")?;
                        return Ok(err.into_value());
                    }
                }
                let conn = {
                    let pools = db_pools_for_call.read().unwrap();
                    pools.get(&db_path).cloned()
                };
                let conn = match conn {
                    Some(c) => c,
                    None => {
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", format!("Database '{}' not available in pool", db_path))?;
                        return Ok(err.into_value());
                    }
                };
                let conn = conn.lock().unwrap();
                let mut stmt = match conn.prepare(sql) {
                    Ok(s) => s,
                    Err(e) => {
                        let err = Object::new(jsc_for_call.clone())?;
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
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", e.to_string())?;
                        return Ok(err.into_value());
                    }
                };
                let obj = Object::new(jsc_for_call.clone())?;
                let cols_arr = rquickjs::Array::new(jsc_for_call.clone())?;
                for (i, c) in columns.into_iter().enumerate() {
                    cols_arr.set(i, c)?;
                }
                let rows_arr = rquickjs::Array::new(jsc_for_call.clone())?;
                for (i, row) in rows.into_iter().enumerate() {
                    let row_arr = rquickjs::Array::new(jsc_for_call.clone())?;
                    for (j, v) in row.into_iter().enumerate() {
                        row_arr.set(j, v)?;
                    }
                    rows_arr.set(i, row_arr)?;
                }
                obj.set("columns", cols_arr)?;
                obj.set("rows", rows_arr)?;
                Ok(obj.into_value())
            }
            "db.exec" => {
                let payload_str = payload.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default();
                let parsed: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
                let sql = parsed.get("sql").and_then(|v| v.as_str()).unwrap_or("");
                let db_path = parsed.get("db").and_then(|v| v.as_str()).unwrap_or(":memory:").to_string();
                if !allowed_db.is_empty() && db_path != ":memory:" {
                    if !allowed_db.iter().any(|a| a == &db_path) {
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", "Security: database not in whitelist")?;
                        return Ok(err.into_value());
                    }
                }
                let conn = {
                    let pools = db_pools_for_call.read().unwrap();
                    pools.get(&db_path).cloned()
                };
                let conn = match conn {
                    Some(c) => c,
                    None => {
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", format!("Database '{}' not available in pool", db_path))?;
                        return Ok(err.into_value());
                    }
                };
                let conn = conn.lock().unwrap();
                match conn.execute(sql, []) {
                    Ok(rows_affected) => {
                        let obj = Object::new(jsc_for_call.clone())?;
                        obj.set("rows_affected", rows_affected as i32)?;
                        Ok(obj.into_value())
                    }
                    Err(e) => {
                        let err = Object::new(jsc_for_call.clone())?;
                        err.set("error", e.to_string())?;
                        Ok(err.into_value())
                    }
                }
            }
            _ => {
                let err = Object::new(jsc_for_call.clone())?;
                err.set("code", 4609i32)?;
                err.set("message", format!("unsupported: {}", service))?;
                Ok(err.into_value())
            }
        }
    })?;
    ai00.set("call", call_fn)?;

    let jsc_for_require = jsc.clone();
    let script_path_for_require = req_ctx.path.clone();
    let host_root_for_require = req_ctx.host_root.clone();
    let module_cache: Rc<RefCell<HashMap<String, rquickjs::Value>>> = Rc::new(RefCell::new(HashMap::new()));
    let loading_stack: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let module_cache_for_require = module_cache.clone();
    let loading_stack_for_require = loading_stack.clone();
    let require_fn = Function::new(jsc.clone(), move |module_path: String| {
        let resolved = resolve_module_path(&script_path_for_require, &module_path, &host_root_for_require, true)
            .ok_or_else(|| rquickjs::Error::new_from_js_message("Error", "String", "Module not found or path traversal denied"))?;
        
        let resolved_str = resolved.to_string_lossy().to_string();

        {
            let cache = module_cache_for_require.borrow();
            if let Some(cached) = cache.get(&resolved_str) {
                return Ok(cached.clone());
            }
        }

        {
            let stack = loading_stack_for_require.borrow();
            if stack.contains(&resolved_str) {
                return Err(rquickjs::Error::new_from_js_message("Error", "String", 
                    format!("Circular import detected: {}", resolved_str)));
            }
        }
        {
            let mut stack = loading_stack_for_require.borrow_mut();
            stack.push(resolved_str.clone());
        }

        let raw = std::fs::read(&resolved)
            .map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", format!("Cannot read module: {}", e)))?;
        
        let module = unsafe { Module::load(jsc_for_require.clone(), &raw) }
            .map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", format!("Module load failed: {}", e)))?;
        
        let (module, init_promise) = module.eval()
            .map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", format!("Module eval failed: {}", e)))?;
        init_promise.finish::<()>()
            .map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", format!("Module init failed: {}", e)))?;

        let exports = module.get::<_, rquickjs::Value>("default")
            .unwrap_or_else(|_| rquickjs::Value::new_undefined(jsc_for_require.clone()));

        {
            let mut stack = loading_stack_for_require.borrow_mut();
            stack.retain(|s| s != &resolved_str);
        }
        {
            let mut cache = module_cache_for_require.borrow_mut();
            cache.insert(resolved_str, exports.clone());
        }
        
        Ok::<rquickjs::Value, rquickjs::Error>(exports)
    })?;
    ai00.set("require", require_fn)?;

    let fs = Object::new(jsc.clone())?;
    let read_text_file_fn = Function::new(jsc.clone(), |_ctx: Ctx, path: String| -> Result<String, rquickjs::Error> {
        std::fs::read_to_string(&path).map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", e.to_string()))
    })?;
    fs.set("read_text_file", read_text_file_fn)?;
    global.set("fs", fs)?;

    let console = crate::js_services::build_console(jsc.clone())?;
    global.set("console", console)?;

    global.set("ai00", ai00)?;

    Ok(res_state)
}

#[derive(Default)]
struct ResState {
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<serde_json::Value>,
    cookies: Vec<(String, String, String)>,
}

use crate::js_services::{jsvalue_to_json, json_to_jsvalue};

struct SlidingWindowCounter {
    timestamps: Mutex<Vec<tokio::time::Instant>>,
    window: Duration,
}

impl SlidingWindowCounter {
    fn new(window_secs: u64) -> Self {
        Self {
            timestamps: Mutex::new(Vec::new()),
            window: Duration::from_secs(window_secs),
        }
    }

    fn check_and_record(&self, max_requests: u32) -> bool {
        let now = tokio::time::Instant::now();
        let mut timestamps = self.timestamps.lock().unwrap();
        let cutoff = now - self.window;
        timestamps.retain(|t| *t > cutoff);
        if timestamps.len() < max_requests as usize {
            timestamps.push(now);
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
pub struct MetricsCollector {
    pub request_count: AtomicU64,
    pub error_count: AtomicU64,
    pub timeout_count: AtomicU64,
    pub duration_records: Mutex<Vec<u64>>,
}

impl MetricsCollector {
    pub fn snapshot(&self, actor_count: usize) -> serde_json::Value {
        let req = self.request_count.load(Ordering::Relaxed);
        let err = self.error_count.load(Ordering::Relaxed);
        let timeout = self.timeout_count.load(Ordering::Relaxed);
        let records = self.duration_records.lock().unwrap();
        let mut sorted = records.clone();
        sorted.sort_unstable();
        let p50 = percentile(&sorted, 50.0);
        let p95 = percentile(&sorted, 95.0);
        let p99 = percentile(&sorted, 99.0);
        serde_json::json!({
            "actor_count": actor_count,
            "request_count": req,
            "duration_p50": p50,
            "duration_p95": p95,
            "duration_p99": p99,
            "error_count": err,
            "timeout_count": timeout,
        })
    }
}

fn percentile(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64
}

pub struct ActorScheduler {
    actors: Arc<RwLock<HashMap<String, Arc<ScriptActor>>>>,
    max_actors: usize,
    idle_timeout: Duration,
    max_idle_timeout: Duration,
    config: ScriptConfig,
    cleanup_cancel: tokio_util::sync::CancellationToken,
    global_rate_limiter: SlidingWindowCounter,
    per_script_rate_limiters: Arc<RwLock<HashMap<String, Arc<SlidingWindowCounter>>>>,
    pub metrics: Arc<MetricsCollector>,
    file_mtimes: Arc<RwLock<HashMap<String, SystemTime>>>,
}

impl ActorScheduler {
    pub fn new(config: ScriptConfig, max_actors: usize) -> Self {
        let actors = Arc::new(RwLock::new(HashMap::<String, Arc<ScriptActor>>::new()));
        let actors_clone = actors.clone();
        let max_idle = Duration::from_secs(3600);
        let cleanup_cancel = CancellationToken::new();
        let cancel_clone = cleanup_cancel.clone();
        let global_rate_limiter = SlidingWindowCounter::new(1);
        let per_script_rate_limiters = Arc::new(RwLock::new(HashMap::new()));
        let metrics = Arc::new(MetricsCollector::default());
        let file_mtimes: Arc<RwLock<HashMap<String, SystemTime>>> = Arc::new(RwLock::new(HashMap::new()));

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                tokio::select! {
                    _ = cancel_clone.cancelled() => break,
                    _ = interval.tick() => {
                        let now = Instant::now();
                        let mut to_remove = Vec::new();
                        if let Ok(actors) = actors_clone.read() {
                            for (path, actor) in actors.iter() {
                                let last_used = *actor.last_used.read().unwrap();
                                if now.duration_since(last_used) > max_idle {
                                    to_remove.push(path.clone());
                                }
                            }
                        }
                        if !to_remove.is_empty() {
                            if let Ok(mut actors) = actors_clone.write() {
                                for path in &to_remove {
                                    if let Some(actor) = actors.remove(path) {
                                        actor.cancel_token.cancel();
                                        tracing::info!("ActorScheduler: cleaned up idle actor: {}", path);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        let actors_for_reload = actors.clone();
        let file_mtimes_for_reload = file_mtimes.clone();
        let reload_cancel = cleanup_cancel.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = reload_cancel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(5)) => {
                        let mut to_reload = Vec::new();
                        {
                            let actors = actors_for_reload.read().unwrap();
                            let mtimes = file_mtimes_for_reload.read().unwrap();
                            for (path, _actor) in actors.iter() {
                                if let Ok(meta) = std::fs::metadata(path) {
                                    if let Ok(current_mtime) = meta.modified() {
                                        if let Some(&old_mtime) = mtimes.get(path) {
                                            if current_mtime != old_mtime {
                                                to_reload.push(path.clone());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !to_reload.is_empty() {
                            let mut actors = actors_for_reload.write().unwrap();
                            let mut mtimes = file_mtimes_for_reload.write().unwrap();
                            for path in to_reload {
                                tracing::info!("Hot reload: destroying actor for {}", path);
                                if let Some(actor) = actors.remove(&path) {
                                    actor.cancel_token.cancel();
                                }
                                mtimes.remove(&path);
                            }
                        }
                    }
                }
            }
        });

        Self {
            actors,
            max_actors: max_actors.max(1),
            idle_timeout: Duration::from_secs(300),
            max_idle_timeout: max_idle,
            config,
            cleanup_cancel,
            global_rate_limiter,
            per_script_rate_limiters,
            metrics,
            file_mtimes,
        }
    }

    pub async fn execute(
        &self,
        script_path: &str,
        req_ctx: RequestContext,
        timeout_secs_override: Option<u64>,
        memory_limit_mb_override: Option<u64>,
    ) -> Result<ScriptResult> {
        if self.config.rate_limit.enabled {
            if !self.global_rate_limiter.check_and_record(self.config.rate_limit.requests_per_sec) {
                return Ok(ScriptResult {
                    success: false,
                    data: serde_json::json!({"error": "Too Many Requests", "message": "Global rate limit exceeded"}),
                    error: Some("Rate limit exceeded".to_string()),
                    res_status: Some(429),
                    res_headers: vec![("Retry-After".to_string(), "1".to_string())],
                    res_cookies: Vec::new(),
                });
            }
        }

        if self.config.rate_limit.per_script_enabled {
            let limiter = {
                let limiters = self.per_script_rate_limiters.read().unwrap();
                limiters.get(script_path).cloned()
            };
            let limiter = match limiter {
                Some(l) => l,
                None => {
                    let l = Arc::new(SlidingWindowCounter::new(1));
                    self.per_script_rate_limiters.write().unwrap().insert(script_path.to_string(), l.clone());
                    l
                }
            };
            if !limiter.check_and_record(self.config.rate_limit.per_script_per_sec) {
                return Ok(ScriptResult {
                    success: false,
                    data: serde_json::json!({"error": "Too Many Requests", "message": "Per-script rate limit exceeded"}),
                    error: Some("Per-script rate limit exceeded".to_string()),
                    res_status: Some(429),
                    res_headers: vec![("Retry-After".to_string(), "1".to_string())],
                    res_cookies: Vec::new(),
                });
            }
        }

        let start = std::time::Instant::now();
        let mem_limit = memory_limit_mb_override.unwrap_or(self.config.js_memory_limit_mb);
        let actor = self.get_or_create_actor(script_path, mem_limit).await?;

        let (resp_tx, resp_rx) = oneshot::channel::<ScriptResult>();

        let task = ScriptTask { req_ctx, resp_tx };

        actor.request_tx.send(task).await
            .map_err(|e| anyhow::anyhow!("Actor channel closed: {}", e))?;

        let timeout_secs = timeout_secs_override.unwrap_or(self.config.timeout_secs);
        let timeout = Duration::from_secs(timeout_secs);
        let result = tokio::time::timeout(timeout, resp_rx).await;

        let duration_ms = start.elapsed().as_millis() as u64;

        if self.config.metrics.enabled {
            self.metrics.request_count.fetch_add(1, Ordering::Relaxed);
            let mut records = self.metrics.duration_records.lock().unwrap();
            records.push(duration_ms);
            let len = records.len();
            if len > 10000 {
                records.drain(0..len - 10000);
            }
        }

        match result {
            Ok(Ok(script_result)) => {
                if !script_result.success && self.config.metrics.enabled {
                    self.metrics.error_count.fetch_add(1, Ordering::Relaxed);
                }
                Ok(script_result)
            }
            Ok(Err(e)) => {
                if self.config.metrics.enabled {
                    self.metrics.error_count.fetch_add(1, Ordering::Relaxed);
                }
                Err(e.into())
            }
            Err(_) => {
                if self.config.metrics.enabled {
                    self.metrics.timeout_count.fetch_add(1, Ordering::Relaxed);
                }
                Err(anyhow::anyhow!("Script execution timed out"))
            }
        }
    }

    async fn get_or_create_actor(&self, path: &str, memory_limit_mb: u64) -> Result<Arc<ScriptActor>> {
        {
            let actors = self.actors.read().unwrap();
            if let Some(actor) = actors.get(path) {
                return Ok(actor.clone());
            }
        }

        {
            let mut actors = self.actors.write().unwrap();
            if let Some(actor) = actors.get(path) {
                return Ok(actor.clone());
            }

            if actors.len() >= self.max_actors {
                self.evict_lru(&mut actors);
            }

            let allowed = self.config.allowed_databases();

            let state = ActorState::new(serde_json::json!({
                "scripts_dir": self.config.scripts_dir,
                "modules_dir": self.config.modules_dir,
            }), allowed);

            let actor = ScriptActor::spawn(path.to_string(), state, 64, memory_limit_mb)?;
            actors.insert(path.to_string(), actor.clone());
            tracing::info!("ActorScheduler: created actor: {}", path);
            Ok(actor)
        }
    }

    fn evict_lru(&self, actors: &mut HashMap<String, Arc<ScriptActor>>) {
        let mut oldest: Option<(String, Instant)> = None;
        for (path, actor) in actors.iter() {
            let last_used = *actor.last_used.read().unwrap();
            match &oldest {
                None => oldest = Some((path.clone(), last_used)),
                Some((_, old_time)) if last_used < *old_time => {
                    oldest = Some((path.clone(), last_used));
                }
                _ => {}
            }
        }

        if let Some((path, _)) = oldest {
            if let Some(actor) = actors.remove(&path) {
                actor.cancel_token.cancel();
                tracing::info!("ActorScheduler: evicted LRU actor: {}", path);
            }
        }
    }

    pub fn reload_actor(&self, path: &str) {
        if let Ok(mut actors) = self.actors.write() {
            if let Some(actor) = actors.remove(path) {
                actor.cancel_token.cancel();
                tracing::info!("ActorScheduler: reloaded actor: {}", path);
            }
        }
    }

    pub fn actor_count(&self) -> usize {
        self.actors.read().unwrap().len()
    }
}