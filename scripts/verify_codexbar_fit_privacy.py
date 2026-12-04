"""Check only this task's sanitized fixtures and acceptance outputs, never user data."""
from pathlib import Path
import json

root = Path(__file__).resolve().parents[1]
out = root / 'artifacts/codexbar-fit'
files = [out / 'pixels/synthetic-providers.json', out / 'pixels/synthetic-codexbar.json']
for folder in ['chrome-pet-fit', 'chrome-usage']:
    files.extend((out / folder).glob('*.json'))
    files.extend((out / folder).glob('*.log'))
# These values appear only in synthetic parser inputs in test source. They must
# never survive normalization into a fixture, API/export receipt, or engine log.
for file in files:
    data = file.read_bytes()
    for forbidden in [b'FICTIONAL-ACCOUNT', b'SCENE-FICTIONAL', b'PRIVATE-ID',
                      b'PRIVATE-LABEL', b'PRIVATE-TEXT', b'PRIVATE-ERROR',
                      b'fictional@example.invalid', b'accountId', b'accountID',
                      b'accountEmail', b'displayName']:
        assert forbidden not in data, (file.relative_to(root), 'Synthetic identity or raw metadata escaped')
providers = json.loads((out / 'pixels/synthetic-codexbar.json').read_text())
assert providers and all(p['source'] == 'codexbar' and len(p['windows']) <= 8 for p in providers)
for p in providers:
    for w in p['windows']:
        assert 0 <= w['used_percent'] <= 100 and w['remaining_percent'] == 100 - w['used_percent']
result = {'passed': True, 'scope': 'sanitized fixtures and isolated acceptance JSON/log outputs',
          'files_checked': [str(f.relative_to(root)) for f in sorted(files)],
          'synthetic_identity_or_raw_account_metadata_found': False,
          'normalized_source_and_percentage_complements_checked': True,
          'real_accounts_accessed': False}
(out / 'privacy.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(f'Privacy scan passed: {len(files)} sanitized fixture/receipt/log files.')
