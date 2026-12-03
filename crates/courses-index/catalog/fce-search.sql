-- Aggregate individual survey rows once; custom windows sum these exact numerators
-- and denominators, preserving response weights and metric-specific missing values.
CREATE TABLE catalog_fce_summary (
  course_code TEXT, term_id TEXT,
  rating_sum REAL, rating_weight REAL, hours_sum REAL, hours_weight REAL,
  PRIMARY KEY(course_code, term_id)
);
INSERT INTO catalog_fce_summary
SELECT course_code, term_id,
  sum(CASE WHEN json_extract(payload_json, '$.n_responses') > 0 THEN
    json_extract(payload_json, '$.overall_course') * json_extract(payload_json, '$.n_responses') END),
  sum(CASE WHEN json_extract(payload_json, '$.overall_course') IS NOT NULL
    AND json_extract(payload_json, '$.n_responses') > 0 THEN json_extract(payload_json, '$.n_responses') END),
  sum(CASE WHEN json_extract(payload_json, '$.n_responses') > 0 THEN
    json_extract(payload_json, '$.hrs_per_week') * json_extract(payload_json, '$.n_responses') END),
  sum(CASE WHEN json_extract(payload_json, '$.hrs_per_week') IS NOT NULL
    AND json_extract(payload_json, '$.n_responses') > 0 THEN json_extract(payload_json, '$.n_responses') END)
FROM catalog_fces
WHERE coalesce(json_extract(payload_json, '$.college'), '') != 'Teaching Assistants'
GROUP BY course_code, term_id;

-- The UI exposes these finite windows. Materializing each combination allows a
-- range index on the final averages, rather than scanning survey rows at search time.
CREATE TABLE catalog_fce_aggregates (
  semesters INTEGER, seasons INTEGER, course_code TEXT,
  rating REAL, hours REAL, terms_json TEXT,
  PRIMARY KEY(semesters, seasons, course_code)
);
INSERT INTO catalog_fce_aggregates
WITH season_sets(mask) AS (VALUES(1),(2),(3),(4),(5),(6),(7)),
windows(n) AS (VALUES(2),(4),(6),(0)),
ranked AS (
  SELECT s.*, mask,
    dense_rank() OVER (PARTITION BY course_code, mask ORDER BY substr(term_id, 2) DESC,
      CASE substr(term_id, 1, 1) WHEN 'F' THEN 3 WHEN 'M' THEN 2 ELSE 1 END DESC) AS recency
  FROM catalog_fce_summary s JOIN season_sets ON
    (mask & CASE substr(term_id, 1, 1) WHEN 'S' THEN 1 WHEN 'M' THEN 2 WHEN 'F' THEN 4 ELSE 0 END) != 0
)
SELECT n, mask, course_code,
  1.0 * sum(rating_sum) / nullif(sum(rating_weight), 0),
  1.0 * sum(hours_sum) / nullif(sum(hours_weight), 0),
  json_group_array(term_id ORDER BY recency)
FROM ranked CROSS JOIN windows
WHERE n = 0 OR recency <= n
GROUP BY n, mask, course_code;
CREATE INDEX fce_rating_window ON catalog_fce_aggregates(semesters, seasons, rating, course_code);
CREATE INDEX fce_hours_window ON catalog_fce_aggregates(semesters, seasons, hours, course_code);
