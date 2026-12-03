-- Old catalogs have no generated FCE windows. This empty TEMP projection lets
-- ordinary search work; custom FCE windows remain unavailable until a rebuild.
CREATE TEMP TABLE IF NOT EXISTS catalog_fce_aggregates (
  semesters INTEGER, seasons INTEGER, course_code TEXT,
  rating REAL, hours REAL, terms_json TEXT,
  PRIMARY KEY(semesters, seasons, course_code)
);
CREATE INDEX IF NOT EXISTS temp.fce_rating_window ON catalog_fce_aggregates(semesters, seasons, rating, course_code);
CREATE INDEX IF NOT EXISTS temp.fce_hours_window ON catalog_fce_aggregates(semesters, seasons, hours, course_code);
