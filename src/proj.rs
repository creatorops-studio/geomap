//! Map projections: equirectangular (default) and Mercator.
//!
//! Both project (lon, lat) in degrees to a unit square [0, 1] x [0, 1]
//! with y growing downwards (screen space). The caller scales the
//! unit square to the output image and flips y as needed. Mercator
//! clamps latitude to ±85.05112878° (the Web Mercator limit) so poles
//! never produce infinite values.

/// Mercator latitude clamp (Web Mercator limit, degrees).
pub const MERCATOR_LAT_LIMIT: f64 = 85.05112878;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Equirectangular,
    Mercator,
}

impl Projection {
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "equirectangular" | "equirect" | "plate-carree" | "platecarree" => {
                Ok(Projection::Equirectangular)
            }
            "mercator" | "web-mercator" | "webmercator" => Ok(Projection::Mercator),
            other => Err(format!(
                "unknown projection {other:?} (want equirectangular or mercator)"
            )),
        }
    }
}

/// Project (lon, lat) in degrees to the unit square [0,1] x [0,1],
/// x east, y south (screen space: y grows downwards).
pub fn project(proj: Projection, lon: f64, lat: f64) -> (f64, f64) {
    match proj {
        Projection::Equirectangular => ((lon + 180.0) / 360.0, (90.0 - lat) / 180.0),
        Projection::Mercator => {
            let clamped = lat.clamp(-MERCATOR_LAT_LIMIT, MERCATOR_LAT_LIMIT);
            let x = (lon + 180.0) / 360.0;
            let rad = clamped.to_radians();
            let y = 0.5 - (rad.tan() + 1.0 / rad.cos()).ln() / (2.0 * std::f64::consts::PI);
            (x, y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equirect_corners() {
        assert_eq!(
            project(Projection::Equirectangular, -180.0, 90.0),
            (0.0, 0.0)
        );
        assert_eq!(
            project(Projection::Equirectangular, 180.0, -90.0),
            (1.0, 1.0)
        );
        assert_eq!(project(Projection::Equirectangular, 0.0, 0.0), (0.5, 0.5));
    }

    #[test]
    fn mercator_equator_and_clamp() {
        let (x, y) = project(Projection::Mercator, 0.0, 0.0);
        assert_eq!((x, y), (0.5, 0.5));
        // Poles clamp to the same value as the limit.
        assert_eq!(
            project(Projection::Mercator, 0.0, 90.0),
            project(Projection::Mercator, 0.0, MERCATOR_LAT_LIMIT)
        );
        assert_eq!(
            project(Projection::Mercator, 0.0, -90.0),
            project(Projection::Mercator, 0.0, -MERCATOR_LAT_LIMIT)
        );
    }

    #[test]
    fn projection_names() {
        assert_eq!(
            Projection::from_str("Mercator").unwrap(),
            Projection::Mercator
        );
        assert_eq!(
            Projection::from_str("equirect").unwrap(),
            Projection::Equirectangular
        );
        assert!(Projection::from_str("bogus").is_err());
    }
}
