#!/usr/bin/env python3
"""Reproduce the README token-saving numbers (tokens ~= chars / 4).

Usage: python3 scripts/gen_bench_dump.py
Prints the geomap side (GeoJSON + one command) and the hand-written
matplotlib side, then the ratio. Both inputs live in the repo so
anyone can check the arithmetic.
"""
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent


def tokens(path: pathlib.Path) -> int:
    return len(path.read_text()) // 4


def main():
    geo = ROOT / "examples" / "cities.geojson"
    py = ROOT / "benches" / "matplotlib-workflow.py"
    cmd = "geomap render examples/cities.geojson --output cities.png"
    geo_tok = tokens(geo)
    cmd_tok = len(cmd) // 4
    py_tok = tokens(py)
    py_cmd = (
        "python3 benches/matplotlib-workflow.py "
        "examples/cities.geojson cities.png"
    )
    py_cmd_tok = len(py_cmd) // 4
    geomap_total = geo_tok + cmd_tok
    python_total = py_tok + py_cmd_tok
    print(f"GeoJSON (cities): {geo_tok} tokens")
    print(f"geomap command: {cmd_tok} tokens")
    print(f"geomap total: {geomap_total} tokens")
    print(f"matplotlib script: {py_tok} tokens")
    print(f"python command: {py_cmd_tok} tokens")
    print(f"python total: {python_total} tokens")
    print(
        f"token saving: {python_total / geomap_total:.1f}x "
        f"({geomap_total} vs {python_total} tokens)"
    )


if __name__ == "__main__":
    main()
