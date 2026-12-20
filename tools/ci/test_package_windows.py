#!/usr/bin/env python3
"""Tests for tools/ci/package_windows.py (pure Python; no Windows, objdump or network needed). Run: python3 -m unittest discover -s tools/ci -v"""
import contextlib, io, os, struct, sys, tempfile, unittest, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import package_windows as pw

def make_pe(machine=0x8664, magic=0x20B, dll=False, junk_sig=False):
    """Minimal synthetic PE: DOS header (e_lfanew=0x80) + PE signature + COFF header + optional-header magic."""
    dos = bytearray(0x80); dos[:2] = b"MZ"; struct.pack_into("<I", dos, 0x3C, 0x80)
    chars = 0x0022 | (0x2000 if dll else 0)
    coff = struct.pack("<HHIIIHH", machine, 1, 0, 0, 0, 240, chars)
    return bytes(dos) + (b"XX\0\0" if junk_sig else b"PE\0\0") + coff + struct.pack("<H", magic) + bytes(238)

def write(d, name, data):
    p = os.path.join(d, name)
    with open(p, "wb") as f: f.write(data)
    return p

def fake_dump(imports):
    """imports: {basename: [dll names]} -> objdump stand-in returning GNU-style 'DLL Name:' lines."""
    return lambda path: "".join("\tDLL Name: %s\n" % n for n in imports.get(os.path.basename(path), [])) + "Magic\t\t\t20b\nSubsystem\t\t2\n"

class PEInfo(unittest.TestCase):
    def test_amd64_exe(self):
        with tempfile.TemporaryDirectory() as d:
            i = pw.pe_info(write(d, "a.exe", make_pe()))
        self.assertEqual((i["machine"], i["format"], i["is_dll"]), ("AMD64", "PE32+", False))
    def test_amd64_dll_flag(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertTrue(pw.pe_info(write(d, "a.dll", make_pe(dll=True)))["is_dll"])
    def test_rejects_i386(self):
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(pw.PEError, "PE32\\+ AMD64, found PE32 i386"):
            pw.check_amd64(write(d, "a.dll", make_pe(0x014C, 0x10B, dll=True)), True)
    def test_rejects_arm64(self):
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(pw.PEError, "ARM64"):
            pw.check_amd64(write(d, "a.dll", make_pe(0xAA64, dll=True)), True)
    def test_rejects_pe32_with_amd64_machine(self):
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(pw.PEError, "found PE32 AMD64"):
            pw.check_amd64(write(d, "a.dll", make_pe(0x8664, 0x10B, dll=True)), True)
    def test_rejects_unknown_machine(self):
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(pw.PEError, "unknown\\(0x1234\\)"):
            pw.check_amd64(write(d, "a.dll", make_pe(0x1234, dll=True)), True)
    def test_rejects_non_pe(self):
        with tempfile.TemporaryDirectory() as d:
            for name, data in (("t.dll", b"hello"), ("e.dll", b""), ("m.dll", b"MZ" + bytes(100)), ("s.dll", make_pe(junk_sig=True))):
                with self.assertRaises(pw.PEError, msg=name): pw.pe_info(write(d, name, data))
    def test_rejects_dll_where_exe_expected_and_vice_versa(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(pw.PEError, "expected an EXE"): pw.check_amd64(write(d, "x.exe", make_pe(dll=True)), False)
            with self.assertRaisesRegex(pw.PEError, "expected a DLL"): pw.check_amd64(write(d, "x.dll", make_pe(dll=False)), True)

class Resolve(unittest.TestCase):
    def test_ships_transitive_non_system_dlls(self):
        with tempfile.TemporaryDirectory() as d:
            exe = write(d, "boostopia.exe", make_pe()); write(d, "libunwind.dll", make_pe(dll=True))
            s, shipped, un = pw.resolve(exe, d, fake_dump({"boostopia.exe": ["KERNEL32.dll", "libunwind.dll"], "libunwind.dll": ["api-ms-win-crt-runtime-l1-1-0.dll"]}))
        self.assertEqual((sorted(shipped), un), (["libunwind.dll"], []))
        self.assertEqual(sorted(s, key=str.lower), ["api-ms-win-crt-runtime-l1-1-0.dll", "KERNEL32.dll"])
    def test_reports_unresolved(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(pw.resolve(write(d, "b.exe", make_pe()), d, fake_dump({"b.exe": ["mystery.dll"]}))[2], ["mystery.dll"])

class Main(unittest.TestCase):
    def run_main(self, exe_pe, dll_pe, imports=None, webview_loader=None):
        d = tempfile.mkdtemp(); self.addCleanup(lambda: __import__("shutil").rmtree(d, ignore_errors=True))
        rt = os.path.join(d, "rt"); os.mkdir(rt)
        exe = write(d, "boostopia.exe", exe_pe); write(rt, "libunwind.dll", dll_pe)
        os.makedirs(os.path.join(d, "web")); write(os.path.join(d, "web"), "index.html", b"<!doctype html><title>fixture</title>")
        pw.objdump = fake_dump(imports or {"boostopia.exe": ["KERNEL32.dll", "libunwind.dll"]})
        old_loader = os.environ.get("BOOSTOPIA_WEBVIEW2_LOADER_DLL")
        if webview_loader:
            loader_path = write(rt, "WebView2Loader.dll", webview_loader)
            os.environ["BOOSTOPIA_WEBVIEW2_LOADER_DLL"] = loader_path
        else:
            os.environ.pop("BOOSTOPIA_WEBVIEW2_LOADER_DLL", None)
        def restore_loader():
            if old_loader is None: os.environ.pop("BOOSTOPIA_WEBVIEW2_LOADER_DLL", None)
            else: os.environ["BOOSTOPIA_WEBVIEW2_LOADER_DLL"] = old_loader
        self.addCleanup(restore_loader)
        cwd = os.getcwd(); os.chdir(d); self.addCleanup(os.chdir, cwd)
        out = os.path.join(d, "dist")
        with contextlib.redirect_stdout(io.StringIO()):
            pw.main(exe, rt, out, "test")
        return os.path.join(out, "Boostopia-test-windows-x64-gnullvm")
    def setUp(self): self._orig = pw.objdump; self.addCleanup(setattr, pw, "objdump", self._orig)
    def test_good_package_records_architecture_and_zip_has_single_root(self):
        pkg = self.run_main(make_pe(), make_pe(dll=True))
        imports = open(os.path.join(pkg, "IMPORTS.txt")).read(); info = open(os.path.join(pkg, "BUILD_INFO.txt")).read()
        for text in (imports, info):
            self.assertIn("boostopia.exe: PE32+ AMD64", text); self.assertIn("libunwind.dll: PE32+ AMD64", text)
        self.assertIn("architecture: PE32+ AMD64", info)
        self.assertEqual(sorted(os.listdir(pkg)), ["BUILD_INFO.txt", "IMPORTS.txt", "SHA256SUMS.txt", "boostopia.exe", "libunwind.dll", "web"])
        self.assertTrue(os.path.isfile(os.path.join(pkg, "web", "index.html")))
        with zipfile.ZipFile(pkg + ".zip") as z:
            roots = {n.split("/")[0] for n in z.namelist()}
        self.assertEqual(roots, {"Boostopia-test-windows-x64-gnullvm"})
    def test_webview2_loader_is_explicitly_shipped(self):
        pkg = self.run_main(make_pe(), make_pe(dll=True), imports={"boostopia.exe": ["KERNEL32.dll", "libunwind.dll", "webview2loader.dll"]}, webview_loader=make_pe(dll=True))
        imports = open(os.path.join(pkg, "IMPORTS.txt")).read()
        self.assertIn("webview2loader.dll: pe32+ amd64", imports.lower())
        self.assertTrue(os.path.isfile(os.path.join(pkg, "webview2loader.dll")))
        with zipfile.ZipFile(pkg + ".zip") as z:
            loader_entries = [n for n in z.namelist() if n.rsplit("/", 1)[-1].lower() == "webview2loader.dll"]
            self.assertEqual(len(loader_entries), 1)
    def test_wrong_arch_dll_aborts_before_any_package(self):
        with self.assertRaises(SystemExit) as c: self.run_main(make_pe(), make_pe(0x014C, 0x10B, dll=True))
        self.assertIn("libunwind.dll", str(c.exception)); self.assertIn("i386", str(c.exception))
    def test_wrong_arch_exe_aborts(self):
        with self.assertRaises(SystemExit) as c: self.run_main(make_pe(0xAA64), make_pe(dll=True))
        self.assertIn("boostopia.exe", str(c.exception)); self.assertIn("ARM64", str(c.exception))
    def test_wrong_arch_package_dir_not_created(self):
        d = None
        try: self.run_main(make_pe(), make_pe(0xAA64, dll=True))
        except SystemExit: pass
        self.assertFalse(any(os.path.exists(p) for p in ["dist"]))

if __name__ == "__main__": unittest.main()
