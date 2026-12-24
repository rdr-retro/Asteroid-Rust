#!/usr/bin/env python3
"""Regenera crates/vm/src/api37_ids.txt: identificadores públicos de recursos.
Uso: api_ids.py <SDK>/platforms/android-37.0/data/res/values/public-final.xml"""
import re, sys
rows = {}; group = None
for tag in re.findall(r'<(?!!)[^>]*>', open(sys.argv[1]).read()):
    a = dict(re.findall(r'([\w-]+)="([^"]*)"', tag))
    if 'first-id' in a: group = [a['type'], int(a['first-id'], 16)]
    elif tag.startswith('</'): group = None
    elif tag.startswith('<public ') and 'id' in a and 'type' in a: rows[int(a['id'], 16)] = (a['type'], a['name'])
    elif tag.startswith('<public ') and group:
        rows[group[1]] = (group[0], a['name']); group[1] += 1
out = []; last = None
for i in sorted(rows):
    ty, name = rows[i]
    head = f"@{i >> 16:x} {ty}"
    if head != last: out.append(head); last = head
    out.append(f"{i & 0xffff:x} {name}")
print("\n".join(out))
