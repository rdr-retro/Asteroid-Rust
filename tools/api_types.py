#!/usr/bin/env python3
"""Genera crates/vm/src/api37_types.txt: superclase, interfaces y orden de
constantes enum de las clases públicas, leídos de un android.jar del SDK.
Uso: python3 -I tools/api_types.py android.jar > crates/vm/src/api37_types.txt
Línea: clase superclase|- [interfaz...] [=CONST1,CONST2]"""
import struct, sys, zipfile

def u2(d, p): return struct.unpack('>H', d[p:p+2])[0]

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
    name = lambda k: cp[cp[k]]
    this, sup, ni = u2(d, p+2), u2(d, p+4), u2(d, p+6); p += 8
    ifs = [name(u2(d, p+2*k)) for k in range(ni)]; p += 2*ni
    enums = []; nf = u2(d, p); p += 2
    for _ in range(nf):
        acc, nm, na = u2(d, p), u2(d, p+2), u2(d, p+6); p += 8
        if acc & 0x4000: enums.append(cp[nm])
        for _ in range(na): p += 6 + struct.unpack('>I', d[p+2:p+6])[0]
    s = name(sup) if sup else '-'
    rows.append(' '.join([name(this), '-' if s == 'java/lang/Object' else s] + ifs + (['=' + ','.join(enums)] if enums else [])))
print('\n'.join(sorted(rows)))
