//! Rendering: GeoJSON → pixels (PNG via tiny-skia) and → SVG text.
//!
//! Both renderers share one transform: the data's projected bounding
//! box is fitted into the output canvas with a fixed padding, keeping
//! the aspect ratio (letterboxed). A degenerate bbox (a single point,
//! or a zero-width/zero-height box) is expanded by a small epsilon so
//! the map never divides by zero.
//!
//! Labels are rendered in SVG only (`<text>` elements, using the
//! style's `label_key` property). PNG output renders geometry only
//! in v1 — tiny-skia has no text rasterizer and bundling a font
//! engine is out of scope. This is stated in the README.

use tiny_skia::{Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::geojson::{bbox, Document, Geometry};
use crate::proj::{project, Projection};
use crate::style::Style;
use crate::util::xml_escape;

/// Output size caps (also enforced by the CLI).
pub const PADDING: f32 = 24.0;

/// A fitted view: projected bbox → pixel transform.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// Pixel scale (unit-square units → pixels).
    pub scale: f32,
    /// Pixel offset added after scaling.
    pub offset_x: f32,
    /// Pixel offset added after scaling.
    pub offset_y: f32,
}

impl View {
    /// Fit the document's projected bbox into a canvas of the given
    /// size (keeping aspect ratio, with [`PADDING`] around it).
    pub fn fit(doc: &Document, proj: Projection, width: u32, height: u32) -> View {
        let (min_lon, min_lat, max_lon, max_lat) = bbox(doc);
        // Project the four corners; the projected bbox is the min/max
        // of the projected corners (Mercator is monotonic in both axes
        // inside the clamped range, equirectangular is linear).
        let mut xs = [0.0f64; 4];
        let mut ys = [0.0f64; 4];
        for (i, (lon, lat)) in [
            (min_lon, min_lat),
            (min_lon, max_lat),
            (max_lon, min_lat),
            (max_lon, max_lat),
        ]
        .iter()
        .enumerate()
        {
            let (x, y) = project(proj, *lon, *lat);
            xs[i] = x;
            ys[i] = y;
        }
        let mut min_x = xs.iter().cloned().fold(f64::INFINITY, f64::min);
        let mut max_x = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let mut min_y = ys.iter().cloned().fold(f64::INFINITY, f64::min);
        let mut max_y = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        // Degenerate boxes (a single point, a vertical/horizontal line)
        // get a small epsilon so the scale stays finite.
        if (max_x - min_x).abs() < 1e-9 {
            min_x -= 0.005;
            max_x += 0.005;
        }
        if (max_y - min_y).abs() < 1e-9 {
            min_y -= 0.005;
            max_y += 0.005;
        }
        let avail_w = (width as f32 - 2.0 * PADDING).max(1.0);
        let avail_h = (height as f32 - 2.0 * PADDING).max(1.0);
        let scale_x = avail_w / (max_x - min_x) as f32;
        let scale_y = avail_h / (max_y - min_y) as f32;
        let scale = scale_x.min(scale_y);
        // Center the fitted box in the canvas.
        let fitted_w = (max_x - min_x) as f32 * scale;
        let fitted_h = (max_y - min_y) as f32 * scale;
        let offset_x = (width as f32 - fitted_w) / 2.0 - min_x as f32 * scale;
        let offset_y = (height as f32 - fitted_h) / 2.0 - min_y as f32 * scale;
        View {
            scale,
            offset_x,
            offset_y,
        }
    }

    /// Map a (lon, lat) to pixel coordinates.
    pub fn to_px(&self, proj: Projection, lon: f64, lat: f64) -> (f32, f32) {
        let (x, y) = project(proj, lon, lat);
        (
            x as f32 * self.scale + self.offset_x,
            y as f32 * self.scale + self.offset_y,
        )
    }
}

/// Render the document to a tiny-skia pixmap.
pub fn render_png(
    doc: &Document,
    proj: Projection,
    style: &Style,
    width: u32,
    height: u32,
) -> Pixmap {
    let mut pix = Pixmap::new(width, height).expect("canvas size was validated before rendering");
    pix.fill(style.background.to_skia());
    let view = View::fit(doc, proj, width, height);
    let mut fill_paint = Paint::default();
    fill_paint.set_color(style.fill.to_skia());
    fill_paint.anti_alias = true;
    let mut stroke_paint = Paint::default();
    stroke_paint.set_color(style.stroke.to_skia());
    stroke_paint.anti_alias = true;
    let mut point_paint = Paint::default();
    point_paint.set_color(style.point_fill.to_skia());
    point_paint.anti_alias = true;
    let stroke = Stroke {
        width: style.stroke_width,
        ..Default::default()
    };
    for f in &doc.features {
        draw_geometry_png(
            &f.geometry,
            proj,
            &view,
            &mut pix,
            &fill_paint,
            &stroke_paint,
            &stroke,
            &point_paint,
            style,
        );
    }
    pix
}

fn draw_geometry_png(
    g: &Geometry,
    proj: Projection,
    view: &View,
    pix: &mut Pixmap,
    fill_paint: &Paint,
    stroke_paint: &Paint,
    stroke: &Stroke,
    point_paint: &Paint,
    style: &Style,
) {
    match g {
        Geometry::Point { coordinates } => {
            let (x, y) = view.to_px(proj, coordinates[0], coordinates[1]);
            let mut pb = PathBuilder::new();
            pb.push_circle(x, y, style.point_radius);
            if let Some(path) = pb.finish() {
                pix.fill_path(
                    &path,
                    point_paint,
                    tiny_skia::FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        Geometry::MultiPoint { coordinates } => {
            for p in coordinates {
                let (x, y) = view.to_px(proj, p[0], p[1]);
                let mut pb = PathBuilder::new();
                pb.push_circle(x, y, style.point_radius);
                if let Some(path) = pb.finish() {
                    pix.fill_path(
                        &path,
                        point_paint,
                        tiny_skia::FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        Geometry::LineString { coordinates } => {
            draw_polyline_png(coordinates, proj, view, pix, stroke_paint, stroke, false);
        }
        Geometry::MultiLineString { coordinates } => {
            for line in coordinates {
                draw_polyline_png(line, proj, view, pix, stroke_paint, stroke, false);
            }
        }
        Geometry::Polygon { coordinates } => {
            draw_polygon_png(
                coordinates,
                proj,
                view,
                pix,
                fill_paint,
                stroke_paint,
                stroke,
            );
        }
        Geometry::MultiPolygon { coordinates } => {
            for poly in coordinates {
                draw_polygon_png(poly, proj, view, pix, fill_paint, stroke_paint, stroke);
            }
        }
        Geometry::GeometryCollection { geometries } => {
            for sub in geometries {
                draw_geometry_png(
                    sub,
                    proj,
                    view,
                    pix,
                    fill_paint,
                    stroke_paint,
                    stroke,
                    point_paint,
                    style,
                );
            }
        }
    }
}

fn draw_polyline_png(
    coords: &[[f64; 2]],
    proj: Projection,
    view: &View,
    pix: &mut Pixmap,
    stroke_paint: &Paint,
    stroke: &Stroke,
    close: bool,
) {
    if coords.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    for (i, p) in coords.iter().enumerate() {
        let (x, y) = view.to_px(proj, p[0], p[1]);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if close {
        pb.close();
    }
    if let Some(path) = pb.finish() {
        pix.stroke_path(&path, stroke_paint, stroke, Transform::identity(), None);
    }
}

fn draw_polygon_png(
    rings: &[Vec<[f64; 2]>],
    proj: Projection,
    view: &View,
    pix: &mut Pixmap,
    fill_paint: &Paint,
    stroke_paint: &Paint,
    stroke: &Stroke,
) {
    if rings.is_empty() {
        return;
    }
    let mut pb = PathBuilder::new();
    for ring in rings {
        if ring.len() < 2 {
            continue;
        }
        for (i, p) in ring.iter().enumerate() {
            let (x, y) = view.to_px(proj, p[0], p[1]);
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.close();
    }
    if let Some(path) = pb.finish() {
        pix.fill_path(
            &path,
            fill_paint,
            tiny_skia::FillRule::EvenOdd,
            Transform::identity(),
            None,
        );
        pix.stroke_path(&path, stroke_paint, stroke, Transform::identity(), None);
    }
}

/// Render the document to an SVG string.
///
/// Labels come from the feature property named by
/// `style.label_key` (a string property only); label text is XML
/// escaped. Geometry coordinates are rounded to 2 decimals.
pub fn render_svg(
    doc: &Document,
    proj: Projection,
    style: &Style,
    width: u32,
    height: u32,
) -> String {
    let view = View::fit(doc, proj, width, height);
    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n"
    ));
    out.push_str(&format!(
        "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n",
        style.background.to_hex()
    ));
    for f in &doc.features {
        draw_geometry_svg(&f.geometry, proj, &view, style, &mut out);
        // Label: the feature's point (or polygon centroid fallback is
        // the first coordinate) — only for features with a string
        // property under label_key.
        if let Some(key) = &style.label_key {
            if let Some(props) = &f.properties {
                if let Some(serde_json::Value::String(label)) = props.get(key) {
                    if let Some((x, y)) = label_anchor(&f.geometry, proj, &view) {
                        out.push_str(&format!(
                            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>\n",
                            x,
                            y,
                            style.stroke.to_hex(),
                            xml_escape(label)
                        ));
                    }
                }
            }
        }
    }
    out.push_str("</svg>\n");
    out
}

/// Pixel anchor for a feature's label: the point itself, the first
/// coordinate of a line/polygon, or the first sub-geometry.
fn label_anchor(g: &Geometry, proj: Projection, view: &View) -> Option<(f32, f32)> {
    match g {
        Geometry::Point { coordinates } => Some(view.to_px(proj, coordinates[0], coordinates[1])),
        Geometry::MultiPoint { coordinates } => {
            coordinates.first().map(|p| view.to_px(proj, p[0], p[1]))
        }
        Geometry::LineString { coordinates } => {
            coordinates.first().map(|p| view.to_px(proj, p[0], p[1]))
        }
        Geometry::MultiLineString { coordinates } => coordinates
            .first()
            .and_then(|l| l.first())
            .map(|p| view.to_px(proj, p[0], p[1])),
        Geometry::Polygon { coordinates } => coordinates
            .first()
            .and_then(|r| r.first())
            .map(|p| view.to_px(proj, p[0], p[1])),
        Geometry::MultiPolygon { coordinates } => coordinates
            .first()
            .and_then(|p| p.first())
            .and_then(|r| r.first())
            .map(|p| view.to_px(proj, p[0], p[1])),
        Geometry::GeometryCollection { geometries } => geometries
            .first()
            .and_then(|sub| label_anchor(sub, proj, view)),
    }
}

fn draw_geometry_svg(g: &Geometry, proj: Projection, view: &View, style: &Style, out: &mut String) {
    match g {
        Geometry::Point { coordinates } => {
            let (x, y) = view.to_px(proj, coordinates[0], coordinates[1]);
            out.push_str(&format!(
                "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{}\" fill=\"{}\"/>\n",
                style.point_radius,
                style.point_fill.to_hex()
            ));
        }
        Geometry::MultiPoint { coordinates } => {
            for p in coordinates {
                let (x, y) = view.to_px(proj, p[0], p[1]);
                out.push_str(&format!(
                    "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{}\" fill=\"{}\"/>\n",
                    style.point_radius,
                    style.point_fill.to_hex()
                ));
            }
        }
        Geometry::LineString { coordinates } => {
            let pts = points_attr(coordinates, proj, view);
            out.push_str(&format!(
                "<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                style.stroke.to_hex(),
                style.stroke_width
            ));
        }
        Geometry::MultiLineString { coordinates } => {
            for line in coordinates {
                let pts = points_attr(line, proj, view);
                out.push_str(&format!(
                    "<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                    style.stroke.to_hex(),
                    style.stroke_width
                ));
            }
        }
        Geometry::Polygon { coordinates } => {
            let d = path_attr(coordinates, proj, view);
            out.push_str(&format!(
                "<path d=\"{d}\" fill=\"{}\" fill-opacity=\"{:.3}\" stroke=\"{}\" stroke-width=\"{}\" fill-rule=\"evenodd\"/>\n",
                style.fill.to_hex(),
                style.fill.opacity(),
                style.stroke.to_hex(),
                style.stroke_width
            ));
        }
        Geometry::MultiPolygon { coordinates } => {
            for poly in coordinates {
                let d = path_attr(poly, proj, view);
                out.push_str(&format!(
                    "<path d=\"{d}\" fill=\"{}\" fill-opacity=\"{:.3}\" stroke=\"{}\" stroke-width=\"{}\" fill-rule=\"evenodd\"/>\n",
                    style.fill.to_hex(),
                    style.fill.opacity(),
                    style.stroke.to_hex(),
                    style.stroke_width
                ));
            }
        }
        Geometry::GeometryCollection { geometries } => {
            for sub in geometries {
                draw_geometry_svg(sub, proj, view, style, out);
            }
        }
    }
}

fn points_attr(coords: &[[f64; 2]], proj: Projection, view: &View) -> String {
    let mut s = String::new();
    for p in coords {
        let (x, y) = view.to_px(proj, p[0], p[1]);
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&format!("{x:.2},{y:.2}"));
    }
    s
}

fn path_attr(rings: &[Vec<[f64; 2]>], proj: Projection, view: &View) -> String {
    let mut s = String::new();
    for ring in rings {
        for (i, p) in ring.iter().enumerate() {
            let (x, y) = view.to_px(proj, p[0], p[1]);
            if i == 0 {
                s.push_str(&format!("M{x:.2},{y:.2}"));
            } else {
                s.push_str(&format!(" L{x:.2},{y:.2}"));
            }
        }
        s.push_str(" Z");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geojson::parse;

    fn sample() -> Document {
        parse(
            r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{"name":"Origin"}},
              {"type":"Feature","geometry":{"type":"LineString","coordinates":[[-10,-10],[10,10]]},"properties":null},
              {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[-5,-5],[5,-5],[5,5],[-5,5],[-5,-5]]]},"properties":null}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn view_fits_and_centers() {
        let doc = sample();
        let v = View::fit(&doc, Projection::Equirectangular, 800, 600);
        // The data spans lon -10..10, lat -10..10; the fitted box is
        // centered, so the origin maps near the canvas center.
        let (x, y) = v.to_px(Projection::Equirectangular, 0.0, 0.0);
        assert!((x - 400.0).abs() < 1.0);
        assert!((y - 300.0).abs() < 1.0);
    }

    #[test]
    fn single_point_view_is_finite() {
        let doc = parse(r#"{"type":"Point","coordinates":[12.5,41.9]}"#).unwrap();
        let v = View::fit(&doc, Projection::Mercator, 800, 600);
        assert!(v.scale.is_finite() && v.scale > 0.0);
        let (x, y) = v.to_px(Projection::Mercator, 12.5, 41.9);
        assert!(x.is_finite() && y.is_finite());
        assert!((x - 400.0).abs() < 1.0);
        assert!((y - 300.0).abs() < 1.0);
    }

    #[test]
    fn png_renders_and_has_content() {
        let doc = sample();
        let pix = render_png(
            &doc,
            Projection::Equirectangular,
            &Style::default(),
            400,
            300,
        );
        assert_eq!((pix.width(), pix.height()), (400, 300));
        // The background is not uniform: some pixel differs from the
        // background color (a point/line/polygon was drawn).
        let bg = Style::default().background;
        let data = pix.data();
        let mut differs = false;
        for chunk in data.chunks_exact(4) {
            if chunk[0] != bg.r || chunk[1] != bg.g || chunk[2] != bg.b {
                differs = true;
                break;
            }
        }
        assert!(differs, "rendered image is all background");
    }

    #[test]
    fn svg_renders_with_label_escaped() {
        let doc = parse(
            r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{"name":"A <B> & \"C\""}}
            ]}"#,
        )
        .unwrap();
        let svg = render_svg(
            &doc,
            Projection::Equirectangular,
            &Style::default(),
            400,
            300,
        );
        assert!(svg.contains("<circle"));
        assert!(svg.contains("A &lt;B&gt; &amp; &quot;C&quot;"));
        assert!(!svg.contains("A <B>"));
    }

    #[test]
    fn svg_polygon_and_line() {
        let doc = sample();
        let svg = render_svg(&doc, Projection::Mercator, &Style::default(), 400, 300);
        assert!(svg.contains("<polyline"));
        assert!(svg.contains("<path"));
        assert!(svg.starts_with("<svg"));
        assert!(svg.trim_end().ends_with("</svg>"));
    }
}
