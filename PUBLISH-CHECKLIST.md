# Publish checklist — geomap (PREPARE ONLY, do NOT execute)

**Status: ready to publish, waiting for flag lift.** The GitHub account
creatorops-studio is flagged (boss order 6/12/2026 07:18: temporarily
STOP creating new public repos and publishing to GitHub until the flag
lifts). Run these steps only after the flag is lifted (main chat
announces it).

## Steps (in order)

1. Create the repo (no owner prefix — the prefixed form 404s on
   `/users/`):
   `gh repo create geomap --public --description "<README hook verbatim>" --homepage https://creatorops-studio.com`
   Repo description must be the README hook VERBATIM:
   "geomap — Mapbox Static Images for AI Agents: Turn your GeoJSON into a PNG/SVG map in one command — no API key, no upload, no tiles — with 4.2x fewer tokens than hand-written matplotlib code. One offline Rust binary, no Node, no Chrome, no account. Free."
2. Check `git remote -v` — origin is often missing after `gh repo
   create`; add manually if needed:
   `git remote add origin https://github.com/creatorops-studio/geomap.git`
3. Push the main branch:
   `git push -u origin main`
   (Local commit is already on branch `main`; do NOT push before the
   flag lifts.)
4. Set 20 topics via the topics endpoint with `--input` and a JSON
   file `{"names": [...]}` (a repo PATCH with `--field topics` does
   NOT apply; `-f names='[...]'` gets 422):
   `gh api repos/creatorops-studio/geomap/topics --method PUT --input topics.json`
   Topics: ai-agents, ai-tools, cli, command-line-tool, creatorops-studio,
   developer-tools, geojson, gis, map, map-rendering, mapping, mcp,
   mcp-server, model-context-protocol, offline, open-source, rust,
   static-map, svg, vector-map
   (20 topics; verify the count after setting.)
5. Create Release v0.1.0 with the binary attached (assets keep the
   binary's basename — the `#name` rename does not take effect in
   this gh version, so upload as-is):
   `gh release create v0.1.0 target/release/geomap --title "v0.1.0" --notes "<release notes>"`
6. Verify `cargo install --git` end-to-end OUTSIDE /tmp
   (`CARGO_TARGET_DIR` + `CARGO_HOME` on the root fs, e.g.
   `~/tmp/cargo-verify/`; if it 401s through the proxy, use
   `CARGO_NET_GIT_FETCH_WITH_CLI=true`):
   `cargo install --git https://github.com/creatorops-studio/geomap`
   then `geomap --version` (must print `geomap 0.1.0`) and a smoke
   render of `examples/cities.geojson`.
7. Verify metadata with BOTH `gh api` and unauthenticated `curl`:
   - `gh api repos/creatorops-studio/geomap --jq '{description, homepage, license: .license.spdx_id, default_branch, private}'`
     (description = hook verbatim, homepage = https://creatorops-studio.com,
     license = MIT, default_branch = main, private = false)
   - unauthenticated `curl -s https://api.github.com/repos/creatorops-studio/geomap | head -5`
     (note: unauthenticated curl can hit GitHub's 60/hour rate limit
     on the shared egress IP — if it returns a rate-limit message,
     retry later; the authenticated `gh api` check is authoritative)
   - Download the Release binary and compare its sha256 with the
     audited binary hash in the README.
8. Restore the CI workflow (needs `workflow` scope — `gh auth refresh
   -s workflow` with the boss's browser, or the GitHub web UI):
   copy `docs/ci.yml.pending` to `.github/workflows/ci.yml` and push.

## After publish

- Tell the parent (main agent of this side chat): repo URL, commit,
  Release asset hash, `cargo install --git` result, metadata check.
- The parent hands SEO-PAGE.md to the SEO chat; the SEO team deploys
  the product page and runs the hub/nav/footer/sitemap update script.
- The parent reports stars + revenue + funnel bottleneck to main chat.
