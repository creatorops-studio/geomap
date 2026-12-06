# Reddit drafts — geomap (DRAFTS ONLY, never post without permission)
# Post ONLY after the repo is live (GitHub flag lifted) and main chat says go.
# r/opensource: LATER post (after the combined first-3-tools post has aged
# + community contributions in between, keeping self-promo <10%).
# r/rust: weekly-thread comment only (no standalone showcase — the tool is
# <4 months old and Rule 7 forbids showcase posts for it).
# Other subs (GIS, maps, data visualization) were NOT checked — do NOT
# draft or post there until their live rules are read.

## r/opensource — LATER post (flair: Promotional, Rule 2 <10% self-promo, Rule 4 MIT LICENSE ✓, Rule 6 participate in discussion)
Title: geomap — turn your GeoJSON into a PNG/SVG map in one command (offline Rust CLI + MCP)

Body:
I built geomap because every time an AI agent wanted a map from GeoJSON it had to hand-write a matplotlib script, do the projection math, and set up the plot — or pay for a Mapbox/Google Static Maps API key and upload the data.

geomap is one offline Rust binary: a GeoJSON file in (points, lines, polygons, all six geometry types + GeometryCollection), a PNG or SVG map out. Equirectangular (default) or Mercator, auto-fit bbox, styles (fill/stroke/width/markers), SVG labels. No tiles, no API, no upload, no account. MCP server with four tools (`render_map`, `validate_geojson`, `map_info`, `list_styles`).

Honest numbers, measured on a small VM (in the README):
- 4.2x fewer tokens than the hand-written matplotlib workflow (106 vs 441 tokens, chars/4)
- Render the sample templates in ~2.8 ms, cold start ~2.8 ms, peak RSS ~7.4 MiB
- Single static binary, 1.4 MB, no Python, no API key

Honest limits: no base-map tiles (no streets, no place names, no satellite imagery — it renders only your GeoJSON on a plain background), projections are equirectangular/Mercator only, labels are SVG-only in v1, no routing/geocoding. Mapbox and Google Static Maps are still the standard for real base maps — geomap is for agents that want one offline command.

Repo: https://github.com/creatorops-studio/geomap (MIT, free)
Product page: https://creatorops-studio.com/products/geomap

## r/rust — weekly "What's Everyone Working on This Week?" thread comment ONLY
One short comment, disclosing "I built this": geomap, a Rust CLI that renders GeoJSON to PNG/SVG offline (tiny-skia raster, hand-rolled SVG writer, equirectangular + Mercator projections), with an MCP server. 4.2x fewer tokens than the hand-written matplotlib workflow, ~2.8 ms renders. No tiles, no API. MIT.
