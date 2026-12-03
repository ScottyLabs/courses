# Course search

The course search screen calls `searchCourses` on the typed catalog reader. It reads the public snapshot anonymously and the member snapshot only with confirmed CMU access. Catalog SQL runs in a worker. Personal saved-course writes remain on the authenticated API; anonymous saved courses stay in localStorage.

The browser reader and `GET /api/courses` execute the same query in `sites/web/src/lib/sql/course-search.sql`. The HTTP API accepts `search`, `sort`, `department`, `level`, `min_units`, `max_units`, `offered_in`, `gened`, `min_fce`, `max_fce`, `fce_semesters`, `fce_seasons`, `codes`, `term`, `page`, and `page_size`. `units` remains an HTTP shorthand for equal lower/upper unit bounds. `codes` is a comma-separated list; an explicit empty list matches nothing. Course levels are exact hundred-level bands, including 500.

Text input is converted to quoted literal FTS5 prefix tokens, joined with AND. Course IDs accept hyphens, spaces or compact digits. Exact IDs sort first under relevance. Remaining relevance combines weighted BM25 (75%), bounded prerequisite PageRank (20%), and a title-phrase bonus (5%); an empty query browses by PageRank. PageRank measures prerequisite centrality, not enrollment. Code is the final stable tie-breaker. Filtering and sorting apply to the complete match set before pagination, and the response includes the exact total even for a page past the end.

Explicit sorts are `relevance`, `course-id`, `course-name`, `units-asc`, `units-desc`, `fce-asc`, `fce-desc`, `hours-asc`, and `hours-desc`. Missing numeric values sort last in either direction. FCE bounds and FCE/workload sorts require member access in both the reader and API.

FCE filters, workload sorts and displayed metrics use the same precomputed window. `fce_semesters` is 2, 4 (default), 6 or `all`; `fce_seasons` contains S, M and/or F (all by default). The indexer owns [precomputation and numeric indexes](search-index.md). Search never aggregates survey observations. Rating filters use the `(semesters, seasons, rating, course_code)` range index.

Older catalogs can create a temporary text index without modifying the downloaded file. Missing FCE projections are represented by an empty temporary table, never computed in the browser or API. Stored FCE summaries remain available for the default window; other windows report unavailable metrics until the catalog is rebuilt. `pagerank_available` and `fce_history_available` describe these limitations. New catalogs already contain all projections.

Search text, filters, sort, saved-course scope and page are retained in the URL. Requests are debounced, stale results are discarded, and session changes clear member results and dispose the member worker.

Validation: browser and Rust API tests execute a shared set of ranking/filter/pagination cases. The query-plan test verifies a numeric FCE rating range scan. Index tests cover response weights, independent missing metrics, season windows and audience separation.
