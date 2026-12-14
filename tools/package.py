"""Package only the current run's downloaded artifacts. No working-tree binaries."""
import hashlib, os, re, sys
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

def version(tag):
    header=Path('firmware/combined_mode.h').read_text()
    numbers=[re.search(r'^#define COMBINED_FW_'+s+r' (\d+)U$',header,re.M)[1] for s in ('MAJOR','MINOR','PATCH')]
    if tag!='v'+'.'.join(numbers):raise SystemExit('Tag does not match firmware/combined_mode.h')
    return tag
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def package(tag):
    out=Path('out')
    out.mkdir(exist_ok=False)
    reports=Path('incoming/reports/reports')
    binaries=Path('incoming/binaries')
    exe=binaries/'host/target/release/cc2540-gui.exe'
    hexfile=binaries/'build/combined402/combined402.hex'
    if exe.read_bytes()[:2]!=b'MZ' or not hexfile.read_bytes().startswith(b':'):raise SystemExit('Bad artifact')
    fw=out/f'CC2540-Firmware-{tag}.hex'
    fw.write_bytes(hexfile.read_bytes())
    notices=[Path('host/assets/Nordic-LICENSE.txt'),Path('host/assets/SOURCES.txt'),reports/'Rust-notices.txt',reports/'serialport-source.zip']
    for kind in ('GUI','Complete'):
        with ZipFile(out/f'CC2540-{kind}-{tag}-Windows-x64.zip','x',compression=ZIP_DEFLATED) as z:
            z.write(exe,exe.name)
            for p in notices:z.write(p,p.name)
            for p in ['docs/BSL-1.0.txt','docs/Pololu-LICENSE.txt','docs/licenses.md','docs/cargo-licenses.txt']:z.write(p)
            if kind=='Complete':
                z.write(fw,fw.name)
                for p in [Path('README.md'),Path('README.uk.md'),Path('CHANGELOG.md'),*Path('docs').rglob('*')]:
                    if p.is_file() and p.as_posix() not in z.namelist():z.write(p)
        with ZipFile(out/f'CC2540-{kind}-{tag}-Windows-x64.zip') as z:
            if z.testzip() or z.read(exe.name)!=exe.read_bytes():raise SystemExit('ZIP validation failed')
    report=[f"CC2540 {tag} | {os.environ['GITHUB_SHA']} | GitHub Actions run {os.environ['GITHUB_RUN_ID']}",
            'Windows x64 / SDCC 4.6.0 / Rust 1.100.1 MSVC','Software tests only. See docs/validation.md for previous hardware results.',
            'GUI SHA256 '+digest(exe),'Firmware SHA256 '+digest(fw)]
    for name in ('sdcc','memory','rust','simulation'):
        report.append((reports/(name+'.txt')).read_text(encoding='utf-8-sig'))
    (out/'Build-report.txt').write_text('\n'.join(report),encoding='utf8')
    checks=''.join(f'{digest(p)}  {p.name}\n' for p in sorted(out.iterdir()))
    (out/'SHA256SUMS.txt').write_text(checks,encoding='ascii')
if __name__=='__main__':
    tag=version(sys.argv[1])
    if '--check' not in sys.argv:package(tag)
