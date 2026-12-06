//! MCP server over stdio (newline-delimited JSON-RPC 2.0).
//!
//! Tools: `render_map` (GeoJSON object → PNG base64 or SVG text),
//! `validate_geojson` (GeoJSON object → validity report),
//! `map_info` (GeoJSON object → bbox, counts, coordinate total),
//! `list_styles` (the built-in named styles).
//!
//! Stdin lines are capped at 1 MiB; an overlong line is drained
//! before the error is reported so the stream stays in sync. The
//! PNG base64 is capped at 8 MiB encoded and SVG text at 8 MiB.
//! The server never writes files: everything is returned inline.
//! Argument types are validated strictly — a wrong-typed argument
//! is an error, never silently coerced.

use std::io::{BufReader, Write};

use serde_json::{json, Value};

use crate::geojson::{bbox, parse, type_counts};
use crate::png::pixmap_to_png;
use crate::proj::Projection;
use crate::render::{render_png, render_svg};
use crate::style::{named_style, named_styles, Style, StylePatch};
use crate::util::{MCP_MAX_LINE, MCP_MAX_PNG_B64, MCP_MAX_SVG};

/// Run the MCP server on stdin/stdout. Returns when stdin hits EOF.
pub fn run_mcp() -> i32 {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut line = String::new();
    // Bytes read past the end of one request (e.g. a pipelined next
    // request that arrived in the same chunk as an overlong line's
    // trailing newline). Carried into the next read so nothing is
    // silently dropped.
    let mut leftover: Vec<u8> = Vec::new();
    loop {
        line.clear();
        match read_capped_line(&mut reader, &mut line, &mut leftover) {
            Ok(0) => return 0, // EOF
            Ok(_) => {}
            Err(e) => {
                let _ = writeln!(
                    out,
                    "{}",
                    error_response(
                        Value::Null,
                        -32700,
                        &format!("line too long or unreadable: {e}")
                    )
                );
                let _ = out.flush();
                continue;
            }
        }
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(
                    out,
                    "{}",
                    error_response(Value::Null, -32700, &format!("bad JSON: {e}"))
                );
                let _ = out.flush();
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req
            .get("method")
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        let response = match method.as_str() {
            "initialize" => result_response(
                id,
                json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "geomap", "version": "0.1.0" }
                }),
            ),
            "notifications/initialized" => continue,
            "tools/list" => result_response(
                id,
                json!({
                    "tools": [
                        {
                            "name": "render_map",
                            "description": "Render a GeoJSON object to a PNG (base64) or SVG map. Args: {geojson: object, format?: \"png\"|\"svg\", width?: number, height?: number, projection?: \"equirectangular\"|\"mercator\", style?: string|object}.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "geojson": { "type": "object" },
                                    "format": { "type": "string" },
                                    "width": { "type": "number" },
                                    "height": { "type": "number" },
                                    "projection": { "type": "string" },
                                    "style": {}
                                },
                                "required": ["geojson"]
                            }
                        },
                        {
                            "name": "validate_geojson",
                            "description": "Validate a GeoJSON object. Args: {geojson: object}.",
                            "inputSchema": {
                                "type": "object",
                                "properties": { "geojson": { "type": "object" } },
                                "required": ["geojson"]
                            }
                        },
                        {
                            "name": "map_info",
                            "description": "Bounding box, feature/type counts and coordinate total for a GeoJSON object. Args: {geojson: object}.",
                            "inputSchema": {
                                "type": "object",
                                "properties": { "geojson": { "type": "object" } },
                                "required": ["geojson"]
                            }
                        },
                        {
                            "name": "list_styles",
                            "description": "List the built-in named styles. Args: {}.",
                            "inputSchema": { "type": "object", "properties": {} }
                        }
                    ]
                }),
            ),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match call_tool(&name, &args) {
                    Ok(text) => result_response(
                        id,
                        json!({ "content": [{ "type": "text", "text": text }] }),
                    ),
                    Err(e) => result_response(
                        id,
                        json!({
                            "content": [{ "type": "text", "text": json!({"error": e}).to_string() }],
                            "isError": true
                        }),
                    ),
                }
            }
            "ping" => result_response(id, json!({})),
            _ => error_response(id, -32601, &format!("unknown method {method}")),
        };
        let _ = writeln!(out, "{response}");
        let _ = out.flush();
    }
}

/// Read one line, capped at [`MCP_MAX_LINE`] bytes. If the line is
/// longer, the rest of it is drained (so the next read starts at a
/// fresh request) and an error is returned. Bytes after the drained
/// line's newline are kept in `leftover` for the next read, so a
/// pipelined request is not silently dropped. The newline check runs
/// first each iteration: a chunk that pushes the buffer over the cap
/// may already contain the newline (and the next request) inside it.
fn read_capped_line(
    reader: &mut dyn std::io::Read,
    line: &mut String,
    leftover: &mut Vec<u8>,
) -> std::io::Result<usize> {
    let mut buf: Vec<u8> = std::mem::take(leftover);
    let mut chunk = [0u8; 8192];
    loop {
        // If the buffer already holds a full line, return it — or
        // error if that line itself is overlong (keeping the tail
        // after its newline for the next request).
        if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            if pos + 1 > MCP_MAX_LINE {
                let rest = buf.split_off(pos + 1);
                *leftover = rest;
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("line exceeds the {MCP_MAX_LINE} byte cap"),
                ));
            }
            let rest = buf.split_off(pos + 1);
            *leftover = rest;
            break;
        }
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        // Overlong with no newline yet: drain the rest of the line
        // from the reader, keeping any bytes after its newline. But
        // the chunk just read may already contain the newline (and
        // the next request) inside `buf` — check there first.
        if buf.len() > MCP_MAX_LINE {
            if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                if pos + 1 > MCP_MAX_LINE {
                    let rest = buf.split_off(pos + 1);
                    *leftover = rest;
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("line exceeds the {MCP_MAX_LINE} byte cap"),
                    ));
                }
                // First line is fine; buf is only large because
                // several lines arrived in one chunk. Loop back so
                // the top check splits and returns it.
                continue;
            }
            let mut rest = [0u8; 8192];
            loop {
                let m = reader.read(&mut rest)?;
                if m == 0 {
                    break;
                }
                if let Some(pos) = rest[..m].iter().position(|&b| b == b'\n') {
                    leftover.extend_from_slice(&rest[pos + 1..m]);
                    break;
                }
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("line exceeds the {MCP_MAX_LINE} byte cap"),
            ));
        }
    }
    if buf.is_empty() {
        return Ok(0);
    }
    *line = String::from_utf8_lossy(&buf).into_owned();
    Ok(buf.len())
}

fn result_response(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error_response(id: Value, code: i32, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
    .to_string()
}

fn get_geojson(args: &Value) -> Result<String, String> {
    match args.get("geojson") {
        Some(Value::Object(_)) | Some(Value::Array(_)) => Ok(args["geojson"].to_string()),
        Some(other) => Err(format!(
            "geojson must be a JSON object, got {}",
            type_name(other)
        )),
        None => Err("geojson is required".to_string()),
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn get_u32(args: &Value, key: &str, default: u32) -> Result<u32, String> {
    match args.get(key) {
        None => Ok(default),
        Some(Value::Number(n)) => {
            let v = n
                .as_u64()
                .ok_or_else(|| format!("{key} must be a non-negative integer, got {n}"))?;
            if v > u32::MAX as u64 {
                return Err(format!("{key} is too large: {v}"));
            }
            Ok(v as u32)
        }
        Some(other) => Err(format!(
            "{key} must be a non-negative integer, got {}",
            type_name(other)
        )),
    }
}

fn get_style(args: &Value) -> Result<Style, String> {
    let mut style = Style::default();
    match args.get("style") {
        None => Ok(style),
        Some(Value::String(name)) => named_style(name),
        Some(Value::Object(_)) => {
            let patch: StylePatch = serde_json::from_value(args["style"].clone())
                .map_err(|e| format!("invalid style object: {e}"))?;
            style.apply_patch(patch)?;
            Ok(style)
        }
        Some(other) => Err(format!(
            "style must be a name or an object, got {}",
            type_name(other)
        )),
    }
}

fn get_projection(args: &Value) -> Result<Projection, String> {
    match args.get("projection") {
        None => Ok(Projection::Equirectangular),
        Some(Value::String(s)) => Projection::from_str(s),
        Some(other) => Err(format!(
            "projection must be a string, got {}",
            type_name(other)
        )),
    }
}

fn call_tool(name: &str, args: &Value) -> Result<String, String> {
    match name {
        "render_map" => {
            let text = get_geojson(args)?;
            let doc = parse(&text)?;
            let format = match args.get("format") {
                None => "png".to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(other) => {
                    return Err(format!("format must be a string, got {}", type_name(other)));
                }
            };
            let width = get_u32(args, "width", 800)?;
            let height = get_u32(args, "height", 600)?;
            if !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
                return Err(format!(
                    "width/height must be in [16, 4096], got {width}x{height}"
                ));
            }
            let proj = get_projection(args)?;
            let style = get_style(args)?;
            match format.as_str() {
                "png" => {
                    let pix = render_png(&doc, proj, &style, width, height);
                    let bytes = pixmap_to_png(&pix)?;
                    let b64 = base64_encode(&bytes);
                    if b64.len() > MCP_MAX_PNG_B64 {
                        return Err(format!(
                            "PNG base64 is {} bytes (cap {})",
                            b64.len(),
                            MCP_MAX_PNG_B64
                        ));
                    }
                    Ok(json!({
                        "format": "png",
                        "width": width,
                        "height": height,
                        "png_base64": b64
                    })
                    .to_string())
                }
                "svg" => {
                    let svg = render_svg(&doc, proj, &style, width, height);
                    if svg.len() > MCP_MAX_SVG {
                        return Err(format!("SVG is {} bytes (cap {})", svg.len(), MCP_MAX_SVG));
                    }
                    Ok(json!({
                        "format": "svg",
                        "width": width,
                        "height": height,
                        "svg": svg
                    })
                    .to_string())
                }
                other => Err(format!("format must be \"png\" or \"svg\", got {other:?}")),
            }
        }
        "validate_geojson" => {
            let text = get_geojson(args)?;
            match parse(&text) {
                Ok(doc) => Ok(json!({
                    "valid": true,
                    "features": doc.features.len(),
                    "coordinates": doc.coord_count
                })
                .to_string()),
                Err(e) => Ok(json!({ "valid": false, "errors": [e] }).to_string()),
            }
        }
        "map_info" => {
            let text = get_geojson(args)?;
            let doc = parse(&text)?;
            let (min_lon, min_lat, max_lon, max_lat) = bbox(&doc);
            let counts: Vec<Value> = type_counts(&doc)
                .iter()
                .map(|(k, v)| json!({ "type": k, "count": v }))
                .collect();
            Ok(json!({
                "features": doc.features.len(),
                "coordinates": doc.coord_count,
                "bbox": {
                    "min_lon": min_lon, "min_lat": min_lat,
                    "max_lon": max_lon, "max_lat": max_lat
                },
                "types": counts
            })
            .to_string())
        }
        "list_styles" => {
            let styles: Vec<Value> = named_styles()
                .iter()
                .map(|(n, d)| json!({ "name": n, "description": d }))
                .collect();
            Ok(json!({ "styles": styles }).to_string())
        }
        other => Err(format!("unknown tool {other:?}")),
    }
}

/// Minimal base64 encoder (standard alphabet, with padding).
/// No extra dependency: the alphabet is 64 bytes and the loop is
/// straightforward.
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn render_map_png_roundtrip() {
        let args = json!({
            "geojson": {"type": "Point", "coordinates": [0, 0]},
            "format": "png", "width": 100, "height": 100
        });
        let out = call_tool("render_map", &args).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["format"], "png");
        let b64 = v["png_base64"].as_str().unwrap();
        assert!(b64.starts_with("iVBOR"));
    }

    #[test]
    fn render_map_svg() {
        let args = json!({
            "geojson": {"type": "Point", "coordinates": [0, 0]},
            "format": "svg", "width": 100, "height": 100
        });
        let out = call_tool("render_map", &args).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["format"], "svg");
        assert!(v["svg"].as_str().unwrap().contains("<circle"));
    }

    #[test]
    fn wrong_types_are_errors() {
        // geojson as a string, not an object.
        let args = json!({ "geojson": "{\"type\":\"Point\"}" });
        assert!(call_tool("validate_geojson", &args).is_err());
        // width as a string.
        let args = json!({
            "geojson": {"type": "Point", "coordinates": [0, 0]},
            "width": "800"
        });
        assert!(call_tool("render_map", &args).is_err());
        // format as a number.
        let args = json!({
            "geojson": {"type": "Point", "coordinates": [0, 0]},
            "format": 42
        });
        assert!(call_tool("render_map", &args).is_err());
    }

    #[test]
    fn validate_geojson_reports_invalid() {
        let args = json!({
            "geojson": {"type": "Point", "coordinates": [200, 0]}
        });
        let out = call_tool("validate_geojson", &args).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["valid"], false);
    }

    #[test]
    fn map_info_counts() {
        let args = json!({
            "geojson": {"type": "FeatureCollection", "features": [
                {"type": "Feature", "geometry": {"type": "Point", "coordinates": [0, 0]}, "properties": null},
                {"type": "Feature", "geometry": {"type": "LineString", "coordinates": [[0, 0], [1, 1]]}, "properties": null}
            ]}
        });
        let out = call_tool("map_info", &args).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["features"], 2);
        assert_eq!(v["coordinates"], 3);
        assert_eq!(v["bbox"]["min_lon"], 0.0);
    }

    #[test]
    fn capped_line_pipelined_resync() {
        // An overlong line followed in the SAME write by a valid line:
        // the overlong line errors, and the pipelined line must still
        // be read intact (its bytes were not dropped with the drain).
        use std::io::Cursor;
        let mut input = vec![b'x'; MCP_MAX_LINE + 100];
        input.push(b'\n');
        input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n");
        let mut reader = Cursor::new(input);
        let mut leftover: Vec<u8> = Vec::new();
        let mut line = String::new();
        let err = read_capped_line(&mut reader, &mut line, &mut leftover);
        assert!(err.is_err(), "overlong line must error");
        let n = read_capped_line(&mut reader, &mut line, &mut leftover).unwrap();
        assert!(n > 0);
        assert!(
            line.contains("\"method\":\"ping\""),
            "pipelined line lost: {line}"
        );
    }

    #[test]
    fn capped_line_two_pipelined_lines() {
        // Two short lines arriving in one chunk: the second must not
        // be lost or glued onto the first.
        use std::io::Cursor;
        let mut reader = Cursor::new(b"first\nsecond\n".to_vec());
        let mut leftover: Vec<u8> = Vec::new();
        let mut line = String::new();
        let _ = read_capped_line(&mut reader, &mut line, &mut leftover).unwrap();
        assert_eq!(line.trim(), "first");
        let _ = read_capped_line(&mut reader, &mut line, &mut leftover).unwrap();
        assert_eq!(line.trim(), "second");
    }
}
