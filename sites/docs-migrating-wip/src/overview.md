# Overview

The CMU Courses project has three layers:

1. `courses-scraper` pulls course information, sections, program audits, and syllabi from Stellic and Canvas. Output lands under `exported/` as JSON files keyed by course code, program, and term.

1. `courses-index --import-catalog exported` builds the public/member SQLite catalogs. Add `--publish` to verify and publish the encrypted release to S3.

1. Two APIs consume the catalog: `courses-api` is the public REST surface, and `courses-web-api` is the web app's backend, which serves the SPA bundle and the catalog to the browser on a single origin.

The scraper section below documents the per-source collection logic.
