from unittest import TestCase
from question_format import guided,rejection_code,GUIDE
from dynamic_questions import generate
class FormatTest(TestCase):
    def test_guidance_keeps_validator(self):
        calls=[]
        def provider(peer,prompt,timeout):
            calls.append(prompt)
            return dict(text='When is route C at risk of missing the next ferry?',model=peer)
        for fn in (provider,guided(provider)):
            self.assertEqual(generate('claude','A route changed',['departure timing'],fn)['error'],'question rejected')
        self.assertEqual(calls[0].split('\n')[1:],calls[1].split('\n')[1:])
        self.assertNotIn(GUIDE,calls[0])
        self.assertIn(GUIDE,calls[1])
        self.assertEqual(len(calls),2)
    def test_diagnostics(self):
        for phrase,label in [('What is missing if route C closes?','contains_label'),
                ('What if the closure begins at 13?','contains_digits'),('','empty'),
                ('How would a delay change arrival time?','valid')]:
            self.assertEqual(rejection_code(phrase),label)
