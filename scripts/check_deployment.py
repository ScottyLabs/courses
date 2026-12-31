#!/usr/bin/env python3
"""Read-only anonymous checks against a deployed browser-facing service."""

import argparse
import hashlib
import json
import urllib.error
import urllib.request

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("origin")
args = parser.parse_args()
origin = args.origin.rstrip("/")


def get(path):
    # origin is the deployment the operator checks
    # nosemgrep: python.lang.security.audit.dynamic-urllib-use-detected.dynamic-urllib-use-detected
    request = urllib.request.Request(
        origin + path, headers={"User-Agent": "CMUCourses-DeploymentCheck/1.0"}
    )
    with urllib.request.urlopen(request, timeout=45) as response:
        return response.read()


assert get("/api/health") == b"ok", "Unexpected /api/health response"
terms = json.loads(get("/api/terms"))
assert terms
term = terms[0]["id"]
page = json.loads(get(f"/api/courses?term={term}&page_size=3"))
assert page["total"] > 0
for course in page["items"]:
    assert "fce" not in course and "instructors" not in course
    for section in course["sections"]:
        assert not section["instructors"]
        assert all("location" not in meeting for meeting in section["meetings"])
for route in [
    "/api/instructors",
    "/api/schedules",
    "/api/degree-plan",
    "/api/degree-plans",
    "/api/profile/friends",
    "/api/profile/schedule-sharing",
    f"/api/friend-schedules?term={term}",
    "/api/catalog/member-version",
    "/api/catalog/member-binary",
    f"/api/finals?term={term}",
]:
    try:
        get(route)
    except urllib.error.HTTPError as error:
        assert error.code == 401, (route, error.code)
        assert json.loads(error.read())["message"] == "CMU sign-in required", route
    else:
        raise AssertionError("Protected route accessible: " + route)
version = json.loads(get("/api/catalog/version"))
assert version["audience"] == "public" and version["format"] == "sqlite"
import gzip

binary = get("/api/catalog/binary")
if binary[:2] == b"\x1f\x8b":
    binary = gzip.decompress(binary)
assert hashlib.sha256(binary).hexdigest() == version["hash"]
assert binary.startswith(b"SQLite format 3\0")
print(
    "PASS: live anonymous API, latest-term coverage, access restrictions and public SQLite hash"
)
