#!/bin/sh
set -eu

SOURCE_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
DLL_PATH=${BOOSTOPIA_LIBUNWIND_DLL:-"$SOURCE_DIR/../libunwind.dll"}
TARGET=x86_64-pc-windows-gnullvm

for tool in python3 x86_64-w64-mingw32-objdump x86_64-w64-mingw32-dlltool clang; do
    command -v "$tool" >/dev/null 2>&1 || {
        echo "Required Windows cross-build tool not found: $tool" >&2
        exit 1
    }
done
if [ ! -f "$DLL_PATH" ]; then
    echo "Matching runtime DLL not found: $DLL_PATH" >&2
    echo "Set BOOSTOPIA_LIBUNWIND_DLL to the package's libunwind.dll." >&2
    exit 1
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT HUP INT TERM
mkdir -p "$TMP/bin" "$TMP/lib"

python3 - "$DLL_PATH" "$TMP/lib/libunwind.def" <<'PY'
import subprocess
import sys

output = subprocess.check_output(
    ["x86_64-w64-mingw32-objdump", "-p", sys.argv[1]], text=True
)
try:
    names_section = output.split("[Ordinal/Name Pointer] Table", 1)[1]
    names_section = names_section.split("The Function Table", 1)[0]
except IndexError as exc:
    raise SystemExit("Could not read the DLL export table") from exc
names = []
for line in names_section.splitlines():
    fields = line.split()
    if len(fields) >= 2 and fields[0].startswith("["):
        names.append(fields[-1])
if not names:
    raise SystemExit("The DLL export table contained no named exports")
with open(sys.argv[2], "w", encoding="ascii") as definition:
    definition.write("LIBRARY libunwind.dll\nEXPORTS\n")
    for name in names:
        definition.write(f"    {name}\n")
print(f"Import definition generated from {len(names)} libunwind exports")
PY

x86_64-w64-mingw32-dlltool \
    --dllname libunwind.dll \
    --input-def "$TMP/lib/libunwind.def" \
    --output-lib "$TMP/lib/libunwind.dll.a" \
    --machine i386:x86-64

cat > "$TMP/bin/x86_64-w64-mingw32-clang" <<'WRAPPER'
#!/bin/sh
exec clang --target=x86_64-w64-windows-gnu -fuse-ld=lld -L"$BOOSTOPIA_IMPORT_LIB_DIR" "$@"
WRAPPER
chmod +x "$TMP/bin/x86_64-w64-mingw32-clang"
BOOSTOPIA_IMPORT_LIB_DIR="$TMP/lib" PATH="$TMP/bin:$PATH" \
    cargo build --release --locked --target "$TARGET"
