-- One document per distinct course, independent of term/audience projection.
CREATE VIRTUAL TABLE catalog_search USING fts5(
  code UNINDEXED, compact_code, name, department, description,
  tokenize='unicode61 remove_diacritics 2', prefix='2 3 4'
);
INSERT INTO catalog_search(code, compact_code, name, department, description)
  SELECT code, replace(code, '-', '') || ' ' || code, name,
    department, description
  FROM catalog_courses WHERE term_id = '';
