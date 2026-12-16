#!/usr/bin/env python3
"""Score boundaries by source block and word offset, not just page count."""
import json
import pathlib
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile

W = '{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'


def validate_package(path):
    """Use independent ZIP/XML parsers, including CRC and part-name checks."""
    with zipfile.ZipFile(path) as package:
        assert package.testzip() is None
        names = set(package.namelist())
        content_types = ET.fromstring(package.read('[Content_Types].xml'))
        overrides = {element.get('PartName')[1:] for element in content_types
                     if element.get('PartName')}
        assert overrides <= names, overrides - names
        for name in names:
            if name.endswith('.odttf'):
                continue
            xml = ET.fromstring(package.read(name))
            if xml.tag in (W + 'hdr', W + 'ftr'):
                assert name in overrides, name
            for node in xml.iter():
                assert node.tag not in {W + tag for tag in (
                    'ins', 'del', 'trackRevisions', 'commentRangeStart', 'commentReference',
                    'instrText', 'fldChar', 'pageBreakBefore', 'lastRenderedPageBreak',
                )}, (name, node.tag)
                if node.tag == W + 'br':
                    assert node.get(W + 'type') != 'page', name
                if node.tag == W + 'fldSimple':
                    assert node.get(W + 'instr').strip() in ('PAGE', 'NUMPAGES')


def tokens(text):
    text = text.replace('ﬁ', 'fi').replace('ﬂ', 'fl').replace('\u00ad', '')
    return re.findall(r'[^\W_]+', text.casefold())


def page_tokens(pdf):
    text = subprocess.check_output(['pdftotext', str(pdf), '-'], text=True)
    assert text.endswith('\f'), pdf
    return [tokens(page) for page in text[:-1].split('\f')]


def locate_pages(pdf, stream, positions):
    """Match the page prefix in the source; search forward for repeated prose."""
    start = 0
    for page in page_tokens(pdf):
        found = None
        for length in (12, 8, 5, 3):
            if len(page) < length:
                continue
            prefix = page[:length]
            found = next((i for i in range(start, len(stream) - length + 1)
                          if stream[i:i + length] == prefix), None)
            if found is not None:
                break
        if found is None:
            yield None
        else:
            start = found + 1
            yield positions[found]


def compare(directory):
    validate_package(directory / 'export.docx')
    doc = json.loads((directory / 'report.omakase').read_text())
    markers = dict(line.split('\t')[:2] for line in
                   (directory / 'numbers.tsv').read_text().splitlines() if '\t' in line)
    stream, positions = [], []
    for block in doc['blocks']:
        if block['type'] == 'paragraph':
            text = markers.get(block['id'], '') + ' ' + block['text']
        else:
            text = ' '.join(p['text'] for row in block['rows'] for cell in row if cell
                            for p in cell['paragraphs'])
        words = tokens(text)
        stream.extend(words)
        positions.extend((block['id'], i) for i in range(len(words)))
    truth, export = (list(locate_pages(directory / name, stream, positions))
                     for name in ('print.pdf', 'export.pdf'))
    # Missing, unidentified and extra page starts are all counted as misses.
    total = max(len(truth), len(export)) - 1
    matched = sum(a is not None and a == b for a, b in zip(truth[1:], export[1:]))
    print(f'{directory.name:10s} {len(truth):2d}/{len(export):2d} pages  {matched}/{total} boundaries', flush=True)
    for i in range(1, total + 1):
        a = truth[i] if i < len(truth) else 'no page'
        b = export[i] if i < len(export) else 'no page'
        if a is None or a != b:
            print(f'  Page {i+1}: print {a}, DOCX {b}')
    return matched, total


def main():
    root = pathlib.Path(sys.argv[1])
    results = [compare(root / name) for name in sys.argv[2:]]
    matched, total = map(sum, zip(*results))
    print(f'Total: {matched}/{total} boundaries')


if __name__ == '__main__':
    main()
