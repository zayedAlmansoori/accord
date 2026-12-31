"""Optional upfront question-format guidance, identical validator and one request."""
import re
from dynamic_questions import validated
GUIDE=(
 'Refer to alternatives descriptively as affected routes, earlier departures, or similar generic phrases appropriate to the task. '
 'Never quote identifiers, individual letters, figures, times, measurements, or thresholds. Use no digits. '
 'Do not use the words option, choice, recommend, select, prefer, choose, should, or must. '
 'Use one sentence of under twenty five words ending in a question mark. No special symbols or quotation marks.'
)
def rejection_code(text):
    # Classify shape only. This is not a replacement for the validator.
    if not isinstance(text,str) or not text.strip():return 'empty'
    text=text.strip()
    try:validated(text)
    except ValueError:
        if re.search('[0-9]',text):return 'contains_digits'
        if re.search(r'\b[BC]\b',text):return 'contains_label'
        if text.count('?')!=1 or not text.endswith('?'):return 'question_count_or_end'
        if len(text)>255 or len(text.split())>38:return 'length'
        if re.search(r"[^A-Za-z ,’'\-?]",text):return 'punctuation'
        return 'wording_or_structure'
    return 'valid'

def guided(call):
    def wrapped(peer,prompt,timeout):
        before,sep,after=prompt.partition('\n')
        return call(peer,before+GUIDE+sep+after,timeout)
    return wrapped
