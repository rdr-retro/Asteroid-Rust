#!/usr/bin/env python3
"""Genera crates/vm/src/api37_generics.txt: modificadores y firma genérica de
las interfaces y clases genéricas públicas, leídos de un android.jar del SDK.
Uso: python3 -I tools/api_generics.py android.jar > crates/vm/src/api37_generics.txt
Línea: clase modificadores(hex) firma|-"""
import struct, sys, zipfile

def u2(d, p): return struct.unpack('>H', d[p:p+2])[0]
def u4(d, p): return struct.unpack('>I', d[p:p+4])[0]

rows = []
z = zipfile.ZipFile(sys.argv[1])
for n in z.namelist():
    if not n.endswith('.class'): continue
    d = z.read(n); cnt = u2(d, 8); p = 10; cp = {}; i = 1
    while i < cnt:
        t = d[p]
        if t == 1:
            l = u2(d, p+1); cp[i] = d[p+3:p+3+l].decode('utf8', 'replace'); p += 3+l
        elif t in (7, 8, 16, 19, 20): cp[i] = u2(d, p+1); p += 3
        elif t in (3, 4, 9, 10, 11, 12, 17, 18): p += 5
        elif t in (5, 6): p += 9; i += 1
        elif t == 15: p += 4
        i += 1
    flags, this = u2(d, p), cp[cp[u2(d, p+2)]]
    p += 8 + 2*u2(d, p+6)
    def attrs(p):
        for _ in range(u2(d, p)):
            yield cp[u2(d, p+2)], p+8
            p += 6 + u4(d, p+4)
    def skip(p):
        c = u2(d, p); p += 2
        for _ in range(c): p += 6 + u4(d, p+2)
        return p
    for _ in range(2):
        c = u2(d, p); p += 2
        for _ in range(c): p = skip(p+6)
    sig = '-'
    for name, at in attrs(p):
        if name == 'Signature': sig = cp[u2(d, at)]
        if name == 'InnerClasses':
            for k in range(u2(d, at)):
                e = at + 2 + 8*k
                if cp[cp[u2(d, e)]] == this: flags = u2(d, e+6)
    if flags & 0x200 or sig != '-': rows.append(f'{this} {flags & ~0x20:x} {sig}')
print('\n'.join(sorted(rows)))
