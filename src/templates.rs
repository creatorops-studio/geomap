//! Built-in templates: small sample GeoJSON documents.
//!
//! The templates use real places (cities, a river, a region) so the
//! demo and the benchmarks render something recognizable. They are
//! data the user supplies in the same shape as their own GeoJSON —
//! no map dataset is bundled beyond these examples.

/// (name, description, GeoJSON text)
pub fn templates() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "cities",
            "Three European capitals as points (Paris, Berlin, Rome).",
            CITIES,
        ),
        (
            "route",
            "A LineString route from London to Istanbul with two stops.",
            ROUTE,
        ),
        (
            "regions",
            "Two polygons: a rough Iberia and a rough Italy.",
            REGIONS,
        ),
    ]
}

pub fn template(name: &str) -> Result<&'static str, String> {
    for (n, _, text) in templates() {
        if n == name {
            return Ok(text);
        }
    }
    Err(format!(
        "unknown template {name:?} (want cities, route, or regions)"
    ))
}

const CITIES: &str = r#"{"type":"FeatureCollection","features":[
{"type":"Feature","geometry":{"type":"Point","coordinates":[2.3522,48.8566]},"properties":{"name":"Paris"}},
{"type":"Feature","geometry":{"type":"Point","coordinates":[13.4050,52.5200]},"properties":{"name":"Berlin"}},
{"type":"Feature","geometry":{"type":"Point","coordinates":[12.4964,41.9028]},"properties":{"name":"Rome"}}
]}"#;

const ROUTE: &str = r#"{"type":"FeatureCollection","features":[
{"type":"Feature","geometry":{"type":"LineString","coordinates":[[-0.1278,51.5074],[2.3522,48.8566],[12.4964,41.9028],[28.9784,41.0082]]},"properties":{"name":"London–Istanbul"}},
{"type":"Feature","geometry":{"type":"Point","coordinates":[-0.1278,51.5074]},"properties":{"name":"London"}},
{"type":"Feature","geometry":{"type":"Point","coordinates":[28.9784,41.0082]},"properties":{"name":"Istanbul"}}
]}"#;

const REGIONS: &str = r#"{"type":"FeatureCollection","features":[
{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[-9.3,43.8],[-9.3,36.0],[-2.0,36.0],[3.3,42.4],[-1.8,43.4],[-9.3,43.8]]]},"properties":{"name":"Iberia"}},
{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[7.0,44.0],[10.0,44.0],[12.5,45.6],[14.0,45.6],[16.0,40.0],[16.0,38.0],[15.6,38.2],[12.5,41.8],[10.5,42.8],[8.0,44.0],[7.0,44.0]]]},"properties":{"name":"Italy"}}
]}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geojson::parse;

    #[test]
    fn all_templates_parse() {
        for (name, _, text) in templates() {
            parse(text).unwrap_or_else(|e| panic!("template {name} failed to parse: {e}"));
        }
    }

    #[test]
    fn unknown_template_errors() {
        assert!(template("atlantis").is_err());
    }
}
