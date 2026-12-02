"""API v1 minimal client; explicitly configured local port and private token file."""
import json
import os
from pathlib import Path
import urllib.request

port = int(os.environ['TROFEO_EXTERNAL_PORT'])
assert 1 <= port <= 65535
credential = Path(os.environ['TROFEO_TOKEN_FILE'])
assert credential.stat().st_mode & 0o077 == 0, 'Use chmod 600 for the credential file'
token = credential.read_text().strip()
payload = json.dumps({'values': {'message': {'type': 'string', 'value': '原创星港模拟：Python 已就绪', 'ttl_ms': 30000}}}).encode()
request = urllib.request.Request(f'http://127.0.0.1:{port}/api/v1/external/values', data=payload, method='PUT', headers={'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
with opener.open(request, timeout=5) as response:
    print(response.read().decode())
