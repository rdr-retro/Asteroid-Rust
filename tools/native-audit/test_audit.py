"""Pruebas reproducibles sin SDK, APK externos ni herramientas de ELF."""

import contextlib
import io
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path

import audit


def fixture(abi="x86_64"):
    """ELF de prueba con dos Verneed contiguos y los Vernaux a continuación."""
    cls, machine = audit.ABIS[abi]
    wide = cls == 2
    hdr = struct.Struct("<16sHHIQQQIHHHHHH" if wide else "<16sHHIIIIIHHHHHH")
    sh = struct.Struct("<IIQQQQIIQQ" if wide else "<IIIIIIIIII")
    sym = struct.Struct("<IBBHQQ" if wide else "<IIIBBH")
    dyn = struct.Struct("<qQ" if wide else "<iI")
    data = bytearray(hdr.size)
    strings = b"\0libc.so\0libm.so\0LIBC\0LIBM\0malloc\0cos\0extra\0public\0private\0"

    def offset(name):
        return strings.index(name.encode() + b"\0")

    def symbol(name, section=0, bind=1, visibility=0):
        info = bind << 4
        if wide:
            return sym.pack(offset(name), info, visibility, section, 0, 0)
        return sym.pack(offset(name), 0, 0, info, visibility, section)

    sections = [bytes(sh.size)]

    def add(kind, content, link=0, stride=0):
        sections.append(sh.pack(0, kind, 0, 0, len(data), len(content), link, 0, 1, stride))
        data.extend(content)

    add(3, strings)
    add(11, bytes(sym.size) + symbol("malloc") + symbol("cos") + symbol("extra", bind=2)
        + symbol("public", 1) + symbol("private", 1, visibility=2), 1, sym.size)
    add(0x6fffffff, struct.pack("<6H", 0, 0x8002, 3, 1, 1, 1), 2, 2)
    add(0x6ffffffe,
        struct.pack("<HHIII", 1, 1, offset("libc.so"), 32, 16)
        + struct.pack("<HHIII", 1, 1, offset("libm.so"), 32, 0)
        + struct.pack("<IHHII", 0, 0, 2, offset("LIBC"), 0)
        + struct.pack("<IHHII", 0, 0, 3, offset("LIBM"), 0), 1)
    add(6, dyn.pack(1, offset("libm.so")) + dyn.pack(1, offset("libc.so"))
        + dyn.pack(0, 0), 1, dyn.size)
    ident = b"\x7fELF" + bytes([cls, 1, 1])
    hdr.pack_into(data, 0, ident, 3, machine, 1, 0, 0, len(data), 0, hdr.size, 0, 0,
                  sh.size, len(sections), 0)
    return bytes(data) + b"".join(sections)


class ElfTests(unittest.TestCase):
    def test_both_classes_and_version_sources(self):
        for abi in ("x86", "armeabi-v7a", "x86_64", "arm64-v8a"):
            with self.subTest(abi=abi):
                lib = audit.parse_elf("sample.so", fixture(abi), abi)
                self.assertEqual(lib.needed, ["libm.so", "libc.so"])
                self.assertEqual(lib.imports, [audit.Import("malloc", "LIBC", "libc.so"),
                                               audit.Import("cos", "LIBM", "libm.so"),
                                               audit.Import("extra", weak=True)])
                self.assertEqual(lib.exports, {"public"})

    def test_bad_input(self):
        for data in (b"not an ELF", fixture()[:16], fixture()[:-2], fixture("arm64-v8a")):
            with self.assertRaises(audit.InvalidELF):
                audit.parse_elf("bad.so", data, "x86_64")
        with self.assertRaises(audit.InvalidELF):
            audit.version_needs(struct.pack("<HHIII", 1, 1, 0, 500, 0), b"a\0")

    def test_apk_folder_and_cli(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            directory = root / "lib" / "x86_64"
            directory.mkdir(parents=True)
            (directory / "sample.so").write_bytes(fixture())
            apk = root / "sample.apk"
            with zipfile.ZipFile(apk, "w", zipfile.ZIP_DEFLATED) as z:
                z.writestr("lib/x86_64/sample.so", fixture())
                z.writestr("lib/arm64-v8a/sample.so", fixture("arm64-v8a"))
                z.writestr("lib/x86_64/../skip.so", b"invalid")
            out = root / "out.md"
            audit.main([str(apk), "--out", str(out)])
            expected = out.read_text(encoding="utf-8")
            self.assertIn("LIBM", expected)
            self.assertIn("Débil", expected)
            for path in (root, root / "lib", directory):
                text = io.StringIO()
                with contextlib.redirect_stdout(text):
                    audit.main([str(path)])
                self.assertEqual(text.getvalue(), expected)
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as exc:
                audit.main([str(apk), "--abi", "x86", "--out", str(out)])
            self.assertNotEqual(exc.exception.code, 0)
            self.assertEqual(out.read_text(encoding="utf-8"), expected)


class ResolutionTests(unittest.TestCase):
    def test_shim_scope_and_alternatives(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for file, functions in audit.SHIM_FUNCTIONS.items():
                text = 'fn other() { "not_shim" => 1 }\n'
                for fn in functions:
                    text += ('fn ' + fn + '(name: &str) -> Option<usize> {\n'
                             '  // "comment" => 1\n'
                             '  match name { "' + fn + '" |\n "' + fn + '_alt" => { 1 } }\n}\n')
                (root / file).write_text(text, encoding="utf-8")
            names = audit.shim_names(root)
            self.assertEqual(len(names), 12)
            self.assertEqual(names["stdio_shim_alt"], "stdio_shim")
        actual = audit.shim_names()
        self.assertEqual(actual["open64"], "fs_shim")
        self.assertEqual(actual["sigsetjmp"], "abi_shim")

    def test_precedence_and_host_only_risk(self):
        def resolve(name, shims=None, providers=()):
            return audit.classify(name, "arm64-v8a", shims or {}, providers, lambda _: "proceso")
        result = resolve("stat", {"stat": "fs_shim"}, {"libother.so"})
        self.assertEqual(result, audit.Resolution(audit.SHIM, "fs_shim"))
        self.assertEqual(resolve("ioctl", providers={"libx.so"}), audit.Resolution(audit.APP, "libx.so"))
        self.assertEqual(resolve("vkCreateInstance").category, audit.NDK)
        self.assertTrue(resolve("glob").risk)
        self.assertFalse(resolve("sleep").risk)
        self.assertEqual(audit.classify("ioctl", "x86_64", {}, set(), lambda _: None),
                         audit.Resolution(audit.MISSING))

    def test_system_families(self):
        for name in ("eglGetDisplay", "glClear", "slCreateEngine", "SL_IID_ENGINE",
                     "ANativeWindow_lock", "AAssetDir_close", "AMotionEvent_getX",
                     "AndroidBitmap_getInfo", "AAudio_createStreamBuilder",
                     "AMediaCodec_start", "vkQueuePresentKHR"):
            self.assertTrue(audit.system_api(name), name)
        for name in ("glob", "globfree", "sleep", "slide", "glue", "AppMain"):
            self.assertFalse(audit.system_api(name), name)

    def test_risk_families(self):
        for name in ("stat", "lstat64", "fstatat", "epoll_wait", "epoll_ctl"):
            self.assertTrue(audit.risk_reason(name, "arm64-v8a"), name)
            self.assertFalse(audit.risk_reason(name, "x86_64"), name)
        for name in ("fcntl", "ioctl", "regcomp", "regexec", "glob", "getpwnam_r",
                     "wordexp", "posix_spawnp", "pthread_attr_init", "pthread_mutex_lock",
                     "getifaddrs", "res_query", "select", "timer_create", "mq_open",
                     "sigaltstack", "ucontext", "getcontext", "setlocale", "nl_langinfo",
                     "iconv", "wcrtomb", "mbrtowc", "__cxa_atexit", "dl_iterate_phdr"):
            self.assertTrue(audit.risk_reason(name, "x86_64"), name)

    def test_host_lookup(self):
        lookup = audit.host_lookup()
        for name in ("malloc", "cos", "inflate"):
            self.assertIsNotNone(lookup(name), name)
        self.assertIsNone(lookup("symbol_missing_from_this_host_23498"))

    def test_global_summary_counts_distinct_libraries(self):
        libs = [audit.Library("a.so", [], [audit.Import("same", "V1"), audit.Import("same", "V2"),
                                          audit.Import("other"), audit.Import("ioctl")], set()),
                audit.Library("b.so", [], [audit.Import("same"), audit.Import("ioctl")], set())]
        report = audit.report(libs, "x86_64", {}, lambda n: "proceso" if n == "ioctl" else None)
        self.assertIn("| `same` | FALTA | 2 | `a.so`, `b.so` |", report)
        self.assertIn("| `ioctl` | RIESGO ABI | 2 |", report)
        self.assertLess(report.index("`same`"), report.index("`other`"))
        self.assertLess(report.index("`ioctl`"), report.index("`other`"))


if __name__ == "__main__":
    unittest.main()
