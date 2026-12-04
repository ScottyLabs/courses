"""Source-parser regressions: negative lists must never become approved mappings."""
import unittest
from import_geneds import extract


class GenEdImportTest(unittest.TestCase):
    def source(self):
        writing = '<h5>A. First Year Writing Requirement</h5><table class="sc_courselist">76-101</table>'
        lab = '<h5>Laboratory Requirement</h5><table class="sc_courselist">03-124</table>'
        categories = ''.join(f'<table class="sc_courselist">Category {key}: Approved <a>85-110</a></table>' for key in ('1', '1A', '2', '3'))
        return writing + lab + '<h5>B. Breadth Requirement</h5>' + categories

    def test_course_lists_exclude_deletions_and_preserve_overlapping_categories(self):
        source = self.source() + '<h5>Deletions</h5><table class="sc_courselist">15-112</table>'
        result = extract(source)
        self.assertEqual(len(result), 6)
        self.assertEqual(result[0]['courses'], ['76-101'])
        self.assertEqual(result[2]['courses'], ['85-110'])
        self.assertTrue(all('15-112' not in category['courses'] for category in result))

    def test_missing_or_duplicate_categories_fail_instead_of_publishing_partial_data(self):
        with self.assertRaises(ValueError):
            extract(self.source().replace('Category 1A:', 'Unknown:'))
        with self.assertRaises(ValueError):
            extract(self.source() + '<table class="sc_courselist">Category 1: 85-110</table>')


if __name__ == '__main__':
    unittest.main()
