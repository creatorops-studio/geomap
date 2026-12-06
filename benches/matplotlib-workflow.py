#!/usr/bin/env python3
"""Hand-written reference workflow: render the cities GeoJSON to a PNG
with matplotlib. This is what an agent does WITHOUT geomap — it is the
baseline for the token-saving benchmark (tokens ~= chars / 4).

Run: python3 benches/matplotlib-workflow.py examples/cities.geojson out.png
Requires: matplotlib (pip install matplotlib).
"""
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    src, out = sys.argv[1], sys.argv[2]
    with open(src) as f:
        doc = json.load(f)
    lons, lats, names = [], [], []
    for feat in doc["features"]:
        geom = feat["geometry"]
        if geom["type"] != "Point":
            continue
        lon, lat = geom["coordinates"]
        lons.append(lon)
        lats.append(lat)
        props = feat.get("properties") or {}
        names.append(props.get("name", ""))
    # Equirectangular projection: lon/lat straight to x/y, auto-fit.
    fig, ax = plt.subplots(figsize=(8, 6), dpi=100)
    ax.set_facecolor("#f4f1ea")
    ax.scatter(lons, lats, s=80, c="#d94a4a", zorder=3)
    for lon, lat, name in zip(lons, lats, names):
        ax.annotate(
            name, (lon, lat), fontsize=12, color="#1f4e79",
            xytext=(6, 6), textcoords="offset points",
        )
    pad_lon = (max(lons) - min(lons)) * 0.1 or 1.0
    pad_lat = (max(lats) - min(lats)) * 0.1 or 1.0
    ax.set_xlim(min(lons) - pad_lon, max(lons) + pad_lon)
    ax.set_ylim(min(lats) - pad_lat, max(lats) + pad_lat)
    ax.set_aspect("equal")
    ax.axis("off")
    fig.savefig(out, bbox_inches="tight", facecolor="#f4f1ea")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
