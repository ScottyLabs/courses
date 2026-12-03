-- Shared by the browser catalog reader and Rust JSON API.
-- ?1 is a validated JSON search request. MATCH syntax is constructed from literal tokens.
WITH
request AS (SELECT json(?1) AS q),
base AS MATERIALIZED (
  SELECT c.*, coalesce(json_extract(payload_json, '$.pagerank'), 0) AS centrality
  FROM catalog_courses c, request
  WHERE term_id = coalesce(json_extract(q, '$.term'), '')
),
-- Materialize BM25 before applying window functions; SQLite requires this context.
hits AS MATERIALIZED (
  SELECT code, -bm25(catalog_search, 0, 20, 8, 2, 1) AS text_score
  FROM catalog_search
  WHERE catalog_search MATCH json_extract(?1, '$.match')
),
-- With a rating filter, use a numeric range scan within the chosen window.
fce AS MATERIALIZED (
  SELECT course_code, rating, hours, terms_json FROM catalog_fce_aggregates, request
  WHERE semesters = json_extract(q, '$.fce_semesters') AND seasons = json_extract(q, '$.fce_season_mask')
    AND json_extract(q, '$.member') = 1
    AND json_type(q, '$.min_fce') = 'null' AND json_type(q, '$.max_fce') = 'null'
  UNION ALL
  SELECT course_code, rating, hours, terms_json FROM catalog_fce_aggregates INDEXED BY fce_rating_window, request
  WHERE semesters = json_extract(q, '$.fce_semesters') AND seasons = json_extract(q, '$.fce_season_mask')
    AND json_extract(q, '$.member') = 1
    AND (json_type(q, '$.min_fce') != 'null' OR json_type(q, '$.max_fce') != 'null')
    AND rating >= coalesce(json_extract(q, '$.min_fce'), 0)
    AND rating <= coalesce(json_extract(q, '$.max_fce'), 5)
),
metrics AS MATERIALIZED (
  SELECT b.*, coalesce(h.text_score, 0) AS text_score,
    CASE WHEN json_extract(q, '$.member') = 1 THEN
      CASE WHEN NOT EXISTS (SELECT 1 FROM catalog_fce_aggregates)
        AND json_extract(q, '$.fce_semesters') = 4 AND json_extract(q, '$.fce_season_mask') = 7
        THEN json_extract(b.payload_json, '$.fce.overall_course') ELSE f.rating END END AS rating,
    CASE WHEN json_extract(q, '$.member') = 1 THEN
      CASE WHEN NOT EXISTS (SELECT 1 FROM catalog_fce_aggregates)
        AND json_extract(q, '$.fce_semesters') = 4 AND json_extract(q, '$.fce_season_mask') = 7
        THEN json_extract(b.payload_json, '$.fce.hrs_per_week') ELSE f.hours END END AS hours, f.terms_json
  FROM base b LEFT JOIN hits h USING(code) LEFT JOIN fce f ON f.course_code = b.code, request
  WHERE json_extract(q, '$.search') = '' OR h.code IS NOT NULL
),
filtered AS MATERIALIZED (
  SELECT m.* FROM metrics m, request
  WHERE (json_extract(q, '$.department') IS NULL OR department = json_extract(q, '$.department') COLLATE NOCASE
      OR substr(code, 1, 2) = json_extract(q, '$.department'))
    AND (json_extract(q, '$.level') IS NULL OR level = json_extract(q, '$.level'))
    AND (json_extract(q, '$.min_units') IS NULL OR units >= json_extract(q, '$.min_units'))
    AND (json_extract(q, '$.max_units') IS NULL OR units <= json_extract(q, '$.max_units'))
    AND (json_extract(q, '$.min_fce') IS NULL OR rating >= json_extract(q, '$.min_fce'))
    AND (json_extract(q, '$.max_fce') IS NULL OR rating <= json_extract(q, '$.max_fce'))
    AND (json_extract(q, '$.offered_in') IS NULL
      OR instr('|' || offered_in || '|', '|' || json_extract(q, '$.offered_in') || '|') > 0)
    AND (json_extract(q, '$.gened') IS NULL OR EXISTS (
      SELECT 1 FROM json_each(m.payload_json, '$.gened_tags') WHERE value = json_extract(q, '$.gened')))
    AND (json_type(q, '$.codes') = 'null' OR code IN (SELECT value FROM json_each(q, '$.codes')))
),
scored AS (
  SELECT f.*,
    CASE WHEN json_extract(q, '$.search') = '' THEN centrality
    ELSE 0.75 * text_score / nullif((SELECT max(text_score) FROM hits), 0)
      + 0.20 * coalesce(centrality / nullif(centrality + (SELECT avg(centrality) FROM base), 0), 0)
      + 0.05 * (instr(lower(name), json_extract(q, '$.search')) > 0) END AS relevance,
    (json_extract(q, '$.compact') != '' AND replace(code, '-', '') = json_extract(q, '$.compact')) AS exact_code
  FROM filtered f, request
),
page AS MATERIALIZED (
  SELECT CASE WHEN json_extract(q, '$.member') = 1 THEN
      json_set(payload_json, '$.fce.overall_course', rating, '$.fce.hrs_per_week', hours, '$.fce.terms', json(coalesce(terms_json, json_extract(payload_json, '$.fce.terms'), '[]')))
    ELSE json_remove(payload_json, '$.fce', '$.instructors', '$.syllabi') END AS payload
  FROM scored, request
  ORDER BY
    CASE WHEN json_extract(q, '$.sort') = 'relevance' THEN exact_code END DESC,
    CASE WHEN json_extract(q, '$.sort') = 'relevance' THEN coalesce(relevance, 0) END DESC,
    CASE WHEN json_extract(q, '$.sort') = 'course-name' THEN name END COLLATE NOCASE ASC,
    CASE WHEN json_extract(q, '$.sort') = 'units-asc' THEN units END ASC NULLS LAST,
    CASE WHEN json_extract(q, '$.sort') = 'units-desc' THEN units END DESC NULLS LAST,
    CASE WHEN json_extract(q, '$.sort') = 'fce-asc' THEN rating END ASC NULLS LAST,
    CASE WHEN json_extract(q, '$.sort') = 'fce-desc' THEN rating END DESC NULLS LAST,
    CASE WHEN json_extract(q, '$.sort') = 'hours-asc' THEN hours END ASC NULLS LAST,
    CASE WHEN json_extract(q, '$.sort') = 'hours-desc' THEN hours END DESC NULLS LAST,
    code ASC
  LIMIT json_extract(?1, '$.page_size')
  OFFSET (json_extract(?1, '$.page') - 1) * json_extract(?1, '$.page_size')
)
SELECT json_object(
  'items', json((SELECT json_group_array(json(payload)) FROM page)),
  'total', (SELECT count(*) FROM filtered),
  'page', json_extract(?1, '$.page'),
  'page_size', json_extract(?1, '$.page_size'),
  'pagerank_available', EXISTS (SELECT 1 FROM base WHERE centrality > 0),
  'fce_history_available', EXISTS (SELECT 1 FROM catalog_fce_aggregates)
) AS result;
