//! geomap — offline GeoJSON renderer: your GeoJSON in, a PNG/SVG map
//! out. No tiles, no API, no upload, no account.
//!
//! Exit codes: 0 success, 1 invalid input (bad GeoJSON, bad style,
//! bad dimensions), 2 unreadable input / unwritable output.

mod bench;
mod geojson;
mod mcp;
mod png;
mod proj;
mod render;
mod style;
mod templates;
mod util;

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use geojson::parse;
use proj::Projection;
use render::{render_png, render_svg};
use style::{named_style, Style, StylePatch};
use util::{
    check_output_path, esc, open_output_file, read_file_capped, write_stdout, MAX_DIMENSION,
    MIN_DIMENSION,
};

#[derive(Parser)]
#[command(
    name = "geomap",
    version,
    about = "Offline GeoJSON renderer — your GeoJSON in, a PNG/SVG map out. No tiles, no API, no upload."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Render a GeoJSON file to a PNG or SVG map.
    Render {
        /// Path to the GeoJSON file.
        input: PathBuf,
        /// Output path (.png or .svg; format follows the extension).
        #[arg(short, long)]
        output: PathBuf,
        /// Output width in pixels [16, 4096].
        #[arg(long, default_value_t = 800)]
        width: u32,
        /// Output height in pixels [16, 4096].
        #[arg(long, default_value_t = 600)]
        height: u32,
        /// Projection: equirectangular (default) or mercator.
        #[arg(long, default_value = "equirectangular")]
        projection: String,
        /// Built-in style: default, dark, or mono.
        #[arg(long, default_value = "default")]
        style: String,
        /// Path to a JSON style file (overrides the named style).
        #[arg(long)]
        style_file: Option<PathBuf>,
        /// Fill color (#rrggbb). Overrides the style.
        #[arg(long)]
        fill: Option<String>,
        /// Stroke color (#rrggbb). Overrides the style.
        #[arg(long)]
        stroke: Option<String>,
        /// Print machine-readable JSON instead of human text.
        #[arg(long)]
        json: bool,
    },
    /// Validate a GeoJSON file (exit 0 valid, 1 invalid, 2 unreadable).
    Validate {
        /// Path to the GeoJSON file.
        input: PathBuf,
        /// Print machine-readable JSON instead of human text.
        #[arg(long)]
        json: bool,
    },
    /// Show bounding box, feature/type counts and coordinate total.
    Info {
        /// Path to the GeoJSON file.
        input: PathBuf,
        /// Print machine-readable JSON instead of human text.
        #[arg(long)]
        json: bool,
    },
    /// Benchmark: render the sample templates 3 times, report timings.
    Bench,
    /// List the built-in templates.
    Templates,
    /// Write a built-in template GeoJSON to a file.
    Template {
        /// Template name: cities, route, or regions.
        name: String,
        /// Output path.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Run the MCP server on stdio.
    Mcp,
}

fn main() {
    let cli = Cli::parse();
    std::process::exit(run(cli.cmd));
}

fn run(cmd: Cmd) -> i32 {
    match cmd {
        Cmd::Render {
            input,
            output,
            width,
            height,
            projection,
            style,
            style_file,
            fill,
            stroke,
            json,
        } => cmd_render(
            &input,
            &output,
            width,
            height,
            &projection,
            &style,
            style_file.as_deref(),
            fill.as_deref(),
            stroke.as_deref(),
            json,
        ),
        Cmd::Validate { input, json } => cmd_validate(&input, json),
        Cmd::Info { input, json } => cmd_info(&input, json),
        Cmd::Bench => {
            let _ = bench::run_bench();
            0
        }
        Cmd::Templates => {
            for (name, desc, _) in templates::templates() {
                println!("{name}: {desc}");
            }
            0
        }
        Cmd::Template { name, output } => cmd_template(&name, &output),
        Cmd::Mcp => mcp::run_mcp(),
    }
}

fn load_doc(input: &Path) -> Result<geojson::Document, (i32, String)> {
    let bytes = read_file_capped(input).map_err(|e| (2, e))?;
    let text =
        String::from_utf8(bytes).map_err(|e| (1, format!("input is not valid UTF-8: {e}")))?;
    parse(&text).map_err(|e| (1, e))
}

fn resolve_style(
    name: &str,
    style_file: Option<&Path>,
    fill: Option<&str>,
    stroke: Option<&str>,
) -> Result<Style, (i32, String)> {
    let mut style = named_style(name).map_err(|e| (1, e))?;
    if let Some(path) = style_file {
        let bytes = read_file_capped(path).map_err(|e| (2, e))?;
        let text = String::from_utf8(bytes)
            .map_err(|e| (1, format!("style file is not valid UTF-8: {e}")))?;
        let patch: StylePatch =
            serde_json::from_str(&text).map_err(|e| (1, format!("invalid style JSON: {e}")))?;
        style.apply_patch(patch).map_err(|e| (1, e))?;
    }
    if let Some(f) = fill {
        style.fill = style::Color::parse(f).map_err(|e| (1, e))?;
    }
    if let Some(s) = stroke {
        style.stroke = style::Color::parse(s).map_err(|e| (1, e))?;
    }
    Ok(style)
}

fn check_dims(width: u32, height: u32) -> Result<(), (i32, String)> {
    if !(MIN_DIMENSION..=MAX_DIMENSION).contains(&width)
        || !(MIN_DIMENSION..=MAX_DIMENSION).contains(&height)
    {
        return Err((
            1,
            format!(
                "width/height must be in [{MIN_DIMENSION}, {MAX_DIMENSION}], got {width}x{height}"
            ),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn cmd_render(
    input: &Path,
    output: &Path,
    width: u32,
    height: u32,
    projection: &str,
    style_name: &str,
    style_file: Option<&Path>,
    fill: Option<&str>,
    stroke: Option<&str>,
    json: bool,
) -> i32 {
    if let Err((code, e)) = check_dims(width, height) {
        eprintln!("error: {e}");
        return code;
    }
    let proj = match Projection::from_str(projection) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let style = match resolve_style(style_name, style_file, fill, stroke) {
        Ok(s) => s,
        Err((code, e)) => {
            eprintln!("error: {e}");
            return code;
        }
    };
    let doc = match load_doc(input) {
        Ok(d) => d,
        Err((code, e)) => {
            eprintln!("error: {e}");
            return code;
        }
    };
    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let format = match ext.as_str() {
        "png" => "png",
        "svg" => "svg",
        _ => {
            eprintln!(
                "error: output must end in .png or .svg, got {}",
                esc(&output.display().to_string())
            );
            return 1;
        }
    };
    if let Err(e) = check_output_path(output, &[input]) {
        eprintln!("error: {e}");
        return 1;
    }
    let mut file = match open_output_file(output) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    match format {
        "png" => {
            let pix = render_png(&doc, proj, &style, width, height);
            match png::pixmap_to_png(&pix) {
                Ok(bytes) => {
                    let n = bytes.len();
                    if let Err(e) = file.write_all(&bytes) {
                        eprintln!("error: cannot write output: {e}");
                        return 2;
                    }
                    if json {
                        let _ = write_stdout(
                            serde_json::json!({
                                "output": output.display().to_string(),
                                "format": "png",
                                "bytes": n,
                                "features": doc.features.len(),
                                "width": width,
                                "height": height
                            })
                            .to_string()
                            .as_bytes(),
                        );
                        println!();
                    } else {
                        println!(
                            "wrote {} ({} bytes, {} feature(s), {}x{})",
                            esc(&output.display().to_string()),
                            n,
                            doc.features.len(),
                            width,
                            height
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    2
                }
            }
        }
        _ => {
            let svg = render_svg(&doc, proj, &style, width, height);
            let n = svg.len();
            if let Err(e) = file.write_all(svg.as_bytes()) {
                eprintln!("error: cannot write output: {e}");
                return 2;
            }
            if json {
                let _ = write_stdout(
                    serde_json::json!({
                        "output": output.display().to_string(),
                        "format": "svg",
                        "bytes": n,
                        "features": doc.features.len(),
                        "width": width,
                        "height": height
                    })
                    .to_string()
                    .as_bytes(),
                );
                println!();
            } else {
                println!(
                    "wrote {} ({} bytes, {} feature(s), {}x{})",
                    esc(&output.display().to_string()),
                    n,
                    doc.features.len(),
                    width,
                    height
                );
            }
            0
        }
    }
}

fn cmd_validate(input: &Path, json: bool) -> i32 {
    match load_doc(input) {
        Ok(doc) => {
            if json {
                let _ = write_stdout(
                    serde_json::json!({
                        "valid": true,
                        "features": doc.features.len(),
                        "coordinates": doc.coord_count
                    })
                    .to_string()
                    .as_bytes(),
                );
                println!();
            } else {
                println!(
                    "valid: {} feature(s), {} coordinate(s)",
                    doc.features.len(),
                    doc.coord_count
                );
            }
            0
        }
        Err((code, e)) => {
            if json {
                let _ = write_stdout(
                    serde_json::json!({
                        "valid": false,
                        "errors": [e]
                    })
                    .to_string()
                    .as_bytes(),
                );
                println!();
            } else {
                eprintln!("invalid: {e}");
            }
            code
        }
    }
}

fn cmd_info(input: &Path, json: bool) -> i32 {
    match load_doc(input) {
        Ok(doc) => {
            let (min_lon, min_lat, max_lon, max_lat) = geojson::bbox(&doc);
            if json {
                let counts: Vec<serde_json::Value> = geojson::type_counts(&doc)
                    .iter()
                    .map(|(k, v)| serde_json::json!({ "type": k, "count": v }))
                    .collect();
                let _ = write_stdout(
                    serde_json::json!({
                        "features": doc.features.len(),
                        "coordinates": doc.coord_count,
                        "bbox": {
                            "min_lon": min_lon, "min_lat": min_lat,
                            "max_lon": max_lon, "max_lat": max_lat
                        },
                        "types": counts
                    })
                    .to_string()
                    .as_bytes(),
                );
                println!();
            } else {
                println!("features: {}", doc.features.len());
                println!("coordinates: {}", doc.coord_count);
                println!("bbox: lon [{min_lon}, {max_lon}], lat [{min_lat}, {max_lat}]");
                for (t, c) in geojson::type_counts(&doc) {
                    println!("  {t}: {c}");
                }
            }
            0
        }
        Err((code, e)) => {
            eprintln!("error: {e}");
            code
        }
    }
}

fn cmd_template(name: &str, output: &Path) -> i32 {
    let text = match templates::template(name) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    if let Err(e) = check_output_path(output, &[]) {
        eprintln!("error: {e}");
        return 1;
    }
    let mut file = match open_output_file(output) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    if let Err(e) = file.write_all(text.as_bytes()) {
        eprintln!("error: cannot write output: {e}");
        return 2;
    }
    println!(
        "wrote template {name} to {}",
        esc(&output.display().to_string())
    );
    0
}
