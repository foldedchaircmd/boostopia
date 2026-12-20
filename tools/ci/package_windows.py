
#!/usr/bin/env python3
"""Inspect the PE import table of boostopia.exe, ship every NON-system imported DLL found in the pinned llvm-mingw runtime,
fail if any non-system import cannot be resolved, then write IMPORTS.txt, BUILD_INFO.txt, SHA256SUMS.txt and a portable ZIP + sidecar.
Every shipped file (the EXE and each DLL) must be PE32+ (optional-header magic 0x20B) with machine AMD64 (0x8664); any other
architecture (i386, ARM64, PE32, non-PE) aborts packaging. The architecture is recorded in IMPORTS.txt and BUILD_INFO.txt.
Usage: package_windows.py <exe> <runtime-bin-dir> <out-dir> <label>   (reads LLVM_MINGW_INFO, BOOSTOPIA_LIBUNWIND_DLL from env)"""
import hashlib, os, re, shutil, struct, subprocess, sys, zipfile

MACHINES = {0x014C: "i386", 0x8664: "AMD64", 0xAA64: "ARM64", 0x01C4: "ARMNT"}
class PEError(Exception): pass

def pe_info(path):
    """Parse the PE headers in pure Python. Returns {'machine','format','is_dll'}. Raises PEError for anything that is not a valid PE."""
    with open(path, "rb") as f:
        head = f.read(64)
        if len(head) < 64 or head[:2] != b"MZ": raise PEError("%s: not a PE file (no MZ header)" % os.path.basename(path))
        off = struct.unpack_from("<I", head, 0x3C)[0]
        f.seek(off); b = f.read(24 + 2)
        if len(b) < 26 or b[:4] != b"PE\0\0": raise PEError("%s: not a PE file (no PE signature)" % os.path.basename(path))
        machine, _, _, _, _, _, chars = struct.unpack_from("<HHIIIHH", b, 4)
        magic = struct.unpack_from("<H", b, 24)[0]
    fmt = {0x20B: "PE32+", 0x10B: "PE32"}.get(magic, "unknown(0x%X)" % magic)
    return {"machine": MACHINES.get(machine, "unknown(0x%04X)" % machine), "format": fmt, "is_dll": bool(chars & 0x2000)}

def check_amd64(path, want_dll):
    """Reject anything that is not a PE32+ AMD64 image of the expected kind (EXE vs DLL)."""
    i = pe_info(path); n = os.path.basename(path)
    if i["format"] != "PE32+" or i["machine"] != "AMD64": raise PEError("%s: expected PE32+ AMD64, found %s %s" % (n, i["format"], i["machine"]))
    if i["is_dll"] != want_dll: raise PEError("%s: expected %s, found %s" % (n, "a DLL" if want_dll else "an EXE", "a DLL" if i["is_dll"] else "an EXE"))
    return i

SYSTEM = {n.lower() for n in """kernel32.dll kernelbase.dll user32.dll gdi32.dll advapi32.dll shell32.dll ole32.dll oleaut32.dll ntdll.dll ucrtbase.dll
msvcrt.dll comctl32.dll comdlg32.dll dwmapi.dll shlwapi.dll version.dll winmm.dll uxtheme.dll wevtapi.dll pdh.dll psapi.dll rpcrt4.dll
sechost.dll bcrypt.dll bcryptprimitives.dll crypt32.dll userenv.dll setupapi.dll wtsapi32.dll netapi32.dll imm32.dll ws2_32.dll secur32.dll shcore.dll
win32u.dll gdi32full.dll msimg32.dll propsys.dll wintrust.dll cfgmgr32.dll powrprof.dll""".split()}

def dll_names(text): return re.findall(r"^\s*DLL Name:\s*(\S+)", text, re.M | re.I)
def is_system(name): n = name.lower(); return n in SYSTEM or n.startswith(("api-ms-win-", "ext-ms-win-"))
def objdump(path): return subprocess.run(["x86_64-w64-mingw32-objdump", "-p", path], check=True, capture_output=True, text=True).stdout
def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
def find_ci(d, name):
    for f in os.listdir(d):
        if f.lower() == name.lower(): return os.path.join(d, f)

def resolve(exe, runtime_dir, dump=objdump):
    system, shipped, unresolved, seen, queue = [], {}, [], set(), [exe]
    while queue:
        for n in dll_names(dump(queue.pop())):
            if n.lower() in seen: continue
            seen.add(n.lower())
            if is_system(n): system.append(n); continue
            p = find_ci(runtime_dir, n)
            if p: shipped[n] = p; queue.append(p)
            else: unresolved.append(n)
    return sorted(system, key=str.lower), shipped, sorted(unresolved, key=str.lower)

def run(cmd, env=None):
    try: return subprocess.run(cmd, capture_output=True, text=True, env=env).stdout.strip()
    except OSError as e: return "unavailable: %s" % e

def main(exe, runtime_dir, out, label):
    try: check_amd64(exe, False)
    except PEError as e: sys.exit("ERROR: %s" % e)
    system, shipped, unresolved, = resolve(exe, runtime_dir, objdump)
    if unresolved: sys.exit("ERROR: non-system imports not found in the pinned runtime (extend SYSTEM list if they are Windows DLLs): %s" % ", ".join(unresolved))
    webview_loader = os.environ.get("BOOSTOPIA_WEBVIEW2_LOADER_DLL")
    if webview_loader:
        if not os.path.isfile(webview_loader): sys.exit("ERROR: BOOSTOPIA_WEBVIEW2_LOADER_DLL does not exist: %s" % webview_loader)
        existing_loader = next((name for name in shipped if name.lower() == "webview2loader.dll"), None)
        shipped[existing_loader or "WebView2Loader.dll"] = webview_loader
    lib = os.environ.get("BOOSTOPIA_LIBUNWIND_DLL")
    for n, p in shipped.items():
        if n.lower() == "libunwind.dll" and lib and sha(p) != sha(lib): sys.exit("ERROR: shipped libunwind.dll differs from BOOSTOPIA_LIBUNWIND_DLL used for linking")
    arch = {"boostopia.exe": "PE32+ AMD64"}
    for n, p in shipped.items():
        try: i = check_amd64(p, True)
        except PEError as e: sys.exit("ERROR: wrong-architecture or invalid bundled DLL: %s" % e)
        arch[n] = "%s %s" % (i["format"], i["machine"])
    if not any(n.lower() == "libunwind.dll" for n in shipped): print("NOTE: exe does not import libunwind.dll; none shipped")
    pkg = os.path.join(out, "Boostopia-%s-windows-x64-gnullvm" % label); shutil.rmtree(pkg, ignore_errors=True); os.makedirs(pkg)
    shutil.copy(exe, os.path.join(pkg, "boostopia.exe"))
    web_source = os.path.join(os.getcwd(), "web")
    if not os.path.isfile(os.path.join(web_source, "index.html")): sys.exit("ERROR: supplied Redline UI web/index.html is missing")
    shutil.copytree(web_source, os.path.join(pkg, "web"))
    for n, p in shipped.items(): shutil.copy(p, os.path.join(pkg, n))
    with open(os.path.join(pkg, "IMPORTS.txt"), "w") as f:
        f.write("Architecture (all shipped files verified PE32+ AMD64):\n" + "".join("  %s: %s\n" % (n, arch[n]) for n in sorted(arch, key=str.lower)) + "Shipped (non-system):\n" + "".join("  %s\n" % n for n in sorted(shipped)) + "System (not shipped):\n" + "".join("  %s\n" % n for n in system))
    info = {}
    p = os.environ.get("LLVM_MINGW_INFO")
    if p and os.path.exists(p): info = dict(l.strip().split("=", 1) for l in open(p) if "=" in l)
    hdr = [l for l in objdump(exe).splitlines() if re.search(r"Magic|Subsystem", l)]
    lock = sha("Cargo.lock") if os.path.exists("Cargo.lock") else "n/a"
    with open(os.path.join(pkg, "BUILD_INFO.txt"), "w") as f:
        f.write("commit: %s\nbuilt_utc: %s\n" % (os.environ.get("GITHUB_SHA", run(["git", "rev-parse", "HEAD"])), run(["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"])))
        f.write("cargo_lock_sha256: %s\ntarget: x86_64-pc-windows-gnullvm\narchitecture: PE32+ AMD64 (exe and every bundled DLL verified)\n--- rustc ---\n%s\n--- cargo ---\n%s\n" % (lock, run(["rustc", "-Vv"]), run(["cargo", "-V"])))
        f.write("shipped_file_architectures:\n" + "".join("  %s: %s\n" % (n, arch[n]) for n in sorted(arch, key=str.lower)))
        f.write("--- llvm-mingw ---\n" + "".join("%s: %s\n" % kv for kv in info.items()))
        f.write("clang: %s\nobjdump: %s\n--- pe headers ---\n%s\n" % (run(["clang", "--version"]).split("\n")[0], run(["x86_64-w64-mingw32-objdump", "--version"]).split("\n")[0], "\n".join(hdr)))
        f.write("\nVERIFICATION STATUS: cross-built on a GitHub-hosted Linux runner. Native Windows runtime: UNVERIFIED.\n")
    files = sorted(os.path.relpath(os.path.join(root, name), pkg) for root, _, names in os.walk(pkg) for name in names if os.path.relpath(os.path.join(root, name), pkg) != "SHA256SUMS.txt")
    with open(os.path.join(pkg, "SHA256SUMS.txt"), "w") as f: f.writelines("%s  %s\n" % (sha(os.path.join(pkg, x)), x) for x in files)
    zp = pkg + ".zip"
    with zipfile.ZipFile(zp, "w", zipfile.ZIP_DEFLATED) as z:
        for x in sorted(files + ["SHA256SUMS.txt"]): z.write(os.path.join(pkg, x), os.path.join(os.path.basename(pkg), x))
    with open(zp + ".sha256", "w") as f: f.write("%s  %s\n" % (sha(zp), os.path.basename(zp)))
    print(open(os.path.join(pkg, "IMPORTS.txt")).read()); print(open(os.path.join(pkg, "SHA256SUMS.txt")).read()); print("zip:", zp, sha(zp))

if __name__ == "__main__":
    if len(sys.argv) != 5: sys.exit(__doc__)
    main(*sys.argv[1:])
