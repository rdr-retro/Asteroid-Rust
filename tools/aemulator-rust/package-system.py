#!/usr/bin/env python3
"""Empaqueta el sistema android2-rust para descargar desde GitHub.

Uso: package-system.py <corpus-dir> <version> <salida.zip>
Incluye apps basicas originales + fuentes/iconos del repo, con
manifest.json (version + sha256 por archivo). Fuera ES File
Explorer (propietario) y NotifyDemo (app de prueba).
"""
import hashlib, json, os, sys, zipfile

APPS = ["launcher2", "settings", "browser", "gallery", "contacts",
        "phone", "mms", "deskclock", "email", "camera", "music",
        "calculator2", "torch", "notpipe"]

def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def main():
    corpus, version, out = sys.argv[1], sys.argv[2], sys.argv[3]
    repo = os.path.join(os.path.dirname(__file__), "..", "..")
    files = []
    for app in APPS:
        p = os.path.join(corpus, app + ".apk")
        if os.path.exists(p):
            files.append((p, f"apps/{app}.apk"))
        else:
            print(f"aviso: falta {p}", file=sys.stderr)
    for root, _dirs, names in os.walk(os.path.join(repo, "crates/vm/assets")):
        for n in sorted(names):
            p = os.path.join(root, n)
            files.append((p, "assets/" + os.path.relpath(p, os.path.join(repo, "crates/vm/assets"))))
    manifest = {"name": "android2-rust-system", "version": version,
                "api": "2.2-2.3 (API 8-10)", "files": []}
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for path, arc in files:
            manifest["files"].append({"path": arc, "sha256": sha256(path),
                                      "size": os.path.getsize(path)})
            z.write(path, arc)
        z.writestr("manifest.json", json.dumps(manifest, indent=2))
    print(out, sha256(out), os.path.getsize(out))

if __name__ == "__main__":
    main()
