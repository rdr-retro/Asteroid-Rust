#!/usr/bin/env python3
"""Build NotifyDemo.apk: minimal test app that posts notifications
like any Android 2 app (Notification + setLatestEventInfo +
NotificationManager.notify). It is a test app, not a corpus app.

Needs a JDK (java) and smali.jar to assemble the .smali source;
the binary AndroidManifest.xml is encoded here (no aapt needed).
Usage: build.py <java> <smali.jar> <out.apk>
"""
import struct
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
NS = "http://schemas.android.com/apk/res/android"


def string_pool(strings):
    offsets = []
    data = b""
    for s in strings:
        offsets.append(len(data))
        utf16_len = len(s.encode("utf-16-le")) // 2
        utf8 = s.encode("utf-8")
        def enc_len(n):
            return bytes([n]) if n < 0x80 else bytes([0x80 | (n >> 8), n & 0xFF])
        data += enc_len(utf16_len) + enc_len(len(utf8)) + utf8 + b"\x00"
    while len(data) % 4:
        data += b"\x00"
    header_size = 28
    strings_start = header_size + 4 * len(strings)
    size = strings_start + len(data)
    out = struct.pack("<HHI", 0x0001, header_size, size)
    out += struct.pack("<IIIII", len(strings), 0, 1 << 8, strings_start, 0)
    for off in offsets:
        out += struct.pack("<I", off)
    return out + data


def axml():
    strings = []
    def idx(s):
        if s not in strings:
            strings.append(s)
        return strings.index(s)

    # (name, [(attr, value, type)], [children]); type: str|int
    tree = (
        "manifest",
        [("package", "es.raul.notifydemo", "str"),
         ("versionCode", 1, "int"),
         ("versionName", "1.0", "str")],
        [
            ("uses-sdk", [("minSdkVersion", 5, "int"),
                          ("targetSdkVersion", 10, "int")], []),
            ("application", [("label", "NotifyDemo", "str")], [
                ("activity", [("name", ".NotifyDemoActivity", "str"),
                              ("label", "NotifyDemo", "str")], [
                    ("intent-filter", [], [
                        ("action", [("name", "android.intent.action.MAIN", "str")], []),
                        ("category", [("name", "android.intent.category.LAUNCHER", "str")], []),
                    ]),
                ]),
            ]),
        ],
    )

    def collect(node):
        idx(node[0])
        for name, value, _ in node[1]:
            idx(name)
            if isinstance(value, str):
                idx(value)
        for child in node[2]:
            collect(child)
    idx(NS)
    collect(tree)
    pool = string_pool(strings)

    def start(node):
        name, attrs, _ = node
        out = struct.pack("<HHI", 0x0102, 16, 36 + 20 * len(attrs))
        out += struct.pack("<II", 0, 0xFFFFFFFF)          # line, comment
        out += struct.pack("<II", 0xFFFFFFFF, idx(name))  # ns, name
        out += struct.pack("<HHHHHH", 20, 20, len(attrs), 0, 0, 0)
        for attr, value, kind in attrs:
            raw = idx(value) if kind == "str" else 0xFFFFFFFF
            data_type = 0x03 if kind == "str" else 0x10
            data = idx(value) if kind == "str" else value
            out += struct.pack("<IIIHBBI", idx(NS), idx(attr), raw, 8, 0, data_type, data)
        return out

    def end(node):
        out = struct.pack("<HHI", 0x0103, 16, 24)
        out += struct.pack("<II", 0, 0xFFFFFFFF)
        out += struct.pack("<II", 0xFFFFFFFF, idx(node[0]))
        return out

    def emit(node):
        out = start(node)
        for child in node[2]:
            out += emit(child)
        return out + end(node)

    body = pool + emit(tree)
    return struct.pack("<HHI", 0x0003, 8, 8 + len(body)) + body


def main():
    java, smali_jar, out_apk = sys.argv[1], sys.argv[2], sys.argv[3]
    with tempfile.TemporaryDirectory() as tmp:
        dex = Path(tmp) / "classes.dex"
        subprocess.run(
            [java, "-jar", smali_jar, "assemble",
             str(HERE / "NotifyDemoActivity.smali"), "-o", str(dex)],
            check=True,
        )
        with zipfile.ZipFile(out_apk, "w", zipfile.ZIP_DEFLATED) as apk:
            apk.writestr("AndroidManifest.xml", axml())
            apk.write(dex, "classes.dex")
    print(f"built {out_apk}")


if __name__ == "__main__":
    main()
