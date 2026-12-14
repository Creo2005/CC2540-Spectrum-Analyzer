"""Validate an SDCC memory map, linked HEX and local Markdown links."""
from pathlib import Path
import re, sys
root = Path(__file__).resolve().parents[1]
def require(value, message):
    if not value:
        raise SystemExit(message)

def memory(folder):
    p = folder / 'combined402'
    mem = p.with_suffix('.mem').read_text()
    limits = []
    for label in ['PAGED EXT. RAM', 'EXTERNAL RAM', 'ROM/EPROM/FLASH']:
        match = re.search(re.escape(label)+r'\s+(0x\w+)\s+(0x\w+)\s+(\d+)\s+(\d+)', mem)
        require(match, label)
        start, end, size, limit = [int(x,0) for x in match.groups()]
        require(size == end-start+1 and size<=limit, label+' exceeded')
        limits.append((start,end))
        print(label, size, '/', limit)
    require(limits[0][0]==0 and limits[0][1]<256 and limits[0][1]<limits[1][0] and limits[1][1]<8192 and limits[2][1]<32768,'memory range')
    stack = re.search(r'Stack starts at: (0x\w+).*?with (\d+) bytes',mem)
    require(stack,'stack report missing')
    base, available = int(stack[1],16), int(stack[2])
    rows = re.findall(r'^0x[\da-fA-F]+:\|([^\n]+)',mem,re.M)
    cells = ''.join(rows).replace('|','')
    require(len(cells)==256 and base+available==256 and available>=128 and cells[base:]=='S'*available,'stack budget')
    require(not any(c.islower() or c=='Q' for c in cells[128:]), 'DATA above 0x7f')
    print('DATA incl. overlay',sum(c.islower() or c=='Q' for c in cells),'IDATA',cells.count('I'),'stack capacity',available,'(not runtime usage)')
    def load(suffix):
        data={}
        lines=p.with_suffix(suffix).read_text().splitlines()
        require(lines[-1]==':00000001FF','EOF')
        for line in lines[:-1]:
            row=bytes.fromhex(line[1:])
            require(line.startswith(':') and len(row)==row[0]+5 and sum(row)%256==0 and row[3]==0,'invalid HEX record')
            for i,x in enumerate(row[4:-1],int.from_bytes(row[1:3],'big')):
                require(i not in data and i<=limits[2][1],'address collision')
                data[i]=x
        return data
    data=load('.hex')
    require(data==load('.ihx') and all(data.get(i)==2 for i in (0,3,67,99,131,139)),'image or interrupt vectors')
    print('Intel HEX verified',len(data),'bytes')

def links():
    count=0
    for f in [*root.glob('README*.md'),*root.glob('CHANGELOG.md'),*root.glob('docs/*.md')]:
        for url in re.findall(r'\]\(([^)]+)\)', f.read_text(encoding='utf-8-sig')):
            if '://' in url or url.startswith('#'):continue
            p=(f.parent/url.split('#')[0]).resolve()
            require(p.is_relative_to(root) and p.is_file(),f'{f}: broken link {url}')
            count+=1
    print('Relative links checked',count)
if __name__=='__main__':
    memory(root/'build/combined402')
    links()
