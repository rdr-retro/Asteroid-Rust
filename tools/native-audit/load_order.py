#!/usr/bin/env python3
"""Comprueba DT_NEEDED y el orden de carga de cada biblioteca nativa de una app."""

import argparse
import re
import sys
import zipfile
import zlib
from collections import defaultdict
from pathlib import Path
from typing import NamedTuple

import audit


def system_libraries(src):
    """Usa la lista del árbol auditado, sin confundirla con HLE_LIBRARIES."""
    text = (src / "jni.rs").read_text(encoding="utf-8")
    text = re.sub(r"//[^\n]*|/\*.*?\*/", "", text, flags=re.S)
    array = re.search(r"\bconst\s+SYSTEM_LIBRARIES\s*:[^=]*=\s*&\[(.*?)\]\s*;", text, re.S)
    if not array:
        raise ValueError("No se encontró SYSTEM_LIBRARIES en jni.rs")
    names = set(re.findall(r'"([^"]+)"', array[1]))
    if not names:
        raise ValueError("SYSTEM_LIBRARIES sin nombres literales en jni.rs")
    return {"lib" + name + ".so" for name in names}


def collect(paths, abi):
    """Los APK divididos comparten el espacio de nombres de una aplicación."""
    files = {}
    for path in paths:
        for lib in audit.libraries(path, abi):
            if lib.name in files:
                raise ValueError(f"{lib.name} aparece en varias entradas para {abi}")
            files[lib.name] = lib
    if not files:
        raise ValueError(f"No hay bibliotecas .so para {abi} en las entradas")
    return files


class Plan(NamedTuple):
    order: list
    missing: dict
    cycles: list


def trace(root, files, system):
    """Postorden de native_load desde un registro vacío, sin ejecutar código nativo."""
    order, missing, cycles = [], {}, []
    active, done = set(), set()
    # La pila explícita permite analizar cadenas más largas que la pila de Python.
    stack = []

    def enter(name):
        active.add(name)
        stack.append((name, iter(files[name].needed)))

    enter(root)
    while stack:
        current, deps = stack[-1]
        dep = next(deps, None)
        if dep is None:
            stack.pop()
            active.remove(current)
            done.add(current)
            order.append(current)
        elif dep in system or dep in done:
            continue
        elif dep not in files:
            if dep not in missing:
                missing[dep] = [name for name, _ in stack] + [dep]
        elif dep in active:
            path = [name for name, _ in stack]
            cycles.append(path[path.index(dep):] + [dep])
        else:
            enter(dep)
    return Plan(order, missing, cycles)


def chain(path):
    return " → ".join(map(audit.md, path))


def report(files, abi, system, shims):
    md = audit.md
    exporters = defaultdict(set)
    for name, lib in files.items():
        if name not in system:
            for symbol in lib.exports:
                exporters[symbol].add(name)

    summary, details = [], []
    impacted = defaultdict(set)
    for name, lib in sorted(files.items()):
        if name in system:
            summary.append(f"| {md(name)} | Sistema | — | — | — |")
            continue
        order, missing, cycles = trace(name, files, system)
        for dep in missing:
            impacted[dep].add(name)

        # Cuando se reubica la raíz solo se han registrado las dependencias.
        # Si la carga ya está bloqueada, esta comprobación es condicional.
        local = set(order[:-1])
        external = []
        for imp in sorted(lib.imports):
            if imp.name in shims:
                continue
            candidates = exporters.get(imp.name, set()) - {name}
            if candidates and candidates.isdisjoint(local):
                external.append((imp, sorted(candidates)))

        summary.append(f"| {md(name)} | {len(local)} | {len(missing)} | {len(cycles)} | {len(external)} |")
        details.extend(["", f"## {md(name)}", ""])
        if not missing and not cycles:
            details.append("Orden previsto de registro · " + chain(order))
        else:
            for path in missing.values():
                details.append("- **FALTA** · " + chain(path))
            for cycle in cycles:
                details.append("- **CICLO** · " + chain(cycle))

        if external:
            details.extend(["", "| Importación | Vínculo | Proveedores fuera de las dependencias |",
                            "|---|---|---|"])
            for imp, candidates in external:
                symbol = imp.name + ("@" + imp.version if imp.version else "")
                binding = "Débil" if imp.weak else "Global"
                details.append(f"| {md(symbol)} | {binding} | {', '.join(map(md, candidates))} |")

    lines = ["# ASTEROID · Dependencias y orden de carga", "",
             f"ABI {md(abi)} · {len(files)} bibliotecas · {len(system)} nombres de sistema", "",
             "Cada fila parte del registro vacío. Se recorre todo DT_NEEDED, incluso después de una "
             "ausencia, para identificar las cadenas afectadas. Una dependencia de sistema se omite "
             "como en native_load. No se comprueba la implementación de sus funciones.", "",
             "| Biblioteca inicial | Dependencias locales | Ausentes | Ciclos | Importaciones externas al árbol |",
             "|---|---:|---:|---:|---:|", *summary, "",
             "La última columna cuenta importaciones con proveedor en la app pero fuera de las "
             "dependencias directas e indirectas. El proveedor tendría que estar cargado antes. "
             "Puede existir otra resolución en el host o el sistema.", "",
             "## Dependencias ausentes en las entradas", ""]
    if impacted:
        lines.extend(["| DT_NEEDED | Bibliotecas iniciales afectadas | Nombres |", "|---|---:|---|"])
        for dep, roots in sorted(impacted.items(), key=lambda item: (-len(item[1]), item[0])):
            lines.append(f"| {md(dep)} | {len(roots)} | {', '.join(map(md, sorted(roots)))} |")
    else:
        lines.append("Todas las dependencias declaradas aparecen en las entradas o en SYSTEM_LIBRARIES.")
    return "\n".join(lines + details) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("entrada", type=Path, help="APK o directorio con las .so")
    parser.add_argument("--split", action="append", default=[], type=Path,
                        help="APK adicional de la misma instalación (repetible)")
    parser.add_argument("--abi", choices=[*audit.ABIS, "aarch64"], default="x86_64")
    parser.add_argument("--out", type=Path, help="archivo Markdown (por defecto, salida estándar)")
    args = parser.parse_args(argv)
    abi = "arm64-v8a" if args.abi == "aarch64" else args.abi
    paths = [args.entrada, *args.split]
    try:
        files = collect(paths, abi)
        result = report(files, abi, system_libraries(audit.NATIVE.parent), audit.shim_names())
        if args.out:
            if args.out.suffix.lower() in (".so", ".apk") or (
                    args.out.exists() and any(args.out.samefile(path) for path in paths)):
                raise ValueError("El informe debe ser distinto de la entrada")
            args.out.write_text(result, encoding="utf-8")
        else:
            sys.stdout.write(result)
    except (OSError, ValueError, zipfile.BadZipFile, zlib.error, RuntimeError) as exc:
        parser.exit(1, f"Error: {exc}\n")


if __name__ == "__main__":
    main()
