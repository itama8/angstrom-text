#!/usr/bin/env python3
"""Check the packaged command against a throwaway home, then restart it."""
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.error import URLError
from urllib.request import urlopen, Request

binary = Path(sys.argv[1]).resolve()

with tempfile.TemporaryDirectory(prefix='angstrom-native-') as home:
    env = {**os.environ, 'HOME': home, 'USERPROFILE': home}
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = str(sock.getsockname()[1])
    root = f'http://127.0.0.1:{port}'

    def api(path, data=None):
        request = Request(root + '/api/workspace' + path, data=json.dumps(data).encode() if data is not None else None,
                          headers={'Content-Type': 'application/json'}, method='PUT' if data is not None else 'GET')
        with urlopen(request, timeout=2) as response:
            return json.load(response)

    for first in (True, False):
        server = subprocess.Popen([str(binary), 'launch', '--port', port, '--no-open'], env=env)
        try:
            for attempt in range(80):
                if server.poll() is not None:
                    raise RuntimeError(f'Launch exited with {server.returncode}')
                try:
                    catalog = api('')
                    break
                except URLError:
                    time.sleep(.05)
            else:
                raise RuntimeError('Native launch did not respond')
            assert catalog['documents'] == [{'id': 'starter', 'title': 'Rainwater Harvesting Retrofit'}]
            record = api('/doc/starter')
            assert record['data']['templateId'] == 'proposal'
            if first:
                assert record['revision'] == 1
                assert any(block.get('page') == 'Landscape' for block in record['data']['blocks'])
                record['data']['blocks'][0]['text'] = 'Persist my native edit'
                record['workspace'] = catalog['workspace']
                assert api('/doc/starter', record)['revision'] == 2
            else:
                assert record['revision'] == 2
                assert record['data']['blocks'][0]['text'] == 'Persist my native edit'
            with urlopen(root + '/pkg/angstrom_wasm_bg.wasm', timeout=2) as wasm:
                assert wasm.read(4) == b'\0asm'
        finally:
            server.terminate()
            server.wait(timeout=5)
    assert (Path(home) / 'Angstrom Text' / 'documents' / 'starter.angst').is_file()
print('Native launch seeded a real workspace and preserved an edit across restart.')
