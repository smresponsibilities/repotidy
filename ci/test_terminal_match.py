import unittest
from terminal_match import contains_text


class TerminalMatchTests(unittest.TestCase):
    def test_real_failed_resize_transcript(self):
        text = '\x1b[2J\x1b[1;1HResize\x1b[1;8Hterminal.\x1b[1;18Hq:\x1b[1;21Hquit'
        self.assertTrue(contains_text(text, 'Resize terminal'))
        self.assertTrue(contains_text(text, 'Resize terminal. q: quit'))

    def test_redraw_and_plain_text(self):
        self.assertTrue(contains_text('READ\x1b[23;6HONLY', 'READ ONLY'))
        self.assertTrue(contains_text('not absence proof', 'not absence proof'))
        self.assertTrue(contains_text('search:\x1b[23;21Hz', 'search: z'))

    def test_stale_and_unrelated_text_refused(self):
        self.assertFalse(contains_text('Resize terminal\x1b[2J', 'Resize terminal', 15))
        self.assertFalse(contains_text('Resize\x1b[2Jterminal', 'Resize terminal'))
        self.assertFalse(contains_text('Resize different terminal', 'Resize terminal'))
        self.assertFalse(contains_text('Resize', 'Resize terminal'))
