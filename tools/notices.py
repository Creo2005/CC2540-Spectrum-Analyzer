"""Collect Cargo license declarations and shipped notices from the locked source tree."""
from pathlib import Path
import json, subprocess, sys, shutil
root=Path(__file__).resolve().parents[1]
def packages(*args):
    output=subprocess.check_output(['cargo','metadata','--format-version','1','--locked',*args],cwd=root/'host')
    return [p for p in json.loads(output)['packages'] if p['source'] is not None]

def inventory(rows):
    return ''.join(f"{p['name']} {p['version']} | {p['license'] or p['license_file']} | https://crates.io/crates/{p['name']}/{p['version']}\n" for p in rows)

if '--all' in sys.argv:
    rows=packages('--offline')
    assert all(p['license'] or p['license_file'] for p in rows)
    (root/'docs/cargo-licenses.txt').write_text(inventory(rows),encoding='utf8')
    print(len(rows),'third-party Cargo packages')
else:
    rows=packages('--filter-platform','x86_64-pc-windows-msvc')
    text=[inventory(rows)]
    for p in rows:
        folder=Path(p['manifest_path']).parent
        for f in sorted(folder.rglob('*')):
            if not f.is_file() or not (f.name.upper().startswith(('LICENSE','COPYING','NOTICE','UNLICENSE')) or (p['name']=='epaint_default_fonts' and f.suffix=='.txt')): continue
            if f.suffix.lower() not in ('','.md','.txt','.rst','.html','.apache','.mit'):continue
            text.append(f"---- {p['name']} {p['version']} / {f.relative_to(folder)} ----\n"+f.read_text(encoding='utf8',errors='replace'))
        if p['name']=='serialport':
            shutil.make_archive('reports/serialport-source','zip',folder)
    Path('reports/Rust-notices.txt').write_text('\n\n'.join(text),encoding='utf8')
    print(len(rows),'third-party packages in Windows graph')
