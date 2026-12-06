#!/bin/sh
# Demo: template a sample GeoJSON, validate it, render PNG + SVG, show
# info and bench. Run from the repo root: ./demo/demo.sh
# Requires a release build: cargo build --release (the GIF must show the
# release binary's size and timings, matching the README benchmark table).
BIN="${BIN:-./target/release/geomap}"
if [ ! -x "$BIN" ]; then
  echo "building first..."
  cargo build --release --quiet
fi
cd "$(dirname "$0")/.."
echo "\$ geomap template cities --output /tmp/gm-demo-cities.geojson"
"$BIN" template cities --output /tmp/gm-demo-cities.geojson
echo
echo "\$ geomap validate /tmp/gm-demo-cities.geojson"
"$BIN" validate /tmp/gm-demo-cities.geojson
echo
echo "\$ geomap render /tmp/gm-demo-cities.geojson --output /tmp/gm-demo-cities.png"
"$BIN" render /tmp/gm-demo-cities.geojson --output /tmp/gm-demo-cities.png
echo
echo "\$ geomap render /tmp/gm-demo-cities.geojson --output /tmp/gm-demo-cities.svg"
"$BIN" render /tmp/gm-demo-cities.geojson --output /tmp/gm-demo-cities.svg
echo
echo "\$ geomap info /tmp/gm-demo-cities.geojson"
"$BIN" info /tmp/gm-demo-cities.geojson
echo
echo "\$ geomap bench"
"$BIN" bench
