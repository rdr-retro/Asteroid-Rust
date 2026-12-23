#!/usr/bin/env python3
"""Posición de `pAllocator` en cada función de Vulkan, sacada de vk.xml.

uso: vk_alloc.py vk.xml > crates/vm/src/native/vk_alloc.txt
"""
import sys
import xml.etree.ElementTree as ET

at, alias = {}, {}
for c in ET.parse(sys.argv[1]).getroot().findall("commands/command"):
    if "alias" in c.attrib:
        alias[c.attrib["name"]] = c.attrib["alias"]
        continue
    # Las variantes solo de Vulkan SC repiten nombre con otros parámetros.
    if c.attrib.get("api") == "vulkansc":
        continue
    params = [p.findtext("name") for p in c.findall("param") if p.attrib.get("api") != "vulkansc"]
    if "pAllocator" in params:
        at[c.findtext("proto/name")] = params.index("pAllocator")
for name, real in alias.items():
    if real in at:
        at[name] = at[real]
for name in sorted(at):
    print(name, at[name])
