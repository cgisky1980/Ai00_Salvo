use rquickjs::object::Object;
use rquickjs::{Array, Ctx, Function, Type, Value as JsValue};

pub fn jsvalue_to_json(jsc: &Ctx, v: JsValue) -> Result<serde_json::Value, rquickjs::Error> {
    match v.type_of() {
        Type::Uninitialized | Type::Undefined | Type::Null => Ok(serde_json::Value::Null),
        Type::Bool => Ok(serde_json::json!(v.as_bool().unwrap_or(false))),
        Type::Int => Ok(serde_json::json!(v.as_int().unwrap_or(0))),
        Type::Float => Ok(serde_json::json!(v.as_float().unwrap_or(0.0))),
        Type::String => {
            let s: String = match v.as_string() {
                Some(js_s) => {
                    let s: String = js_s.to_string().unwrap_or_default();
                    s
                }
                None => String::new(),
            };
            Ok(serde_json::json!(s))
        }
        Type::Object => {
            let mut map = serde_json::Map::new();
            if let Some(obj) = v.as_object() {
                let mut keys: Vec<String> = Vec::new();
                let obj_ref: &Object = &obj;
                for k in obj_ref.keys::<String>() {
                    keys.push(k?);
                }
                for k in keys.into_iter() {
                    let val: JsValue = obj.get::<String, JsValue>(k.clone())?;
                    map.insert(k, jsvalue_to_json(jsc, val)?);
                }
                Ok(serde_json::Value::Object(map))
            } else {
                Ok(serde_json::Value::Null)
            }
        }
        Type::Array => {
            let arr = v.into_array().expect("expected JS array");
            let len: usize = arr.len();
            let mut out: Vec<serde_json::Value> = Vec::with_capacity(len);
            for i in 0..len {
                let val: JsValue = arr.get(i)?;
                out.push(jsvalue_to_json(jsc, val)?);
            }
            Ok(serde_json::Value::Array(out))
        }
        _ => Ok(serde_json::Value::Null),
    }
}

pub fn json_to_jsvalue<'js>(ctx: Ctx<'js>, json_str: &str) -> Result<JsValue<'js>, rquickjs::Error> {
    let val: serde_json::Value = serde_json::from_str(json_str)
        .map_err(|e| rquickjs::Error::new_from_js_message("Error", "String", e.to_string()))?;
    match val {
        serde_json::Value::Null => Ok(rquickjs::Null.into_value(ctx)),
        serde_json::Value::Bool(b) => Ok(JsValue::new_bool(ctx, b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(JsValue::new_int(ctx, i as i32))
            } else if let Some(f) = n.as_f64() {
                Ok(JsValue::new_float(ctx, f))
            } else {
                Ok(rquickjs::Null.into_value(ctx))
            }
        }
        serde_json::Value::String(s) => Ok(rquickjs::String::from_str(ctx, &s)?.into_value()),
        serde_json::Value::Array(arr) => {
            let js_arr = Array::new(ctx.clone())?;
            for (i, item) in arr.into_iter().enumerate() {
                let js_item = json_to_jsvalue(ctx.clone(), &serde_json::to_string(&item).unwrap_or_default())?;
                js_arr.set(i, js_item)?;
            }
            Ok(js_arr.into_value())
        }
        serde_json::Value::Object(map) => {
            let obj = Object::new(ctx.clone())?;
            for (k, v) in map.into_iter() {
                let js_val = json_to_jsvalue(ctx.clone(), &serde_json::to_string(&v).unwrap_or_default())?;
                obj.set(k.as_str(), js_val)?;
            }
            Ok(obj.into_value())
        }
    }
}

pub fn build_console<'js>(ctx: Ctx<'js>) -> Result<Object<'js>, rquickjs::Error> {
    let console = Object::new(ctx.clone())?;

    let log_ctx = ctx.clone();
    console.set(
        "log",
        Function::new(ctx.clone(), move |msg: String| {
            tracing::info!("[script] {}", msg);
            Ok::<_, rquickjs::Error>(())
        }),
    )?;

    console.set(
        "warn",
        Function::new(ctx.clone(), move |msg: String| {
            tracing::warn!("[script] {}", msg);
            Ok::<_, rquickjs::Error>(())
        }),
    )?;

    console.set(
        "error",
        Function::new(ctx.clone(), move |msg: String| {
            tracing::error!("[script] {}", msg);
            Ok::<_, rquickjs::Error>(())
        }),
    )?;

    console.set(
        "info",
        Function::new(log_ctx, move |msg: String| {
            tracing::info!("[script] {}", msg);
            Ok::<_, rquickjs::Error>(())
        }),
    )?;

    Ok(console)
}