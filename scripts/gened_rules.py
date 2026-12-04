"""Candidate-course eligibility from Stellic academic rules, never student progress."""
import fnmatch

# CMU subject prefixes for the two school selectors present in these audits.
# Ambiguous intercollege subjects are not inferred from a course title.
SCHOOLS = {
    'College of Fine Arts': {'48', '51', '54', '57', '60', '62'},
    'Dietrich College of H&SS': {'36', '64', '65', '66', '67', '73', '76', '79', '80', '82', '84', '85', '88'},
}
SELECTORS = {'courses', 'code_patterns', 'code_ranges', 'departments', 'schools'}
IGNORED_SET = {'is_hidden', 'is_excluded', 'timeframe', 'exclude_all_equivalencies'}
COUNTS = {'anyxof', 'cancountungraded', 'minxunits', 'minxcourses', 'xwithgrades', 'dc',
          'programdependentanyxof', 'alwayshide', 'excludegpa', 'staticonly', 'mingrade', 'noncourse', 'range'}


def term(value):
    if not value:
        return None
    return (value['year'], {2: 0, 3: 1, 1: 2}[value['semester']])


def active(start, end, current):
    return (start is None or term(start) <= current) and (end is None or current <= term(end))


def between(code, start, end):
    def boundary(value):
        return value.replace('XX', code[:2])
    return boundary(start) <= code <= boundary(end)


def courseset(data, courses, current):
    unknown = {k for k, v in data.items() if v and k not in SELECTORS | IGNORED_SET}
    if unknown:
        raise ValueError('Unsupported course-set selectors: ' + ', '.join(sorted(unknown)))
    timeframe = data.get('timeframe') or {}
    start = {'year': timeframe['start_year'], 'semester': timeframe['start_term']} if timeframe.get('start_year') else None
    end = {'year': timeframe['end_year'], 'semester': timeframe['end_term']} if timeframe.get('end_year') else None
    if not active(start, end, current):
        return set()
    prefixes = {d['code'] for d in data.get('departments', [])}
    for school in data.get('schools', []):
        prefixes |= SCHOOLS[school['name']]
    explicit = set(data.get('courses', []))
    return {code for code in courses if code in explicit or code[:2] in prefixes
            or any(fnmatch.fnmatchcase(code, pattern.replace('*', '?')) for pattern in data.get('code_patterns', []))
            or any(between(code, a, b) for a, b in data.get('code_ranges', []))}


def selected_sets(sets, courses, current):
    included, excluded = set(), set()
    for data in sets:
        target = excluded if data.get('is_excluded') else included
        target.update(courseset(data, courses, current))
    return included - excluded


def eligible(node, courses, current):
    """Return candidates and restrictions that also apply to descendant categories."""
    choices = node.get('choices', [])
    candidates = set().union(*(eligible(child, courses, current)[0] for child in choices))
    excluded = set()
    each_min = 0
    direct = False
    for constraint in node.get('constraints', []):
        kind, data = constraint['type'], constraint.get('data', {})
        matched = set()
        if kind in ('course', 'coursesection'):
            code = data['course']['code']
            if active(data.get('start_usem'), data.get('end_usem'), current) and code in courses:
                matched.add(code)
            direct = True
        elif kind == 'xfromdepts':
            if data.get('choice') != 'dept_codes' or data.get('departments') or data.get('schools'):
                raise ValueError('Unsupported department selection')
            prefixes = {dept['code'] for dept in data.get('depts', [])}
            matched = {code for code in courses if code[:2] in prefixes} | (set(data.get('additional_courses', [])) & courses.keys())
            direct = True
        elif kind == 'coderange':
            if data.get('x', 0) > 0:
                matched = {code for code in courses if between(code, data['code_start'], data['code_end'])}
                matched |= set(data.get('additional_courses', [])) & courses.keys()
                direct = True
        elif kind == 'xfromcourseset':
            matched = selected_sets(data['conditional_course_sets'], courses, current)
            if data.get('inverse'):
                matched = courses.keys() - matched
            if data.get('x', 0) == 0:
                if data.get('is_atmost') or data.get('is_exact'):
                    excluded |= matched
                matched = set()
            else:
                direct = True
        elif kind == 'notcountcourseset':
            excluded |= courseset(data, courses, current)
        elif kind == 'notcountbeforeusem':
            if current < term(data['usem']):
                excluded |= set(data['courses'])
        elif kind == 'xfromallcourses':
            matched = set(courses)
            direct = True
        elif kind not in COUNTS:
            raise ValueError('Unsupported academic rule: ' + kind)
        if kind == 'minxunits' and data.get('is_each'):
            each_min = max(each_min, data['units'])
        candidates |= matched
    if each_min > 0:
        excluded |= {code for code, units in courses.items() if units < each_min}
    return candidates - excluded, excluded, direct
