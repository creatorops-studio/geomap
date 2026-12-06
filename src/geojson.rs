//! GeoJSON parsing and validation.
//!
//! Accepts a single Geometry, a Feature, or a FeatureCollection.
//! All coordinates must be finite, with longitude in [-180, 180] and
//! latitude in [-90, 90]. Polygon rings must be closed (first position
//! equals last position) and contain at least 4 positions. Counts and
//! sizes are capped so a hostile file cannot exhaust memory.

use serde::Deserialize;

/// Hard caps (see `validate` for the rationale).
pub const MAX_COORDS: usize = 1_000_000;
pub const MAX_FEATURES: usize = 100_000;
pub const MAX_RING_POSITIONS: usize = 100_000;
pub const MAX_TEXT_LEN: usize = 10 * 1024 * 1024;

/// A single [lon, lat] position. Extra elements (altitude, etc.) are
/// rejected: the parser expects exactly two numbers.
pub type Position = [f64; 2];

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum Geometry {
    Point {
        coordinates: Position,
    },
    MultiPoint {
        coordinates: Vec<Position>,
    },
    LineString {
        coordinates: Vec<Position>,
    },
    MultiLineString {
        coordinates: Vec<Vec<Position>>,
    },
    Polygon {
        coordinates: Vec<Vec<Position>>,
    },
    MultiPolygon {
        coordinates: Vec<Vec<Vec<Position>>>,
    },
    GeometryCollection {
        geometries: Vec<Geometry>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct Feature {
    #[serde(default)]
    pub geometry: Option<Geometry>,
    #[serde(default)]
    pub properties: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum GeoJson {
    Geometry(Geometry),
    // FeatureCollection BEFORE Feature: a Feature's `geometry` is
    // Option<...>, so a collection would otherwise deserialize as a
    // Feature with geometry None (serde ignores unknown fields).
    FeatureCollection { features: Vec<Feature> },
    Feature(Feature),
}

/// A flattened feature: one geometry plus its optional properties.
#[derive(Debug, Clone)]
pub struct FlatFeature {
    pub geometry: Geometry,
    pub properties: Option<serde_json::Map<String, serde_json::Value>>,
}

/// A parsed document: the flattened features plus the total coordinate
/// count (used for the caps and for `info`).
#[derive(Debug, Clone)]
pub struct Document {
    pub features: Vec<FlatFeature>,
    pub coord_count: usize,
}

fn check_position(p: &Position) -> Result<(), String> {
    let (lon, lat) = (p[0], p[1]);
    if !lon.is_finite() || !lat.is_finite() {
        return Err("coordinate must be a finite number".to_string());
    }
    if !(-180.0..=180.0).contains(&lon) {
        return Err(format!("longitude {lon} out of range [-180, 180]"));
    }
    if !(-90.0..=90.0).contains(&lat) {
        return Err(format!("latitude {lat} out of range [-90, 90]"));
    }
    Ok(())
}

fn check_positions(ps: &[Position], count: &mut usize) -> Result<(), String> {
    for p in ps {
        check_position(p)?;
        *count += 1;
        if *count > MAX_COORDS {
            return Err(format!("too many coordinates (cap {MAX_COORDS})"));
        }
    }
    Ok(())
}

fn check_ring(ring: &[Position], count: &mut usize) -> Result<(), String> {
    if ring.len() < 4 {
        return Err(format!(
            "polygon ring has {} positions, need at least 4 (closed)",
            ring.len()
        ));
    }
    if ring.len() > MAX_RING_POSITIONS {
        return Err(format!(
            "polygon ring has {} positions (cap {MAX_RING_POSITIONS})",
            ring.len()
        ));
    }
    if ring.first() != ring.last() {
        return Err("polygon ring is not closed (first position != last position)".to_string());
    }
    check_positions(ring, count)
}

fn check_geometry(g: &Geometry, count: &mut usize) -> Result<(), String> {
    match g {
        Geometry::Point { coordinates } => {
            check_position(coordinates)?;
            *count += 1;
            if *count > MAX_COORDS {
                return Err(format!("too many coordinates (cap {MAX_COORDS})"));
            }
            Ok(())
        }
        Geometry::MultiPoint { coordinates } => check_positions(coordinates, count),
        Geometry::LineString { coordinates } => {
            if coordinates.len() < 2 {
                return Err("LineString needs at least 2 positions".to_string());
            }
            check_positions(coordinates, count)
        }
        Geometry::MultiLineString { coordinates } => {
            for line in coordinates {
                if line.len() < 2 {
                    return Err("LineString needs at least 2 positions".to_string());
                }
                check_positions(line, count)?;
            }
            Ok(())
        }
        Geometry::Polygon { coordinates } => {
            if coordinates.is_empty() {
                return Err("Polygon needs at least one ring".to_string());
            }
            for ring in coordinates {
                check_ring(ring, count)?;
            }
            Ok(())
        }
        Geometry::MultiPolygon { coordinates } => {
            for poly in coordinates {
                if poly.is_empty() {
                    return Err("Polygon needs at least one ring".to_string());
                }
                for ring in poly {
                    check_ring(ring, count)?;
                }
            }
            Ok(())
        }
        Geometry::GeometryCollection { geometries } => {
            for sub in geometries {
                check_geometry(sub, count)?;
            }
            Ok(())
        }
    }
}

/// Parse GeoJSON text into a validated [`Document`].
///
/// Errors are human-readable; the caller decides the exit code.
pub fn parse(text: &str) -> Result<Document, String> {
    if text.len() > MAX_TEXT_LEN {
        return Err(format!(
            "GeoJSON text is {} bytes (cap {} bytes)",
            text.len(),
            MAX_TEXT_LEN
        ));
    }
    let doc: GeoJson = serde_json::from_str(text).map_err(|e| format!("invalid GeoJSON: {e}"))?;
    let mut features: Vec<FlatFeature> = Vec::new();
    match doc {
        GeoJson::Geometry(g) => features.push(FlatFeature {
            geometry: g,
            properties: None,
        }),
        GeoJson::Feature(f) => {
            let g = f.geometry.ok_or_else(|| {
                "Feature has null geometry (v1 renders geometries only)".to_string()
            })?;
            features.push(FlatFeature {
                geometry: g,
                properties: f.properties,
            });
        }
        GeoJson::FeatureCollection { features: fs } => {
            if fs.len() > MAX_FEATURES {
                return Err(format!("too many features (cap {MAX_FEATURES})"));
            }
            for f in fs {
                let g = match f.geometry {
                    Some(g) => g,
                    None => continue, // null-geometry features are skipped
                };
                features.push(FlatFeature {
                    geometry: g,
                    properties: f.properties,
                });
            }
        }
    }
    if features.is_empty() {
        return Err("no renderable geometry in this GeoJSON".to_string());
    }
    let mut count = 0usize;
    for f in &features {
        check_geometry(&f.geometry, &mut count)?;
    }
    Ok(Document {
        features,
        coord_count: count,
    })
}

/// Compute the bounding box (min_lon, min_lat, max_lon, max_lat).
pub fn bbox(doc: &Document) -> (f64, f64, f64, f64) {
    let mut min_lon = f64::INFINITY;
    let mut min_lat = f64::INFINITY;
    let mut max_lon = f64::NEG_INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    fn visit(
        g: &Geometry,
        min_lon: &mut f64,
        min_lat: &mut f64,
        max_lon: &mut f64,
        max_lat: &mut f64,
    ) {
        let mut pos = |p: &Position| {
            *min_lon = min_lon.min(p[0]);
            *max_lon = max_lon.max(p[0]);
            *min_lat = min_lat.min(p[1]);
            *max_lat = max_lat.max(p[1]);
        };
        match g {
            Geometry::Point { coordinates } => pos(coordinates),
            Geometry::MultiPoint { coordinates } | Geometry::LineString { coordinates } => {
                for p in coordinates {
                    pos(p);
                }
            }
            Geometry::MultiLineString { coordinates } => {
                for line in coordinates {
                    for p in line {
                        pos(p);
                    }
                }
            }
            Geometry::Polygon { coordinates } => {
                for ring in coordinates {
                    for p in ring {
                        pos(p);
                    }
                }
            }
            Geometry::MultiPolygon { coordinates } => {
                for poly in coordinates {
                    for ring in poly {
                        for p in ring {
                            pos(p);
                        }
                    }
                }
            }
            Geometry::GeometryCollection { geometries } => {
                for sub in geometries {
                    visit(sub, min_lon, min_lat, max_lon, max_lat);
                }
            }
        }
    }
    for f in &doc.features {
        visit(
            &f.geometry,
            &mut min_lon,
            &mut min_lat,
            &mut max_lon,
            &mut max_lat,
        );
    }
    (min_lon, min_lat, max_lon, max_lat)
}

/// Count features per geometry type (for `info`).
pub fn type_counts(doc: &Document) -> Vec<(&'static str, usize)> {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    fn name(g: &Geometry) -> &'static str {
        match g {
            Geometry::Point { .. } => "Point",
            Geometry::MultiPoint { .. } => "MultiPoint",
            Geometry::LineString { .. } => "LineString",
            Geometry::MultiLineString { .. } => "MultiLineString",
            Geometry::Polygon { .. } => "Polygon",
            Geometry::MultiPolygon { .. } => "MultiPolygon",
            Geometry::GeometryCollection { .. } => "GeometryCollection",
        }
    }
    fn add(counts: &mut Vec<(&'static str, usize)>, n: &'static str) {
        if let Some(e) = counts.iter_mut().find(|(k, _)| *k == n) {
            e.1 += 1;
        } else {
            counts.push((n, 1));
        }
    }
    fn walk(g: &Geometry, counts: &mut Vec<(&'static str, usize)>) {
        add(counts, name(g));
        if let Geometry::GeometryCollection { geometries } = g {
            for sub in geometries {
                walk(sub, counts);
            }
        }
    }
    for f in &doc.features {
        walk(&f.geometry, &mut counts);
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(json: &str) -> Document {
        parse(json).expect("valid test GeoJSON")
    }

    #[test]
    fn point_parses() {
        let d = doc(r#"{"type":"Point","coordinates":[10.5,20.5]}"#);
        assert_eq!(d.features.len(), 1);
        assert_eq!(d.coord_count, 1);
        assert_eq!(bbox(&d), (10.5, 20.5, 10.5, 20.5));
    }

    #[test]
    fn feature_collection_parses() {
        let d = doc(r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{"name":"A"}},
              {"type":"Feature","geometry":null,"properties":null},
              {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]},"properties":{}}
            ]}"#);
        assert_eq!(d.features.len(), 2);
        assert_eq!(d.coord_count, 3);
    }

    #[test]
    fn rejects_lon_out_of_range() {
        assert!(parse(r#"{"type":"Point","coordinates":[181,0]}"#).is_err());
    }

    #[test]
    fn rejects_lat_out_of_range() {
        assert!(parse(r#"{"type":"Point","coordinates":[0,91]}"#).is_err());
    }

    #[test]
    fn rejects_nan() {
        // serde_json rejects NaN literals, so this is a JSON error.
        assert!(parse(r#"{"type":"Point","coordinates":[NaN,0]}"#).is_err());
    }

    #[test]
    fn rejects_unclosed_ring() {
        assert!(parse(r#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}"#).is_ok());
        assert!(parse(r#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1]]]}"#).is_err());
    }

    #[test]
    fn rejects_short_linestring() {
        assert!(parse(r#"{"type":"LineString","coordinates":[[0,0]]}"#).is_err());
    }

    #[test]
    fn rejects_three_element_position() {
        assert!(parse(r#"{"type":"Point","coordinates":[0,0,100]}"#).is_err());
    }

    #[test]
    fn rejects_unknown_type() {
        assert!(parse(r#"{"type":"Circle","coordinates":[0,0]}"#).is_err());
    }

    #[test]
    fn bbox_multi() {
        let d = doc(r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":{"type":"Point","coordinates":[-10,-20]},"properties":null},
              {"type":"Feature","geometry":{"type":"Point","coordinates":[30,40]},"properties":null}
            ]}"#);
        assert_eq!(bbox(&d), (-10.0, -20.0, 30.0, 40.0));
    }

    #[test]
    fn type_counts_work() {
        let d = doc(r#"{"type":"FeatureCollection","features":[
              {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":null},
              {"type":"Feature","geometry":{"type":"Point","coordinates":[1,1]},"properties":null},
              {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]},"properties":null}
            ]}"#);
        let c = type_counts(&d);
        assert_eq!(c, vec![("Point", 2), ("LineString", 1)]);
    }
}
