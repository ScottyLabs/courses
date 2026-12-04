# Department names

`crates/courses-index/catalog/departments.json` is the index-owned prefix-to-name mapping. The indexer writes the readable name to the course's `department` SQL column and JSON payload. `department_code` in the payload preserves the two-digit prefix for URLs and filter IDs. Search indexes the name. Both public and member catalogs receive the same labels.

All 63 department prefixes in the current catalog are covered. New, unknown prefixes remain usable as their original code and are listed once in the build report warnings; the indexer never invents a name.

Every public/member database and browser snapshot also includes `catalog_departments(code, name)`. It contains the complete mapping, including departments with no courses in a selected term. `catalog_coverage` records `dataset='departments', term_id=''`. Course prefixes retain leading zeroes as TEXT. Unknown observed prefixes receive a code-as-name fallback row.

```sql
SELECT code, name FROM catalog_departments ORDER BY name, code;
```

Sources checked December 3, 2026:

- [CMU Registrar academic contacts, updated December 1, 2026](https://www.cmu.edu/es/forms/contacts.pdf)
- [The HUB department legend](https://www.cmu.edu/hub/legend2.html)
- [CMU Syllabus Registry department filters](https://syllabus-registry.tli.cmu.edu/)
- [School of Computer Science course catalog](https://coursecatalog.web.cmu.edu/schools-colleges/schoolofcomputerscience/courses/)

The mapping uses current labels for 17 (Software and Societal Systems), 36 (Statistics and Data Science), 82 (Languages, Cultures and Applied Linguistics), 84 (Carnegie Mellon Institute for Strategy and Technology), 86 (Neuroscience Institute), and 93 (Arts and Entertainment Management). Legacy 08 remains Institute for Software Research. Prefix 62 uses the broad CFA Interdisciplinary label; BXA is 52. The Tepper labels distinguish 45 (MBA), 46 (specialized master's programs), 47 (PhD), and 70 (undergraduate). Prefix 46 spans Business Analytics, Computational Finance, Management, and Product Management.

Rebuild and publish the catalogs to update existing deployments. Existing browser tabs need to reload their catalog afterward.

## Prefix list

| Prefix | Department |
| -- | -- |
| 02 | Computational Biology |
| 03 | Biological Sciences |
| 04 | Information and Communication Technology |
| 05 | Human-Computer Interaction |
| 06 | Chemical Engineering |
| 07 | SCS Interdisciplinary |
| 08 | Institute for Software Research |
| 09 | Chemistry |
| 10 | Machine Learning |
| 11 | Language Technologies Institute |
| 12 | Civil and Environmental Engineering |
| 14 | Information Networking Institute |
| 15 | Computer Science |
| 16 | Robotics |
| 17 | Software and Societal Systems |
| 18 | Electrical and Computer Engineering |
| 19 | Engineering and Public Policy |
| 21 | Mathematical Sciences |
| 24 | Mechanical Engineering |
| 27 | Materials Science and Engineering |
| 32 | Naval Science (ROTC) |
| 33 | Physics |
| 36 | Statistics and Data Science |
| 37 | Qatar Campus-Wide Studies |
| 38 | MCS Interdisciplinary |
| 39 | CIT Interdisciplinary |
| 42 | Biomedical Engineering |
| 45 | Business Administration (MBA) |
| 46 | Tepper Master's Programs |
| 47 | Business Administration (PhD) |
| 48 | Architecture |
| 49 | Integrated Innovation Institute |
| 51 | Design |
| 52 | BXA Intercollege Degree Programs |
| 53 | Entertainment Technology |
| 54 | Drama |
| 57 | Music |
| 60 | Art |
| 62 | CFA Interdisciplinary |
| 64 | Center for the Arts in Society |
| 65 | Dietrich College Undeclared |
| 66 | Dietrich College Interdisciplinary |
| 67 | Information Systems |
| 69 | Physical Education |
| 70 | Business Administration (Undergraduate) |
| 73 | Economics |
| 76 | English |
| 79 | History |
| 80 | Philosophy |
| 82 | Languages, Cultures and Applied Linguistics |
| 84 | Carnegie Mellon Institute for Strategy and Technology |
| 85 | Psychology |
| 86 | Neuroscience Institute |
| 88 | Social and Decision Sciences |
| 90 | Public Policy and Management |
| 91 | Public Management |
| 92 | Medical Management |
| 93 | Arts and Entertainment Management |
| 94 | Heinz College-Wide Courses |
| 95 | Information Systems Management |
| 96 | Silicon Valley |
| 98 | Student-Taught Courses (StuCo) |
| 99 | University-Wide Studies |
