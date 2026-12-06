# SEO page content — geomap (for https://creatorops-studio.com/products/geomap)
# Prepared by the free-round builder. The SEO team adds this page to the
# website AFTER the repo is live. Do not publish before the repo exists.

## Page meta
- Slug: /products/geomap
- Title: geomap — Free Open-Source GeoJSON Renderer CLI for AI Agents | CreatorOps Studio
- Meta description: Turn your GeoJSON into a PNG/SVG map in one command — no API key, no upload, no tiles — with a free offline Rust CLI. MCP server for Claude Code, Cursor & Codex. MIT licensed.
- Keywords: geojson renderer cli, geojson to png, geojson to svg, static map cli, mapbox static images alternative, offline map renderer, mcp geojson, claude code map
- Canonical: https://creatorops-studio.com/products/geomap
- Repo: https://github.com/creatorops-studio/geomap

## JSON-LD (SoftwareApplication)
```json
{
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  "name": "geomap",
  "applicationCategory": "DeveloperApplication",
  "operatingSystem": "Windows, macOS, Linux",
  "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
  "license": "https://opensource.org/licenses/MIT",
  "programmingLanguage": "Rust",
  "url": "https://creatorops-studio.com/products/geomap",
  "downloadUrl": "https://github.com/creatorops-studio/geomap",
  "softwareVersion": "0.1.0",
  "description": "Free open-source offline GeoJSON renderer CLI for AI agents — your GeoJSON in, a PNG/SVG map out in one command. No tiles, no API, no upload. MCP server included."
}
```

## H1
geomap — Free Open-Source GeoJSON Renderer CLI for AI Agents

## Intro (answers the search query in the first paragraph — OPTIMIZED hook, use verbatim)
geomap — Mapbox Static Images for AI Agents: Turn your GeoJSON into a PNG/SVG map in one command — no API key, no upload, no tiles — with 4.2x fewer tokens than hand-written matplotlib code. One offline Rust binary, no Node, no Chrome, no account. Free.

## H2 sections
### One GeoJSON file, one map
`geomap render data.geojson --output map.png` turns your GeoJSON — points, lines, polygons, any of the six geometry types plus GeometryCollection — into a PNG or SVG map. Equirectangular projection by default, Mercator with `--projection mercator`. The bounding box is auto-fitted with padding, so you never compute a viewport by hand. `geomap template cities --output cities.geojson` writes a starter file with three European capitals so you can try it in a minute.

### Validate and inspect before you render
`geomap validate` checks the structure (valid GeoJSON types, finite coordinates in range, closed polygon rings, LineStrings with at least 2 positions) and reports problems with a clear message. `geomap info` prints the bounding box, feature and type counts, and the coordinate total — the numbers an agent needs before deciding how to render.

### Built for AI agents first
MCP server with four tools (`render_map`, `validate_geojson`, `map_info`, `list_styles`). An agent that wants the same map without geomap hand-writes a matplotlib script (423 tokens) plus the render command; geomap does the same job from a 92-token GeoJSON file plus one command (106 tokens total) — 4.2x fewer tokens, measured (tokens ≈ chars/4, see the repo README for the full benchmark and the reproduction files).

### Honest about the limits
No base-map tiles — geomap renders only the geometries in your GeoJSON on a plain background. No streets, no place names, no satellite imagery, no coastline data; nothing is downloaded or bundled. If you need a real base map, use Mapbox or Google Static Maps. Projections are equirectangular and Mercator only. Labels are SVG-only in v1 (PNG renders geometry only). No routing, no geocoding, no place search.

### Free, offline, MIT
Single static binary (1.4 MB), no cloud, no account. No Python runtime, no API key, no upload. Free core is the whole renderer; Pro (coming later, $10–29/month) adds presets, brand kits and a Cloud API.

## FAQ (for the page + AI search)
- **Is geomap really free?** Yes — MIT licensed, free core forever. Pro is a separate paid tier for presets/brand-kits/API features.
- **Does it work offline?** Yes. 100% local; no network calls at all in the free build. No tiles are downloaded, ever.
- **How fast is it?** ~3.9 ms to render the sample templates (regions + cities PNG 800×600 + regions SVG), ~2.6 ms cold start, ~7.4 MiB peak RSS, measured (mean of 3 runs). The README publishes the full benchmark table.
- **Does it replace Mapbox Static Images?** No — Mapbox and Google Static Maps are the standard for real maps with base tiles (streets, place names, satellite). geomap renders only your own GeoJSON data, with no tiles and no API key.
- **What formats does it output?** PNG (`.png`) and SVG (`.svg`). SVG includes text labels; PNG renders geometry only in v1.
- **What projections are supported?** Equirectangular (default) and Mercator. Both are simple, offline projections.
- **How do I use it with Claude Code?** Add the MCP server block from the repo README to your MCP config; the agent gets `render_map`, `validate_geojson`, `map_info`, `list_styles`.

## Screenshots / media to capture for the page
- Terminal: `template` + `validate` + `render` on the cities example (3 points, PNG + SVG).
- Rendered PNG of the regions template (Iberia + Italy, Mercator).
- Rendered SVG of the cities template (with labels) as the hero image.
- Terminal: `bench` output (4.2x tokens, render/RSS table).
- The demo GIF from the repo (template → validate → render PNG → render SVG → info → bench).
