#!/usr/bin/env python3
"""Check generated catalog integrity, audience isolation, counts and references."""

import argparse
import gzip
import hashlib
import json
import math
import pathlib
import sqlite3
from urllib.parse import urlsplit


def check_course(course, term, public):
    if public:
        assert not {"fce", "instructors", "syllabi"} & course.keys()
    links = course.get("syllabi", [])
    for link in links:
        url = urlsplit(link["url"])
        assert url.scheme == "https" and url.netloc == "canvas.cmu.edu"
        assert not term or link["term_id"] == term
    for section in course.get("sections", []):
        if public:
            assert not section["instructors"]
            assert "syllabi" not in section
            assert all("location" not in m for m in section["meetings"])
        for link in section.get("syllabi", []):
            assert link in links
            assert link["section"] in ("", section.get("label"), section["id"])


def check_syllabus_table(db, expected):
    assert db.execute("SELECT count(*) FROM catalog_syllabi").fetchone()[0] == expected
    for code, term, registry, section, url, raw in db.execute("SELECT * FROM catalog_syllabi"):
        link = json.loads(raw)
        assert (code, term, registry, section, url) == (
            link["course_code"], link["term_id"], link["term"], link["section"], link["url"]
        )
        check_course({"syllabi": [link]}, term, False)


def check_pagerank(db, expected=None):
    scores = dict(db.execute("SELECT code,pagerank FROM catalog_courses WHERE term_id=''"))
    assert scores and all(math.isfinite(score) and 0 < score <= 1 for score in scores.values())
    assert math.isclose(sum(scores.values()), 1.0, abs_tol=1e-5)
    if expected is not None:
        assert scores == expected
    for code, score, raw in db.execute("SELECT code,pagerank,payload_json FROM catalog_courses"):
        assert score == scores[code] == json.loads(raw)["pagerank"]
    return scores


def check_geneds(db, count, expected=None):
    categories = dict(db.execute("SELECT id,payload_json FROM catalog_geneds"))
    assert len(categories) == count
    if expected is not None:
        assert categories == expected
    memberships = {}
    for ident, raw in categories.items():
        category = json.loads(raw)
        assert category["id"] == ident
        assert category["college"] and category["category"] and category["courses"]
        if "navigation" in category:
            navigation = category["navigation"]
            assert navigation["version"] == 1
            assert navigation["cohortKey"] and navigation["cohortLabel"]
            assert navigation["cohortKind"] in ("entry", "catalog", "unspecified")
            assert isinstance(navigation["programs"], list)
            assert all(isinstance(program, str) and program for program in navigation["programs"])
            assert navigation["requirementLabel"] and isinstance(navigation["requirementPath"], list)
            assert len(navigation["equivalenceKey"]) == 64
        assert category["source_url"].startswith("https://")
        assert ident not in ("specific_sem", "intermittent")
        for code in category["courses"]:
            memberships.setdefault(code, set()).add(ident)
    codes = set()
    for code, raw in db.execute("SELECT code,payload_json FROM catalog_courses"):
        codes.add(code)
        assert set(json.loads(raw)["gened_tags"]) == memberships.get(code, set())
    assert memberships.keys() <= codes
    return categories


def check_instructor_fces(db, public, expected, full=None):
    people = dict(db.execute("SELECT id,payload_json FROM catalog_instructors"))
    summaries = db.execute("SELECT instructor_id,term_id,course_code,payload_json FROM catalog_instructor_fces ORDER BY 1,2,3").fetchall()
    if public:
        assert not people and not summaries
        return summaries
    assert len(summaries) == expected["summaries"]
    assert expected["matched_rows"] + expected["fce_only_rows"] == expected["linked_rows"]
    for raw in people.values():
        person = json.loads(raw)
        name = person["name"].strip()
        assert name and "[]" not in name
        assert person["fce_history_version"] == 1
        assert "fce_history" not in person  # Directory reads must stay small.
    observations = 0
    for ident, term, code, raw in summaries:
        assert ident in people
        row = json.loads(raw)
        assert (row["term_id"], row["course_code"]) == (term, code)
        assert row["observations"] > 0
        observations += row["observations"]
        for key, weight in row["weights"].items():
            assert weight >= 0
            assert row[key] is None if weight == 0 else math.isfinite(row[key])
        if row["total_students"] and row["n_responses"] is not None:
            assert math.isclose(row["response_rate"], row["n_responses"] / row["total_students"] * 100)
    assert observations == expected["linked_rows"]
    if full is not None:
        assert summaries == full
    return summaries


def check_instructor_fce_weights(db, summaries):
    """Independently recompute every summary from the preserved source observations."""
    metrics = ("hrs_per_week", "interest", "clarity", "objectives", "feedback", "importance", "explanation", "respect", "overall_teaching", "overall_course")
    responses = "json_extract(payload_json,'$.n_responses')"
    students = "json_extract(payload_json,'$.total_students')"
    columns = ["count(*)", f"sum({responses})", f"count({responses})", f"sum({students})", f"count({students})"]
    for key in metrics:
        value = f"json_extract(payload_json,'$.{key}')"
        present = f"{responses}>0 AND {value} IS NOT NULL"
        columns.extend((f"sum(CASE WHEN {present} THEN {value}*{responses} ELSE 0 END)", f"sum(CASE WHEN {present} THEN {responses} ELSE 0 END)"))
    query = "SELECT json_extract(payload_json,'$.instructor_id'),term_id,course_code," + ",".join(columns) + " FROM catalog_fces WHERE json_extract(payload_json,'$.instructor_id') IS NOT NULL GROUP BY 1,2,3"
    # nosemgrep: python.sqlalchemy.security.sqlalchemy-execute-raw-query.sqlalchemy-execute-raw-query
    source = {tuple(row[:3]): row[3:] for row in db.execute(query)}
    assert len(source) == len(summaries)
    for ident, term, code, raw in summaries:
        values = source[(ident, term, code)]
        summary = json.loads(raw)
        observations, n_responses, response_counts, total_students, student_counts = values[:5]
        assert summary["observations"] == observations
        assert summary["n_responses"] == (n_responses if response_counts == observations else None)
        assert summary["total_students"] == (total_students if student_counts == observations else None)
        assert set(summary["weights"]) == {*metrics, "response_rate"}
        for index, key in enumerate(metrics):
            weighted_sum, weight = values[5 + index * 2:7 + index * 2]
            assert summary["weights"][key] == weight
            if weight:
                assert math.isclose(summary[key], weighted_sum / weight, rel_tol=1e-9, abs_tol=1e-9)
            else:
                assert summary[key] is None


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--root", type=pathlib.Path, default=pathlib.Path("data/catalog"))
root = parser.parse_args().root
report = json.loads((root / "report.json").read_text())
assert report["courses"] > 0 and report["terms"]
pagerank_scores = None
gened_categories = None
for audience in ["public", "member"]:
    db = sqlite3.connect(root / f"{audience}.sqlite")
    assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
    if report.get("gened_mapping_version") == 1:
        gened_categories = check_geneds(db, report["gened_categories"], gened_categories)
    if "pagerank" in report:
        assert report["pagerank"]["n_nodes"] == report["courses"]
        pagerank_scores = check_pagerank(db, pagerank_scores)
    assert (
        db.execute("SELECT count(*) FROM catalog_courses WHERE term_id=''").fetchone()[
            0
        ]
        == report["courses"]
    )
    for term, raw in db.execute("SELECT term_id,payload_json FROM catalog_courses"):
        c = json.loads(raw)
        if term:
            assert term in c["offered_terms"]
        check_course(c, term, audience == "public")
    if audience == "public":
        assert db.execute("SELECT count(*) FROM catalog_instructors").fetchone()[0] == 0
        assert db.execute("SELECT count(*) FROM programs").fetchone()[0] == 0
        if "syllabus_links" in report:
            assert db.execute("SELECT count(*) FROM catalog_syllabi").fetchone()[0] == 0
    if audience == "member":
        assert db.execute("SELECT count(*) FROM programs").fetchone()[0] == report["program_audits"]
        for ident, payload in db.execute("SELECT id,payload_json FROM programs"):
            program = json.loads(payload)
            assert ident == program["id"] and program["name"] and isinstance(program["tree"], dict)
            assert program["tree"].get("choices") or program["tree"].get("constraints")
    if "syllabus_links" in report:
        check_syllabus_table(db, report["syllabus_links"] if audience == "member" else 0)
    if "fce_rows" in report:
        expected_fces = report["fce_rows"] if audience == "member" else 0
        assert db.execute("SELECT count(*) FROM catalog_fces").fetchone()[0] == expected_fces
        if audience == "public":
            assert db.execute("SELECT count(*) FROM catalog_courses WHERE overall_course IS NOT NULL").fetchone()[0] == 0
    instructor_summaries = None
    if report.get("instructor_fce_version") == 1:
        instructor_summaries = check_instructor_fces(db, audience == "public", report["instructor_fces"])
        if audience == "member":
            check_instructor_fce_weights(db, instructor_summaries)
            linked = db.execute("SELECT count(*) FROM catalog_fces WHERE json_extract(payload_json,'$.instructor_id') IS NOT NULL").fetchone()[0]
            audit = report["instructor_fces"]
            assert linked == audit["linked_rows"]
            assert linked + audit["unnamed_rows"] + audit["ta_rows"] + audit["invalid_course_rows"] == report["fce_rows"]
    browser_path = root / f"{audience}-browser.sqlite"
    with sqlite3.connect(browser_path) as browser:
        assert browser.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
        if report.get("instructor_fce_version") == 1:
            check_instructor_fces(browser, audience == "public", report["instructor_fces"], instructor_summaries)
            assert browser.execute("SELECT id,payload_json FROM catalog_instructors ORDER BY id").fetchall() == db.execute("SELECT id,payload_json FROM catalog_instructors ORDER BY id").fetchall()
        if report.get("gened_mapping_version") == 1:
            check_geneds(browser, report["gened_categories"], gened_categories)
        if "pagerank" in report:
            check_pagerank(browser, pagerank_scores)
        expected = {"", *report["terms"][:3]}
        covered = {
            term
            for (term,) in browser.execute(
                "SELECT term_id FROM catalog_coverage WHERE dataset='courses'"
            )
        }
        assert covered == expected
        for term in expected:
            query = "SELECT count(*) FROM catalog_courses WHERE term_id=?"
            assert browser.execute(query, (term,)).fetchone() == db.execute(
                query, (term,)
            ).fetchone()
        if "syllabus_links" in report:
            expected_links = report["syllabus_links"] if audience == "member" else 0
            check_syllabus_table(browser, expected_links)
        if "fce_rows" in report:
            trimmed = report.get("browser_projection_version", 1) >= 2
            assert browser.execute("SELECT count(*) FROM catalog_fces").fetchone()[0] == (0 if trimmed else expected_fces)
            if trimmed:
                assert browser.execute("SELECT count(*) FROM catalog_fce_summary").fetchone()[0] == 0
                query = "SELECT * FROM catalog_fce_aggregates ORDER BY course_code, semesters, seasons"
                assert browser.execute(query).fetchall() == db.execute(query).fetchall()
            if audience == "public":
                assert browser.execute("SELECT count(*) FROM catalog_courses WHERE overall_course IS NOT NULL").fetchone()[0] == 0
        for term, raw in browser.execute("SELECT term_id,payload_json FROM catalog_courses"):
            check_course(json.loads(raw), term, audience == "public")
        assert browser.execute("SELECT count(*) FROM programs").fetchone()[0] == 0
    with browser_path.open("rb") as plain, gzip.open(
        browser_path.with_suffix(".sqlite.gz"), "rb"
    ) as compressed:
        assert hashlib.file_digest(plain, "sha256").digest() == hashlib.file_digest(
            compressed, "sha256"
        ).digest()
    print(audience, "integrity and disclosure checks passed")
print(
    "Imported",
    report["courses"],
    "courses;",
    report["program_audits"],
    "program audits",
)
