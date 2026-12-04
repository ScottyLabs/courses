"""Build reviewed public GenEd mappings from collected, published academic audits."""
import datetime
import hashlib
import json
import pathlib
import re
from gened_rules import eligible


def college(name):
    if 'Qatar' in name or 'Doha' in name:
        return 'Qatar'
    if re.search(r'\bSHS\b|Science and Humanities Scholars', name):
        return 'SHS'
    for pattern, label in [
        (r'\bSCS\b', 'SCS'), (r'\bDC\b|Dietrich', 'Dietrich'),
        (r'\bMCS\b|Mellon College', 'MCS'), (r'\bCIT\b|Carnegie Institute', 'CIT'),
        (r'Tepper|Business Administration', 'Tepper'),
        (r'\b(BHA|BCA|BCSA|BSA|BESA)\b', 'BXA'),
        (r'Architecture|Drama|Design', 'CFA'),
    ]:
        if re.search(pattern, name):
            return label
    raise ValueError('Unrecognized GenEd college: ' + name)


def build(root, as_of):
    courses = {}
    for path in sorted(root.glob('*/courses_history/*/info.json')):
        row = json.loads(path.read_text())
        courses.setdefault(row['code'], max(float(row.get('units') or 0), float(row.get('max_units') or 0)))
    if not courses:
        raise ValueError('No course inventory for department/range expansion')
    current = (2000 + int(as_of[1:]), {'S': 0, 'M': 1, 'F': 2}[as_of[0]])
    categories = {}
    sources = {}
    skipped = []
    for path in sorted(root.glob('*/programs/*/*.json')):
        raw = path.read_bytes()
        row = json.loads(raw)
        name = row['program_name']
        if not re.search(r'general education|liberal arts.*breadth|university core requirements', name, re.I):
            continue
        if re.search(r'\bDELETE\b', name, re.I):
            skipped.append(name)
            continue
        sources[str(row['catalog_id'])] = hashlib.sha256(raw).hexdigest()
        group = college(name)
        def visit(node, parents, inherited):
            label = node.get('screen_name', '').strip()
            if not label:
                raise ValueError('Unnamed academic requirement')
            route = [*parents, label]
            candidates, excluded, direct = eligible(node, courses, current)
            candidates -= inherited
            # Leaf course alternatives are grouped under their named requirement.
            is_course = any(c['type'] in ('course', 'coursesection') for c in node.get('constraints', []))
            has_course_choices = any(any(c['type'] in ('course', 'coursesection') for c in child.get('constraints', [])) for child in node.get('choices', []))
            if candidates and not is_course and (direct or has_course_choices):
                title = ' / '.join(route[1:]) or label
                ident = f"stellic:{row['catalog_id']}:" + hashlib.sha256(title.encode()).hexdigest()[:12]
                entry = {'id': ident, 'college': group, 'curriculum': name, 'category': title,
                         'courses': sorted(candidates), 'program_id': row['catalog_id'], 'audit_id': row['audit_id']}
                if ident in categories:
                    entry['courses'] = sorted(set(entry['courses']) | set(categories[ident]['courses']))
                categories[ident] = entry
            for child in node.get('choices', []):
                visit(child, route, inherited | excluded)
        visit(row['tree'], [], set())
    if not categories:
        raise ValueError('No published GenEd mappings found')
    course_sets = {}
    for category in categories.values():
        codes = category.pop('courses')
        key = hashlib.sha256(','.join(codes).encode()).hexdigest()
        course_sets[key] = codes
        category['course_set'] = key
    return {
        'course_sets': course_sets,
        'source_url': 'https://academicaudit.andrew.cmu.edu/app/programs',
        'retrieved_at': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'source_sha256': hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest(),
        'eligibility_term': as_of,
        'coverage': 'Published college and degree-specific GenEd collections; candidate courses, not completion decisions',
        'programs': len(sources), 'excluded_deleted_programs': skipped,
        'categories': sorted(categories.values(), key=lambda item: (item['college'], item['curriculum'], item['category'])),
    }
