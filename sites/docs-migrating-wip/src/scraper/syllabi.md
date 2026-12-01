# Syllabus links

See the current [syllabus scraping guide](../../../docs/src/courses-scraper/running.md#syllabus-links).

The scraper walks Canvas Syllabus Registry course `3769`, follows each term/department's `Available Syllabi` module, and saves one JSON URL record per module item. File items use the CMU download URL returned by the Files API; Page items use the Canvas page URL. Unavailable placeholders are skipped. No document bytes are downloaded or uploaded.

The member SQLite catalog imports these records by course, term and section. Public catalogs exclude them. Canvas remains responsible for file access.
