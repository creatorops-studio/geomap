# Security policy

## Reporting a vulnerability

Do not open a public issue. Email the maintainer via the contact listed on
https://creatorops-studio.com and describe the issue, the affected
version, and steps to reproduce. We will acknowledge within 5 business days.

## Scope notes

- This tool reads a GeoJSON file you point it at and writes one PNG or SVG
  you name. It never uploads anything anywhere: the free build makes zero
  network calls.
- It never fetches map tiles, never calls a map API, and bundles no map
  data. The only input is your GeoJSON.
- It never executes code from a GeoJSON file: input is parsed as data only,
  coordinates are validated (finite, longitude [-180, 180], latitude
  [-90, 90]), and polygon rings must be closed.
- It never writes to the input file (read-only by design). `--output` is
  refused when it is a symlink, a hardlink, or the same file as an input.
- SVG labels come from feature properties and are XML-escaped; XML
  1.0-illegal control characters are dropped.
- It never writes to the network, never reads environment variables for
  secrets, and never embeds credentials: there are none to embed.
