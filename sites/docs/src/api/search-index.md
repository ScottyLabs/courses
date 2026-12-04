# Catalog search projections

The indexer generates search projections before it copies public/member catalogs into browser snapshots. Browser and API code consume these tables; they do not calculate FCE window averages.

- `catalog_search` is an FTS5 table with one document per distinct course. It indexes compact and hyphenated course codes, names, departments and descriptions without duplicating documents for historical terms.
- `catalog_fce_summary` stores response-weighted numerators and denominators for each course and semester, separately for overall-course rating and hours per week. Missing metrics have independent denominators; zero-response observations and Teaching Assistants do not contribute to the averages.
- `catalog_fce_aggregates` stores the final rating and workload for each supported window: 2, 4, 6 or all most recent matching semesters per course, crossed with each nonempty season subset. The `semesters=0` key means all. `seasons` is a bitmask: Spring=1, Summer=2, Fall=4. An empty season selection has no aggregate.
- Numeric indexes `(semesters, seasons, rating, course_code)` and `(semesters, seasons, hours, course_code)` support lookups within a selected window. The rating filter can perform an indexed numeric range scan.

These projections depend on `catalog_fces` being populated by the FCE importer. At build time, an empty observation table produces empty FCE projections. Once windows are materialized, browser snapshots clear `catalog_fces` and `catalog_fce_summary` while retaining `catalog_fce_aggregates` and its indexes; full server databases keep all three tables. Public catalogs contain no FCE observations or aggregates. Publishing retains the existing audience separation.

`report.json` records `search_index_version=1`. Rebuild existing catalogs to publish the projections; rerunning the scraper is unnecessary when the existing source data is sufficient.
