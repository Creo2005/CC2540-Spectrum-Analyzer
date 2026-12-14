"""Combined 4.0.2 hardware checks. Only issue RF commands after validating GET_INFO."""
import sys
from binascii import crc_hqx
from struct import pack, unpack, unpack_from
from time import monotonic
import serial

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def frame(port):
    h = port.read(8)
    require(len(h) == 8 and h[:3] == b'\xaa\x55\x01', 'timeout or header ' + h.hex())
    kind, seq, size = unpack('<BHH', h[3:])
    require(size <= 512, 'oversize')
    data = port.read(size + 2)
    require(len(data) == size + 2 and data[-2:] == pack('<H', crc_hqx(h[2:] + data[:-2], 65535)), 'CRC or short read')
    return kind, seq, data[:-2]

def run(port):
    seq = 0
    def cmd(kind, reply=0xf0):
        nonlocal seq
        seq += 1
        b = pack('<BBHH', 1, kind, seq, 0)
        port.write(b'\xaa\x55' + b + pack('<H', crc_hqx(b, 65535)))
        deadline = monotonic() + 3
        while monotonic() < deadline:
            k, s, p = frame(port)
            if k in (0x90, 0x91):
                continue
            require((k,s) == (reply,seq), f'cmd {kind:x} got {k:x} {s} {p.hex()}')
            if reply in (0xf0, 0xf1):
                require(p == bytes([kind, 3 if reply == 0xf1 else 0]), 'ACK/BUSY')
            return p
        raise TimeoutError(kind)
    info = cmd(1, 0x81)
    print('INFO', info.hex(), flush=True)
    require(info == bytes.fromhex('0104000240256209b009022800020700'), 'requires Combined 4.0.2')
    require(cmd(2, 0x82)[3] == 0, 'expected idle')
    for seconds in (30, 2):
        cmd(3)
        cmd(0x10, 0xf1)
        cmd(6)
        last = None
        for _ in range(5):
            k, s, p = frame(port)
            count, us, dropped, start, step, n = unpack_from('<IIIHBB', p)
            require((k,len(p),s,start,step,n) == (0x90,216,count & 65535,2402,2,40), 'spectrum metadata')
            require(last is None or count == last + 1, 'sweep gap')
            last = count
            print('sweep',count,us,dropped,'RSSI avg',unpack('<40b',p[56:96])[::19])
            require(not any(p[176:]) and 128 not in p[56:96] and us >= 88000, 'RF sample/time')
        cmd(4)
        require(cmd(2, 0x82)[3] == 0, 'spectrum stop')
        cmd(0x10)
        cmd(3, 0xf1)
        end = monotonic() + seconds
        counts = [0]*3
        last = None
        while monotonic() < end:
            k, s, p = frame(port)
            ident, dropped, ch = unpack_from('<IIB',p)
            require(k == 0x91 and 37 <= ch <= 39 and len(p) == 14+p[13] and p[13] == (p[15]&63)+5, 'BLE metadata')
            require(not dropped and s == ident & 65535 and (last is None or ident == last+1), 'BLE loss')
            counts[ch-37] += 1
            last = ident
        stats = unpack('<15I',cmd(0x14,0x94))
        isr = unpack('<8I',cmd(0x13,0x93))
        status = cmd(0x12,0x92)
        details = unpack('<10IB', cmd(0x15,0x95))
        print(dict(zip('dma_busy ring_full empty_first empty_second rf_irq dma_abort stop_discard recovery guarded short rferr_bits'.split(), details)), flush=True)
        cmd(0x11)
        print('BLE', seconds, counts, stats, isr, status.hex(), flush=True)
        require(not any(isr[2:5]) and not any(details[:8]) and not details[-1], 'RF/DMA loss or recovery')
        require(all(counts) and not stats[-1] and not isr[4] and not any(status[24:28]), 'BLE diagnostics')
        require(cmd(0x12,0x92)[3] == 0, 'BLE stop')

if __name__ == '__main__':
    with serial.Serial(sys.argv[1],115200,timeout=2,write_timeout=2) as port:
        run(port)
    print('PASS')
