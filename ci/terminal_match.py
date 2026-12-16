"""Match literal terminal text with Ratatui's cursor-positioned spaces."""
import re


def contains_text(transcript, token, start=0):
    gap = r'(?: |\x1b\[[0-9]{1,3};[0-9]{1,3}H)'
    pattern = gap.join(re.escape(word) for word in token.split(' '))
    return re.compile(pattern).search(transcript, pos=start) is not None
