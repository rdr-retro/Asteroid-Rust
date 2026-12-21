"""Casos de orden de registro y de paquetes Android divididos."""

import tempfile
import unittest
import zipfile
from pathlib import Path

import audit
import load_order
from test_audit import fixture


def graph(edges):
    return {name: audit.Library(name, needed, [], set()) for name, needed in edges.items()}


class LoadOrderTests(unittest.TestCase):
    def test_dependency_first_and_single_registration(self):
        files = graph({"a": ["b", "c"], "b": ["sys", "d"], "c": ["d"], "d": []})
        plan = load_order.trace("a", files, {"sys"})
        self.assertEqual(plan.order, ["d", "b", "c", "a"])
        self.assertFalse(plan.missing)
        self.assertFalse(plan.cycles)

    def test_nested_missing_deduplicated_by_root(self):
        files = graph({"a": ["b", "c"], "b": ["x"], "c": ["x", "y"]})
        plan = load_order.trace("a", files, set())
        self.assertEqual(plan.missing, {"x": ["a", "b", "x"], "y": ["a", "c", "y"]})
        text = load_order.report(files, "x86_64", set(), {})
        self.assertIn("| `x` | 3 | `a`, `b`, `c` |", text)
        self.assertIn("| `y` | 2 | `a`, `c` |", text)
        self.assertNotIn("Orden previsto de registro", text)

    def test_cycle_does_not_hide_later_missing(self):
        files = graph({"a": ["b"], "b": ["c"], "c": ["b", "absent"]})
        plan = load_order.trace("a", files, set())
        self.assertEqual(plan.cycles, [["b", "c", "b"]])
        self.assertEqual(plan.missing, {"absent": ["a", "b", "c", "absent"]})

    def test_providers_outside_tree_and_shims(self):
        files = graph({"a": ["b"], "b": ["c"], "c": [], "extra": []})
        files["a"].imports = [audit.Import("shared"), audit.Import("shimmed"),
                              audit.Import("outside", "V1", weak=True)]
        files["c"].exports.add("shared")
        files["extra"].exports.update(["outside", "shared", "shimmed"])
        text = load_order.report(files, "x86_64", set(), {"shimmed": "shim"})
        self.assertIn("| `a` | 2 | 0 | 0 | 1 |", text)
        self.assertIn("| `outside@V1` | Débil | `extra` |", text)
        self.assertNotIn("`shared`", text)
        self.assertNotIn("`shimmed`", text)

    def test_system_lookup_from_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp)
            (src / "jni.rs").write_text(
                'const HLE_LIBRARIES: &[&str] = &["other"];\n'
                'pub(crate) const SYSTEM_LIBRARIES: &[&str] = &["c", // "ignored"\n "z"];\n',
                encoding="utf-8")
            self.assertEqual(load_order.system_libraries(src), {"libc.so", "libz.so"})
        self.assertIn("libc.so", load_order.system_libraries(audit.NATIVE.parent))

    def test_apk_splits_and_abi_filter(self):
        with tempfile.TemporaryDirectory() as tmp:
            base, split = Path(tmp) / "base.apk", Path(tmp) / "split.apk"
            with zipfile.ZipFile(base, "w") as z:
                z.writestr("lib/x86_64/main.so", fixture())
            with zipfile.ZipFile(split, "w") as z:
                z.writestr("lib/arm64-v8a/main.so", fixture("arm64-v8a"))
                z.writestr("lib/x86_64/libm.so", fixture())
            files = load_order.collect([base, split], "x86_64")
            self.assertEqual(set(files), {"main.so", "libm.so"})
            out = Path(tmp) / "arm.md"
            load_order.main([str(base), "--split", str(split), "--abi", "aarch64", "--out", str(out)])
            text = out.read_text(encoding="utf-8")
            self.assertIn("arm64-v8a", text)
            self.assertIn("main.so", text)
            with self.assertRaisesRegex(ValueError, "varias entradas"):
                load_order.collect([base, base], "x86_64")
            with self.assertRaisesRegex(ValueError, "No hay bibliotecas"):
                load_order.collect([base], "armeabi")


if __name__ == "__main__":
    unittest.main()
