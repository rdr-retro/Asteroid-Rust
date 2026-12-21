#!/usr/bin/env python3
"""Inventario estático de importaciones ELF para el enlazador nativo de ASTEROID."""

import argparse
import ctypes
import functools
import html
import platform
import re
import struct
import sys
import zipfile
import zlib
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import NamedTuple


NATIVE = Path(__file__).resolve().parents[2] / "crates/vm/src/native"
# ABI del directorio APK -> (EI_CLASS, e_machine)
ABIS = {"x86_64": (2, 62), "arm64-v8a": (2, 183), "armeabi-v7a": (1, 40),
        "armeabi": (1, 40), "x86": (1, 3), "riscv64": (2, 243)}
SHT_DYNAMIC, SHT_DYNSYM, SHT_STRTAB = 6, 11, 3
SHT_VERNEED, SHT_VERSYM = 0x6ffffffe, 0x6fffffff
DT_NULL, DT_NEEDED = 0, 1
SHIM, HOST, APP, NDK, MISSING = "Shim ASTEROID", "glibc/host", "Otra .so", "API NDK", "FALTA"
RISK = "RIESGO ABI"


class InvalidELF(ValueError):
    pass


class Import(NamedTuple):
    name: str
    version: str = ""
    source: str = ""
    weak: bool = False


@dataclass
class Library:
    name: str
    needed: list
    imports: list
    exports: set


class Section(NamedTuple):
    kind: int
    offset: int
    size: int
    link: int
    entsize: int


def require(condition, message):
    if not condition:
        raise InvalidELF(message)


def string_at(strings, start):
    end = strings.find(b"\0", start)
    require(end >= start, "cadena inválida en .dynstr")
    return strings[start:end].decode("utf-8", "surrogateescape")


def version_needs(data, strings):
    """Los desplazamientos de Verneed y Vernaux son relativos a cada registro."""
    result = {}
    pos = 0
    while pos < len(data):
        require(pos + 16 <= len(data), "Verneed truncado")
        version, count, file_id, aux, step = struct.unpack_from("<HHIII", data, pos)
        require(version == 1 and (step == 0 or 16 <= step <= len(data) - pos - 16),
                "enlace Verneed inválido")
        source = string_at(strings, file_id)
        # lld puede agrupar todos los Verneed antes de todos los Vernaux.
        cursor = pos + aux
        for i in range(count):
            require(cursor >= pos + 16 and cursor + 16 <= len(data), "Vernaux fuera de rango")
            _, _, index, name_id, nxt = struct.unpack_from("<IHHII", data, cursor)
            result[index & 0x7fff] = (string_at(strings, name_id), source)
            if i + 1 < count:
                require(nxt >= 16, "enlace Vernaux inválido")
                cursor += nxt
        if not step:
            break
        pos += step
    return result


def parse_elf(name, data, abi):
    """Lee ELF32/ELF64 little endian. Nunca carga la biblioteca en el proceso."""
    require(len(data) >= 16 and data[:4] == b"\x7fELF", "no es un ELF")
    cls = data[4]
    require(cls in (1, 2) and data[5:7] == b"\x01\x01", "formato ELF no admitido")
    wide = cls == 2
    header = struct.Struct("<HHIQQQIHHHHHH" if wide else "<HHIIIIIHHHHHH")
    shdr = struct.Struct("<IIQQQQIIQQ" if wide else "<IIIIIIIIII")
    sym = struct.Struct("<IBBHQQ" if wide else "<IIIBBH")
    dyn = struct.Struct("<qQ" if wide else "<iI")
    require(len(data) >= 16 + header.size, "cabecera ELF truncada")
    fields = header.unpack_from(data, 16)
    require(fields[0] == 3, "se esperaba ET_DYN")
    require((cls, fields[1]) == ABIS[abi], f"arquitectura distinta de {abi}")
    offset, stride, count = fields[5], fields[10], fields[11]
    require(offset and stride >= shdr.size and offset + stride <= len(data),
            "sin tabla de secciones legible")
    if count == 0:  # numeración extendida: sh_size de la sección cero
        count = shdr.unpack_from(data, offset)[5]
    require(0 < count <= (len(data) - offset) // stride, "tabla de secciones truncada")

    # Identificar por sh_type y sh_link también sirve si se omite .shstrtab.
    sections = []
    for i in range(count):
        sh = shdr.unpack_from(data, offset + i * stride)
        sections.append(Section(sh[1], sh[4], sh[5], sh[6], sh[9]))

    def contents(section):
        end = section.offset + section.size
        require(end <= len(data), "sección fuera del archivo")
        return data[section.offset:end]

    def strings_for(section):
        require(section.link < count and sections[section.link].kind == SHT_STRTAB,
                "enlace inválido a la tabla de cadenas")
        return contents(sections[section.link])

    def records(section, layout):
        require(section.entsize == layout.size and section.size % layout.size == 0,
                "tamaño de registro ELF inválido")
        return layout.iter_unpack(contents(section))

    needed, imports, exports = [], [], set()
    versions = {}
    symbols = None
    indices = None
    for i, section in enumerate(sections):
        if section.kind == SHT_DYNAMIC:
            strings = strings_for(section)
            for tag, value in records(section, dyn):
                if tag == DT_NULL:
                    break
                if tag == DT_NEEDED:
                    needed.append(string_at(strings, value))
        elif section.kind == SHT_VERNEED:
            versions.update(version_needs(contents(section), strings_for(section)))
        elif section.kind == SHT_VERSYM:
            indices = section
        elif section.kind == SHT_DYNSYM:
            require(symbols is None, "varias tablas .dynsym")
            symbols = i

    require(symbols is not None, "falta .dynsym")
    table = sections[symbols]
    strings = strings_for(table)
    if indices:
        require(indices.link == symbols and indices.size == (table.size // sym.size) * 2,
                ".gnu.version no corresponde a .dynsym")
        versym = contents(indices)
    for i, fields in enumerate(records(table, sym)):
        if i == 0 or not fields[0]:  # STN_UNDEF y entradas sin nombre
            continue
        info, other, shndx = fields[1:4] if wide else fields[3:6]
        binding = info >> 4
        symbol = string_at(strings, fields[0])
        if shndx == 0:
            index = struct.unpack_from("<H", versym, 2 * i)[0] & 0x7fff if indices else 0
            require(index <= 1 or index in versions, f"versión sin Verneed para {symbol}")
            version, source = versions.get(index, ("", ""))
            imports.append(Import(symbol, version, source, binding == 2))
        elif binding in (1, 2, 10) and (other & 3) in (0, 3):
            # GLOBAL, WEAK o GNU_UNIQUE con visibilidad DEFAULT o PROTECTED.
            exports.add(symbol)
    return Library(name, needed, imports, exports)


def libraries(path, abi):
    """Descomprime una entrada por vez en memoria, sin extraer rutas del ZIP."""
    def read(name, data):
        try:
            return parse_elf(name, data, abi)
        except InvalidELF as exc:
            raise InvalidELF(f"{name}: {exc}") from exc

    if path.is_dir():
        root = path / "lib" if (path / "lib").is_dir() else path
        if any((root / key).is_dir() for key in ABIS):
            root = root / abi
        for file in sorted(root.glob("*.so")):
            if file.is_file():
                yield read(file.name, file.read_bytes())
    else:
        with zipfile.ZipFile(path) as apk:
            pattern = re.compile(r"lib/" + re.escape(abi) + r"/([^/]+\.so)")
            seen = set()
            for item in sorted(apk.infolist(), key=lambda entry: entry.filename):
                match = pattern.fullmatch(item.filename)
                if match:
                    name = match[1]
                    if name in seen:
                        raise ValueError(f"entrada duplicada en APK: {item.filename}")
                    seen.add(name)
                    yield read(name, apk.read(item))


SHIM_FUNCTIONS = {
    "bionic.rs": ("shim", "stdio_shim", "android_shim", "fs_shim", "chk_shim"),
    "bionic_abi.rs": ("abi_shim",),
}


def rust_body(source, name):
    start = re.search(r"\bfn\s+" + re.escape(name) + r"\s*\([^{}]*\)[^{]*\{", source)
    if not start:
        raise ValueError(f"no se encontró fn {name} en los shims")
    depth = 1
    for token in re.finditer(r'"(?:\\.|[^"\\])*"|[{}]', source[start.end():]):
        if token[0] == "{":
            depth += 1
        elif token[0] == "}":
            depth -= 1
            if depth == 0:
                return source[start.end():start.end() + token.start()]
    raise ValueError(f"fn {name} sin cierre")


def shim_names(root=NATIVE):
    result = {}
    literal = r'"[A-Za-z0-9_.$]+"'
    arms = re.compile(rf'({literal}(?:\s*\|\s*{literal})*)\s*=>')
    for file, functions in SHIM_FUNCTIONS.items():
        text = (root / file).read_text(encoding="utf-8")
        text = re.sub(r"//[^\n]*|/\*.*?\*/", "", text, flags=re.S)
        for fn in functions:
            for arm in arms.finditer(rust_body(text, fn)):
                for name in re.findall(literal, arm[1]):
                    result.setdefault(name[1:-1], fn)
    return result


def host_lookup():
    # Ninguna ruta del APK ni del directorio de entrada se pasa a dlopen.
    handles = [("proceso", ctypes.CDLL(None))]
    for soname in ("libm.so.6", "libz.so.1"):
        handles.append((soname, ctypes.CDLL(soname)))

    @functools.lru_cache(maxsize=None)
    def lookup(name):
        for label, handle in handles:
            try:
                handle[name.encode("utf-8", "surrogateescape")]  # dlsym, sin invocación
            except AttributeError:
                continue
            return label
        return None

    return lookup


# system_api de bionic.rs y familias de libandroid. Mayúscula obligatoria
# tras los prefijos cortos para no capturar glob, sleep o similares.
NDK_PREFIXES = (
    "AAudio", "AMedia", "ACamera", "AHardwareBuffer", "ANativeWindow", "AndroidBitmap",
    "ASensor", "AChoreographer", "ALooper", "AConfiguration", "AInput", "AThermal",
    "ASurface", "ATrace", "APerformance", "AFont", "ASystemFont", "AStorage",
    "AWorkDuration", "ANeuralNetworks", "AImage", "ANativeActivity", "AMidi",
    "ASharedMemory", "AFileDescriptor", "AAsset", "AKeyEvent", "AMotionEvent",
    "AObbInfo", "AObbScanner", "APermissionManager", "SL_IID_",
)


def system_api(name):
    return name.startswith(NDK_PREFIXES) or bool(re.match(r"(?:egl|gl|sl|vk)[A-Z]", name))


# Lista de revisión, no prueba de que una llamada concreta sea incompatible.
# Comparaciones en orden NDK r27 / glibc. El ELF no revela los argumentos.
RISK_RULES = [
    # fcntl.h: F_GETLK/SETLK/SETLKW coinciden (5/6/7) en LP64. En LP32 la
    # variante de offsets de 64 bits usa 12/13/14 y struct flock64.
    (r"fcntl(?:64)?", "Si usa bloqueos, revisar F_*LK, off_t y struct flock."),
    # bits/ioctl.h y sys/ioctl.h: el argumento request es int / unsigned long.
    (r"ioctl", "Anchura de request y tipo del tercer argumento según dispositivo."),
    # regex.h LP64: regex_t 32/64 bytes en x86_64, regoff_t ssize_t/int.
    # REG_NOSUB y REG_NEWLINE son 4 y 8 en bionic, 8 y 4 en glibc.
    (r"reg(?:comp|exec|free|error)", "Formato de regex_t, regmatch_t y flags REG_*."),
    # glob.h: gl_matchc / gl_pathv en el segundo campo. GLOB_APPEND vale 1/32.
    (r"glob(?:free)?(?:64)?", "Orden de campos de glob_t y constantes GLOB_*."),
    # pwd.h: en LP32 bionic usa pw_gecos como alias de pw_passwd. glibc
    # reserva un puntero aparte. En LP64 esta diferencia no se aplica.
    (r"getpw(?:nam|uid)_r", "Comprobar struct passwd, especialmente pw_gecos en LP32."),
    # No hay wordexp.h público en el NDK. glibc define wordexp_t con
    # we_wordc, we_wordv y we_offs. La app puede traer su propia interfaz.
    (r"word(?:exp|free)", "wordexp_t carece de contrato público en el NDK."),
    # spawn.h: atributos y acciones son punteros opacos / estructuras en línea.
    # 0x100 es CLOEXEC_DEFAULT en bionic y SETCGROUP en glibc reciente.
    (r"posix_spawn.*", "Representación de atributos, acciones y flags de spawn."),
    # pthread.h, bits/pthreadtypes-arch.h: pthread_attr_t 56/64 bytes en
    # AArch64. PTHREAD_EXPLICIT_SCHED vale 0/1 e INHERIT_SCHED vale 1/0.
    (r"pthread_attr_.*", "Tamaño de pthread_attr_t y constantes de planificación."),
    # pthread.h, bits/struct_mutex.h: inicializador recursivo 0x4000 en el
    # primer campo / __kind=1 en offset 16 en x86_64. En AArch64 son 40/48 B.
    (r"pthread_mutex_.*", "Revisar el mutex, en especial el inicializador recursivo estático."),
    # ifaddrs.h: campos LP64 coincidentes. ifa_data sin uso / datos según
    # familia de direcciones. La lista se libera con el mismo proveedor.
    (r"(?:get|free)ifaddrs", "Verificar ifa_data y la pareja getifaddrs/freeifaddrs."),
    # resolv.h: res_init / macro __res_init. El estado __res_state y la
    # interfaz res_n* de glibc no tienen el mismo contrato público en bionic.
    (r"(?:__)?res_.*", "Nombres y estado privado del resolvedor DNS."),
    # sys/select.h: 1024 bits en ambos, fd_mask de tipo unsigned long / long.
    # Los límites de fortificación difieren y pselect usa sigset_t (8/128 B LP64).
    (r"(?:p?select(?:64)?|fd_set|__FD_(?:SET|CLR|ISSET)_chk)",
     "Comprobar límite de fd_set y máscara de señales en pselect."),
    # asm-generic/siginfo.h y bits/types/sigevent_t.h: para SIGEV_THREAD,
    # atributos void* / pthread_attr_t*. Cambia el objeto apuntado.
    (r"timer_create", "SIGEV_THREAD puede pasar atributos de hilo incompatibles."),
    # NDK: linux/mqueue.h del kernel, sin mqueue.h POSIX. glibc incluye
    # mqd_t (int) y mq_attr con ocho palabras, cuatro de ellas reservadas.
    (r"mq_.*", "Verificar origen de mq_attr y mqd_t, sin API POSIX pública en el NDK."),
    # signal.h: stack_t coincide en x86_64. MINSIGSTKSZ vale 2048 allí
    # en bionic y puede depender de sysconf en glibc con _GNU_SOURCE.
    (r"sigaltstack", "Límites de pila alternativa según plataforma."),
    # sys/ucontext.h: en x86_64 ucontext_t ocupa 816/968 B por sigset_t
    # y __ssp. En AArch64 bionic reserva relleno para la máscara.
    (r"(?:u|get|set|swap|make)context(?:_t)?", "Tamaño de ucontext_t y máscara de señales."),
    # locale.h y xlocale.h: LC_ALL=6 en ambos. locale_t apunta a __locale_t
    # opaco / __locale_struct con tablas internas. setlocale usa estado global.
    (r"setlocale", "Nombres de locales y estado global propios de cada libc."),
    # langinfo.h: CODESET 1/14, D_FMT 3/131113 (índice de categoría en glibc).
    (r"nl_langinfo(?:_l)?", "Valores numéricos distintos de nl_item."),
    # iconv.h: iconv_t es struct __iconv_t* / void*. Descriptor privado.
    (r"iconv(?:_open|_close)?", "No mezclar los proveedores de iconv_t."),
    # bits/mbstate_t.h: __seq / contador y unión. MB_CUR_MAX es dinámico
    # en ambas libc. El límite fijo MB_LEN_MAX de limits.h es 4/16.
    (r"(?:wcrtomb|mbrtowc|__ctype_get_mb_cur_max)",
     "Estado mbstate_t y capacidad del búfer respecto a MB_CUR_MAX."),
    # cxxabi.h: __cxa_guard_* recibe un guard de 32 bits en la ABI ARM de
    # 32 bits y de 64 en x86_64. Incluso con firmas iguales, revisar el
    # estado de excepciones y el registro por DSO de __cxa_atexit.
    (r"__cxa_.*", "Comprobar runtime C++, excepciones y destructores por DSO."),
    # link.h: dl_phdr_info terminaba en dlpi_phnum antes de API 30. glibc
    # actual incluye contadores y datos TLS. El callback debe consultar size.
    (r"dl_iterate_phdr", "Versión de dl_phdr_info y módulos visibles al enlazador."),
]


def risk_reason(name, abi):
    if abi in ("arm64-v8a", "aarch64"):
        # sys/stat.h y bits/struct_stat.h: AArch64 LP64 usa 128 B y st_mode
        # en offset 16 en ambas libc. glibc x86_64 usa 144 B y offset 24.
        if re.fullmatch(r"(?:stat|lstat|fstat|fstatat)(?:64)?", name):
            return "Revisar struct stat de AArch64 frente a la arquitectura del host."
        # linux/eventpoll.h y sys/epoll.h: alineación natural en AArch64
        # (16 B), packed en x86_64 (12 B). epoll_pwait además recibe sigset_t.
        if name.startswith("epoll_"):
            return "Comprobar alineación de epoll_event y máscara de epoll_pwait en AArch64."
    for pattern, reason in RISK_RULES:
        if re.fullmatch(pattern, name):
            return reason
    return ""


class Resolution(NamedTuple):
    category: str
    provider: str = ""
    risk: str = ""


def classify(name, abi, shims, providers, lookup):
    # Orden de resolve() en bionic.rs. Las versiones son informativas.
    if name in shims:
        return Resolution(SHIM, shims[name])
    if providers:
        return Resolution(APP, ", ".join(sorted(providers)))
    if system_api(name):
        return Resolution(NDK)
    host = lookup(name)
    if host:
        return Resolution(HOST, host, risk_reason(name, abi))
    return Resolution(MISSING)


def md(value):
    """Mantiene cada dato externo dentro de una sola celda de la tabla."""
    text = value.encode("utf-8", "backslashreplace").decode("utf-8")
    text = re.sub(r"[\x00-\x1f\x7f]", lambda m: f"\\x{ord(m[0]):02x}", text)
    return "`" + html.escape(text).replace("|", r"\|").replace("`", "&#96;") + "`"


def report(libs, abi, shims, lookup):
    providers = defaultdict(set)
    for lib in libs:
        for name in lib.exports:
            providers[name].add(lib.name)

    totals = Counter()
    affected = defaultdict(set)
    details = []
    for lib in libs:
        details.extend(["", f"## {md(lib.name)}", "",
                        "**DT_NEEDED** · " + (", ".join(map(md, lib.needed)) or "Ninguna"), ""])
        if not lib.imports:
            details.append("Sin símbolos indefinidos con nombre.")
            continue
        details.extend(["| Símbolo | Versión | Origen de la versión | Vínculo | Resolución | Proveedor | Aviso |",
                        "|---|---|---|---|---|---|---|"])
        for imp in sorted(lib.imports):
            others = providers.get(imp.name, set()) - {lib.name}
            result = classify(imp.name, abi, shims, others, lookup)
            totals[result.category] += 1
            if result.category == MISSING or result.risk:
                issue = RISK if result.risk else MISSING
                affected[(imp.name, issue)].add(lib.name)
                if result.risk:
                    totals[RISK] += 1
            columns = [md(imp.name), md(imp.version) if imp.version else "—",
                       md(imp.source) if imp.source else "—", "Débil" if imp.weak else "Global",
                       result.category, md(result.provider) if result.provider else "—",
                       f"**{RISK}** · {result.risk}" if result.risk else "—"]
            details.append("| " + " | ".join(columns) + " |")

    lines = ["# ASTEROID · Auditoría de símbolos nativos", "",
             f"ABI {md(abi)} · Host {md(platform.machine())} · {len(libs)} bibliotecas · "
             f"{sum(len(lib.imports) for lib in libs)} importaciones · {len(shims)} shims detectados", "",
             "Se consulta el host que ejecuta Python, incluso al seleccionar otra arquitectura. "
             "La resolución se estima por nombre. Las versiones provienen del ELF. "
             "La presencia de una API NDK no confirma su implementación. "
             "Las referencias débiles ausentes pueden resolverse a cero.", "",
             "| Clasificación | Importaciones |", "|---|---:|"]
    for category in (SHIM, APP, NDK, HOST, MISSING):
        lines.append(f"| {category} | {totals[category]} |")
    lines.extend(["", f"De las importaciones del host, **{totals[RISK]}** tienen aviso de **{RISK}**. "
                  "La lista es preventiva y depende de la arquitectura, versión y argumentos.", "",
                  "## Prioridad global por bibliotecas distintas", ""])
    if affected:
        lines.extend(["| Símbolo | Estado | N.º de bibliotecas | Bibliotecas |", "|---|---|---:|---|"])
        for (name, issue), users in sorted(affected.items(), key=lambda row: (-len(row[1]), row[0])):
            lines.append(f"| {md(name)} | {issue} | {len(users)} | {', '.join(map(md, sorted(users)))} |")
    else:
        lines.append("Sin ausencias ni avisos de la lista de riesgos.")
    return "\n".join(lines + details) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("entrada", type=Path, help="APK o directorio con bibliotecas .so")
    parser.add_argument("--abi", choices=[*ABIS, "aarch64"], default="x86_64",
                        help="ABI de Android (predeterminada: x86_64)")
    parser.add_argument("--out", type=Path, help="archivo Markdown (por defecto, salida estándar)")
    args = parser.parse_args(argv)
    abi = "arm64-v8a" if args.abi == "aarch64" else args.abi
    try:
        libs = list(libraries(args.entrada, abi))
        if not libs:
            raise ValueError(f"no se encontraron bibliotecas .so para {abi} en {args.entrada}")
        output = report(libs, abi, shim_names(), host_lookup())
        if args.out:
            if args.out.resolve() == args.entrada.resolve() or args.out.suffix in (".so", ".apk"):
                raise ValueError("elige un archivo de informe distinto del APK y de las bibliotecas")
            args.out.write_text(output, encoding="utf-8")
        else:
            sys.stdout.write(output)
    except (OSError, ValueError, zipfile.BadZipFile, zlib.error, RuntimeError) as exc:
        parser.exit(1, f"Error: {exc}\n")


if __name__ == "__main__":
    main()
