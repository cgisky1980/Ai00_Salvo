use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AnnotationError {
    #[error("No annotation block found")]
    NotFound,
    #[error("Missing required tag: {0}")]
    MissingRequiredTag(String),
    #[error("Invalid annotation syntax at line {line}: {message}")]
    SyntaxError { line: usize, message: String },
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub name: String,
    pub description: Option<String>,
    pub methods: Vec<String>,
    pub params: Vec<ParamDef>,
    pub responses: Vec<ResponseDef>,
    pub version: Option<String>,
}

impl Default for Annotation {
    fn default() -> Self {
        Self {
            name: "unnamed".to_string(),
            description: None,
            methods: vec!["GET".to_string()],
            params: Vec::new(),
            responses: Vec::new(),
            version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamDef {
    pub name: String,
    pub param_type: ParamType,
    pub source: ParamSource,
    pub required: bool,
    pub default_value: Option<String>,
    pub description: Option<String>,
    pub constraints: ParamConstraints,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParamConstraints {
    pub validators: Vec<Validator>,
    pub sanitizers: Vec<Sanitizer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Validator {
    Min(f64),
    Max(f64),
    MinLen(usize),
    MaxLen(usize),
    Pattern(String),
    Enum(Vec<String>),
    MinItems(usize),
    MaxItems(usize),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Sanitizer {
    Trim,
    Lower,
    Upper,
    Allow(Vec<String>),
    Block(Vec<String>),
    Escape(EscapeKind),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EscapeKind {
    Html,
    Url,
    Js,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ParamType {
    String,
    Number,
    Integer,
    Boolean,
    Object,
    Array,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ParamSource {
    Path,
    Query,
    Header,
    Body,
    BodyField(String),
    Cookie,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseDef {
    pub status: u16,
    pub description: Option<String>,
}

pub fn parse_annotations(source: &str) -> Result<Annotation, AnnotationError> {
    parse_annotations_impl(source, false)
}

pub fn parse_api_annotations(source: &str) -> Result<Annotation, AnnotationError> {
    parse_annotations_impl(source, true)
}

fn parse_annotations_impl(source: &str, is_api_script: bool) -> Result<Annotation, AnnotationError> {
    let block = find_annotation_block(source).ok_or(AnnotationError::NotFound)?;

    let mut annotation = Annotation::default();
    annotation.name = "unnamed".to_string();
    annotation.methods = Vec::new();
    let mut has_name = false;
    let mut has_method = false;

    let lines: Vec<&str> = block.lines().collect();

    for (line_idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let content = if trimmed.starts_with("* ") {
            &trimmed[2..]
        } else if trimmed.starts_with("*") {
            &trimmed[1..]
        } else {
            continue;
        };

        let content = content.trim();
        if content.is_empty() {
            continue;
        }

        if let Some(tag) = content.strip_prefix("@name ") {
            annotation.name = tag.trim().to_string();
            has_name = true;
        } else if let Some(tag) = content.strip_prefix("@description ") {
            annotation.description = Some(tag.trim().to_string());
        } else if let Some(tag) = content.strip_prefix("@method ") {
            annotation.methods = tag
                .split_whitespace()
                .map(|s| s.to_uppercase())
                .collect();
            has_method = true;
        } else if let Some(tag) = content.strip_prefix("@version ") {
            annotation.version = Some(tag.trim().to_string());
        } else if let Some(tag) = content.strip_prefix("@param ") {
            let param = parse_param(tag, line_idx + 1)?;
            annotation.params.push(param);
        } else if let Some(tag) = content.strip_prefix("@constraint ") {
            parse_constraint(tag, &mut annotation.params, line_idx + 1)?;
        } else if let Some(tag) = content.strip_prefix("@response ") {
            let resp = parse_response(tag, line_idx + 1)?;
            annotation.responses.push(resp);
        }
    }

    if !has_name {
        return Err(AnnotationError::MissingRequiredTag("@name".to_string()));
    }
    if is_api_script && !has_method {
        return Err(AnnotationError::MissingRequiredTag("@method".to_string()));
    }
    if !has_method {
        annotation.methods = vec!["GET".to_string()];
    }

    Ok(annotation)
}

fn find_annotation_block(source: &str) -> Option<String> {
    let trimmed = source.trim_start();
    if trimmed.starts_with("/**") {
        if let Some(end) = trimmed.find("*/") {
            return Some(trimmed[..end + 2].to_string());
        }
    }
    None
}

fn parse_param(input: &str, _line: usize) -> Result<ParamDef, AnnotationError> {
    let input = input.trim();
    
    let type_end = input.find('}').unwrap_or(input.len());
    let type_str = &input[1..type_end.min(input.len())];
    let param_type = match type_str {
        "string" => ParamType::String,
        "number" => ParamType::Number,
        "integer" => ParamType::Integer,
        "boolean" => ParamType::Boolean,
        "object" => ParamType::Object,
        "array" => ParamType::Array,
        _ => ParamType::String,
    };

    let rest = input[type_end + 1..].trim();

    let mut parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.is_empty() {
        return Err(AnnotationError::SyntaxError {
            line: _line,
            message: "Missing parameter name".to_string(),
        });
    }

    let mut name = parts[0].to_string();
    let mut required = true;
    let mut default_value = None;

    if name.starts_with('[') && name.ends_with("]") {
        required = false;
        name = name[1..name.len() - 1].to_string();
        if let Some(eq_pos) = name.find('=') {
            default_value = Some(name[eq_pos + 1..].to_string());
            name = name[..eq_pos].to_string();
        }
    }

    let source = if parts.len() >= 2 {
        parse_source(parts[1])
    } else {
        ParamSource::Query
    };

    let description = if parts.len() > 2 {
        Some(parts[2..].join(" "))
    } else {
        None
    };

    Ok(ParamDef {
        name,
        param_type,
        source,
        required,
        default_value,
        description,
        constraints: ParamConstraints::default(),
    })
}

fn parse_source(input: &str) -> ParamSource {
    match input {
        "path" => ParamSource::Path,
        "query" => ParamSource::Query,
        "header" => ParamSource::Header,
        "body" => ParamSource::Body,
        "cookie" => ParamSource::Cookie,
        s if s.starts_with("body.") => ParamSource::BodyField(s[5..].to_string()),
        _ => ParamSource::Query,
    }
}

fn parse_constraint(
    input: &str,
    params: &mut Vec<ParamDef>,
    _line: usize,
) -> Result<(), AnnotationError> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(AnnotationError::SyntaxError {
            line: _line,
            message: "Invalid constraint: missing constraint type".to_string(),
        });
    }

    let param_name = parts[0];
    let constraint_type = parts[1];

    let param = params
        .iter_mut()
        .find(|p| p.name == param_name)
        .ok_or_else(|| AnnotationError::SyntaxError {
            line: _line,
            message: format!("Constraint references unknown param: {}", param_name),
        })?;

    let args = &parts[2..];

    match constraint_type {
        "min" => {
            let val: f64 = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "min requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "min: invalid numeric value".to_string(),
                })?;
            param.constraints.validators.push(Validator::Min(val));
        }
        "max" => {
            let val: f64 = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "max requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "max: invalid numeric value".to_string(),
                })?;
            param.constraints.validators.push(Validator::Max(val));
        }
        "minLen" => {
            let val: usize = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "minLen requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "minLen: invalid value".to_string(),
                })?;
            param.constraints.validators.push(Validator::MinLen(val));
        }
        "maxLen" => {
            let val: usize = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "maxLen requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "maxLen: invalid value".to_string(),
                })?;
            param.constraints.validators.push(Validator::MaxLen(val));
        }
        "pattern" => {
            let pattern = args.join(" ");
            if pattern.is_empty() {
                return Err(AnnotationError::SyntaxError {
                    line: _line,
                    message: "pattern requires regex".to_string(),
                });
            }
            param.constraints.validators.push(Validator::Pattern(pattern));
        }
        "enum" => {
            let values: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            if values.is_empty() {
                return Err(AnnotationError::SyntaxError {
                    line: _line,
                    message: "enum requires values".to_string(),
                });
            }
            param.constraints.validators.push(Validator::Enum(values));
        }
        "minItems" => {
            let val: usize = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "minItems requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "minItems: invalid value".to_string(),
                })?;
            param.constraints.validators.push(Validator::MinItems(val));
        }
        "maxItems" => {
            let val: usize = args
                .first()
                .ok_or_else(|| AnnotationError::SyntaxError {
                    line: _line,
                    message: "maxItems requires value".to_string(),
                })?
                .parse()
                .map_err(|_| AnnotationError::SyntaxError {
                    line: _line,
                    message: "maxItems: invalid value".to_string(),
                })?;
            param.constraints.validators.push(Validator::MaxItems(val));
        }
        "trim" => {
            param.constraints.sanitizers.push(Sanitizer::Trim);
        }
        "lower" => {
            param.constraints.sanitizers.push(Sanitizer::Lower);
        }
        "upper" => {
            param.constraints.sanitizers.push(Sanitizer::Upper);
        }
        "allow" => {
            let chars: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            param.constraints.sanitizers.push(Sanitizer::Allow(chars));
        }
        "block" => {
            let chars: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            param.constraints.sanitizers.push(Sanitizer::Block(chars));
        }
        "escape" => {
            let kind = match args.first().copied() {
                Some("html") => EscapeKind::Html,
                Some("url") => EscapeKind::Url,
                Some("js") => EscapeKind::Js,
                _ => EscapeKind::Html,
            };
            param.constraints.sanitizers.push(Sanitizer::Escape(kind));
        }
        _ => {
            return Err(AnnotationError::SyntaxError {
                line: _line,
                message: format!("Unknown constraint type: {}", constraint_type),
            });
        }
    }

    Ok(())
}

fn parse_response(input: &str, _line: usize) -> Result<ResponseDef, AnnotationError> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() < 1 {
        return Err(AnnotationError::SyntaxError {
            line: _line,
            message: "Invalid response syntax".to_string(),
        });
    }

    let status: u16 = parts[0].parse().unwrap_or(200);
    let description = if parts.len() > 1 {
        Some(parts[1..].join(" "))
    } else {
        None
    };

    Ok(ResponseDef {
        status,
        description,
    })
}

pub fn extract_annotations_from_bytecode(bytecode: &[u8]) -> Result<Annotation, AnnotationError> {
    const MAGIC: &[u8; 4] = b"AI00";
    const HEADER_SIZE: usize = 4 + 4 + 4 + 32;

    if bytecode.len() < HEADER_SIZE {
        return Err(AnnotationError::NotFound);
    }

    if &bytecode[0..4] != MAGIC {
        return Err(AnnotationError::NotFound);
    }

    let version = u32::from_le_bytes([bytecode[4], bytecode[5], bytecode[6], bytecode[7]]);
    let json_len = u32::from_le_bytes([bytecode[8], bytecode[9], bytecode[10], bytecode[11]]) as usize;

    if version < 2 || bytecode.len() < HEADER_SIZE + json_len {
        return Ok(Annotation::default());
    }

    let json_start = HEADER_SIZE;
    let json_end = json_start + json_len;
    if json_end > bytecode.len() {
        return Ok(Annotation::default());
    }

    let json_bytes = &bytecode[json_start..json_end];
    let annotation: Annotation = serde_json::from_slice(json_bytes)?;
    Ok(annotation)
}

pub fn embed_annotations_into_bytecode(annotation: &Annotation, bytecode: &[u8]) -> Vec<u8> {
    let json = serde_json::to_vec(annotation).unwrap_or_default();
    let json_len = json.len() as u32;

    let mut result = Vec::with_capacity(4 + 4 + 4 + 32 + json.len() + bytecode.len());
    result.extend_from_slice(b"AI00");
    result.extend_from_slice(&2u32.to_le_bytes());
    result.extend_from_slice(&json_len.to_le_bytes());

    let mut hash_buf = [0u8; 32];
    result.extend_from_slice(&hash_buf);

    result.extend_from_slice(&json);
    result.extend_from_slice(bytecode);

    let hash = sha256(&result[4 + 4 + 4 + 32..]);
    result[12..44].copy_from_slice(&hash);

    result
}

fn sha256(data: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_annotation() {
        let source = r#"
/**
 * @name Test API
 * @description A test endpoint
 * @method GET POST
 * @version 1.0.0
 */
"#;
        let ann = parse_annotations(source).unwrap();
        assert_eq!(ann.name, "Test API");
        assert_eq!(ann.description.unwrap(), "A test endpoint");
        assert_eq!(ann.methods, vec!["GET", "POST"]);
        assert_eq!(ann.version.unwrap(), "1.0.0");
    }

    #[test]
    fn test_parse_params() {
        let source = r#"
/**
 * @name Test
 * @method GET
 * @param {string} name query 用户名
 * @param {integer} [page=1] query 页码
 */
"#;
        let ann = parse_annotations(source).unwrap();
        assert_eq!(ann.params.len(), 2);
        assert_eq!(ann.params[0].name, "name");
        assert!(matches!(ann.params[0].param_type, ParamType::String));
        assert!(ann.params[0].required);
        assert_eq!(ann.params[1].name, "page");
        assert!(!ann.params[1].required);
        assert_eq!(ann.params[1].default_value.as_deref(), Some("1"));
    }

    #[test]
    fn test_parse_constraints() {
        let source = r#"
/**
 * @name Test
 * @method GET
 * @param {string} status query
 * @constraint status enum active inactive
 * @param {integer} page query
 * @constraint page min 1
 * @constraint page max 100
 * @param {string} keyword query
 * @constraint keyword trim maxLen 50
 */
"#;
        let ann = parse_annotations(source).unwrap();
        assert_eq!(ann.params.len(), 3);

        let status = &ann.params[0];
        assert_eq!(status.constraints.validators.len(), 1);
        assert!(matches!(&status.constraints.validators[0], Validator::Enum(v) if v == &vec!["active", "inactive"]));

        let page = &ann.params[1];
        assert_eq!(page.constraints.validators.len(), 2);

        let keyword = &ann.params[2];
        assert_eq!(keyword.constraints.sanitizers.len(), 1);
        assert_eq!(keyword.constraints.validators.len(), 1);
    }

    #[test]
    fn test_parse_responses() {
        let source = r#"
/**
 * @name Test
 * @method GET
 * @response 200 成功响应
 * @response 404 未找到
 */
"#;
        let ann = parse_annotations(source).unwrap();
        assert_eq!(ann.responses.len(), 2);
        assert_eq!(ann.responses[0].status, 200);
        assert_eq!(ann.responses[1].status, 404);
    }

    #[test]
    fn test_no_annotation_block() {
        let source = "export default function() {}";
        assert!(parse_annotations(source).is_err());
    }

    #[test]
    fn test_default_annotation() {
        let ann = Annotation::default();
        assert_eq!(ann.name, "unnamed");
        assert_eq!(ann.methods, vec!["GET"]);
    }
}