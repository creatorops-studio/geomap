# geomap — Mapbox Static Images for AI Agents

> geomap — Mapbox Static Images for AI Agents: Turn your GeoJSON into a PNG/SVG map in one command — no API key, no upload, no tiles — with 4.2x fewer tokens than hand-written matplotlib code. One offline Rust binary, no Node, no Chrome, no account. Free.

![demo](demo/demo.gif)

Mapbox Static Images API and Google Static Maps API are the standard for real maps with base tiles (both paid and online), and QGIS is free and full-featured but heavy. The gap geomap fills is **one single offline Rust binary** — no API key, no upload, no account — that turns a GeoJSON file into a PNG/SVG map in one command. MCP server included, so an agent gets the same operations without shelling out.

## The honest limits (read this first)

- **No base-map tiles.** geomap renders ONLY the geometries in your GeoJSON on a plain background. There are no streets, no place names, no satellite imagery, no coastline data — nothing is downloaded or bundled. If you need a real base map, use Mapbox or Google Static Maps.
- **No external data, ever.** The tool makes zero network calls. The only input is the GeoJSON file you point it at.
- **Simple projections only.** Equirectangular (default) and Mercator. No other projections in v1.
- **Labels are SVG-only in v1.** SVG output includes `<text>` labels from the feature property named by the style (`name` by default). PNG output renders geometry only — tiny-skia has no text rasterizer and bundling a font engine is out of scope for v1.
- **No routing, no geocoding, no place search.** geomap draws what you give it; it does not look anything up.
- **Token saving is 4.2x.** The GeoJSON is short, but so is a hand-written matplotlib script — the saving comes from not writing the script, the projection math and the plotting setup by hand. Both numbers are in the repo (`benches/matplotlib-workflow.py`, `scripts/gen_bench_dump.py`) so anyone can check the arithmetic.

## Install

```sh
cargo install --git https://github.com/creatorops-studio/geomap
```

Or download the `geomap` binary from the [v0.1.0 release](https://github.com/creatorops-studio/geomap/releases/tag/v0.1.0) (Linux x86_64). Single static binary, no runtime dependencies.

## Quickstart (1 minute)

```sh
# 1. Write a sample GeoJSON (three European capitals)
geomap template cities --output cities.geojson

# 2. Check it
geomap validate cities.geojson
# valid: 3 feature(s), 3 coordinate(s)

# 3. Render a PNG map (equirectangular, default style)
geomap render cities.geojson --output cities.png
# wrote cities.png (13813 bytes, 3 feature(s), 800x600)

# 4. Render an SVG map instead (labels included)
geomap render cities.geojson --output cities.svg
# wrote cities.svg (596 bytes, 3 feature(s), 800x600)

# 5. Info: bounding box + counts
geomap info cities.geojson
# features: 3
# coordinates: 3
# bbox: lon [2.3522, 13.405], lat [41.9028, 52.52]
#   Point: 3
```

## Options

```sh
# Mercator projection, dark style, custom size
geomap render regions.geojson --output regions.png \
  --projection mercator --style dark --width 1200 --height 900

# Custom colors (override the named style)
geomap render cities.geojson --output cities.png \
  --fill "#e0f0ff" --stroke "#003366"

# A JSON style file (overrides the named style, then flags win)
geomap render cities.geojson --output cities.png \
  --style-file my-style.json

# Machine-readable output
geomap render cities.geojson --output cities.png --json
geomap validate cities.geojson --json
geomap info cities.geojson --json
```

Style JSON fields (all optional): `background`, `fill`, `stroke`,
`point_fill` (colors as `#rrggbb` or `#rrggbbaa`), `stroke_width`
(0–50), `point_radius` (0–100), `label_key` (a property name, or
`null` to disable labels). Built-in named styles: `default`, `dark`,
`mono` (see `geomap mcp` → `list_styles`).

## The input (GeoJSON)

Any of: a single Geometry, a Feature, or a FeatureCollection. All
six geometry types are supported (Point, MultiPoint, LineString,
MultiLineString, Polygon, MultiPolygon) plus GeometryCollection.
Limits: input file ≤ 10 MiB, ≤ 100,000 features, ≤ 1,000,000
coordinates, polygon rings ≤ 100,000 positions. Coordinates must be
finite, longitude in [-180, 180], latitude in [-90, 90]; polygon
rings must be closed (first position equals last) with at least 4
positions; LineStrings need at least 2 positions. Features with a
null geometry are skipped in a FeatureCollection (a bare Feature
with null geometry is rejected).

## Benchmarks

Measured on this VM (1.5 shared CPUs, release binary `geomap` 1,382,632 B, sha256 `2a5f71522f2470c227ba00eaca5abd834df6a3bff74f6133f3e952f2333e4c07`), sample templates `examples/regions.geojson` + `examples/cities.geojson`:

| Metric | Value |
|---|---|
| Render (regions + cities PNG 800x600 + regions SVG) | 3.9 ms mean (6 bench invocations: 2.9 / 3.3 / 3.4 / 3.8 / 4.5 / 5.2 ms; single runs 1.1–7.8 ms) |
| Cold start (`--version`) | 2.6 ms mean (2.5 / 2.5 / 2.5 / 2.5 / 3.0 ms) |
| Peak RSS | 7,436–7,592 KiB (~7.3–7.4 MiB) |
| Binary | 1,382,632 B |
| Token saving | **4.2x** (GeoJSON 92 + command 14 = 106 tokens vs matplotlib script 423 + command 18 = 441 tokens; tokens ≈ chars/4, see `benches/matplotlib-workflow.py` and `scripts/gen_bench_dump.py`) |

Reproduce it with `geomap bench` (run from the repo root).

## MCP server

```sh
geomap mcp
```

Four tools: `render_map`, `validate_geojson`, `map_info`, `list_styles`. Add the server block from the repo to your MCP config for Claude Code, Cursor or Codex. Lines are capped at 1 MiB; an overlong line is drained before the error is reported so the stream stays in sync. PNG previews are returned as base64 (capped at 8 MiB encoded); SVG text is capped at 8 MiB.

## Security

- The binary makes **zero network calls** and never executes code from a GeoJSON file: input is parsed as data only, coordinates are validated (finite, in range), and output is a PNG/SVG you name.
- Caps on every size and count (see "The input" above, plus canvas 16–4096 px per side), so a hostile file cannot exhaust memory or disk. Declared sizes are never trusted: input files are read through a 10 MiB cap on bytes actually read (not on `metadata().len()`, which is 0 for /dev/zero, procfs and pipes).
- `--output` is refused when it is a symlink, a hardlink, or the same file as an input. Parent directories are opened component-wise with `O_NOFOLLOW`, so a symlinked parent is refused instead of followed.
- Terminal output escapes control characters, raw ANSI and bidi/invisible Unicode. SVG labels are XML-escaped and XML 1.0-illegal control characters are dropped.
- Full audit report: `~/workspace/security-audits/geomap/run-1/` (Gate 1 + Gate 2, findings fixed at source with regression tests).

## Contributing

```sh
cargo test            # 37 tests, debug + release
cargo fmt --check     # clean
cargo build --release # the shipped binary
```

## License

MIT. The free core is open source forever. Pro (coming later, $10–29/month) adds presets, brand kits and a Cloud API — it is a separate closed-source tier under a Commercial License (`docs/COMMERCIAL-LICENSE.md`, draft).
