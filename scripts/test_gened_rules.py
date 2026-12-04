"""Real published-rule and candidate-eligibility regressions."""
import json
import pathlib
import unittest
from gened_rules import eligible, courseset

FIXTURE = json.loads((pathlib.Path(__file__).parent / 'fixtures/gened-rules.json').read_text())


class RuleTests(unittest.TestCase):
    def test_current_dietrich_lists_honor_start_and_end_terms(self):
        courses = dict.fromkeys(['85-130', '79-149', '79-261', '79-145'], 9)
        current = (2027, 0)
        contextual = eligible(FIXTURE['nodes']['Contextual Thinking'], courses, current)[0]
        self.assertIn('85-130', contextual)
        self.assertNotIn('79-149', contextual)
        self.assertNotIn('79-261', contextual)
        inquiry = eligible(FIXTURE['nodes']['Intercultural and Global Inquiry'], courses, current)[0]
        justice = eligible(FIXTURE['nodes']['Perspectives on Justice and Injustice'], courses, current)[0]
        self.assertNotIn('79-145', inquiry)
        self.assertIn('79-145', justice)

    def test_zero_maximum_is_an_exclusion_not_an_approved_course_list(self):
        node = {'constraints': [
            {'type': 'xfromallcourses', 'data': {'x': 1}},
            {'type': 'xfromcourseset', 'data': {'x': 0, 'is_atmost': True, 'inverse': False,
                'conditional_course_sets': [{'code_patterns': ['69-***', '98-***']}]}},
            {'type': 'minxunits', 'data': {'is_each': True, 'units': 6}},
        ]}
        result = eligible(node, {'69-101': 9, '98-010': 9, '76-101': 9, '76-106': 4.5}, (2027, 0))[0]
        self.assertEqual(result, {'76-101'})

    def test_department_additions_and_explicit_exclusions(self):
        node = {'constraints': [
            {'type': 'xfromdepts', 'data': {'choice': 'dept_codes', 'depts': [{'code': '80'}], 'additional_courses': ['70-311']}},
            {'type': 'notcountcourseset', 'data': {'courses': ['80-110']}},
        ]}
        result = eligible(node, dict.fromkeys(['80-110', '80-130', '70-311', '15-112'], 9), (2027, 0))[0]
        self.assertEqual(result, {'80-130', '70-311'})

    def test_unknown_selectors_and_rule_types_fail_instead_of_guessing(self):
        with self.assertRaises(ValueError):
            courseset({'attributes': ['experimental selector']}, {'15-112': 12}, (2027, 0))
        with self.assertRaises(ValueError):
            eligible({'constraints': [{'type': 'new-stellic-rule', 'data': {}}]}, {}, (2027, 0))


if __name__ == '__main__':
    unittest.main()
