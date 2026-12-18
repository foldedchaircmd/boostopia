# Reproducible Windows build (target: x86_64-pc-windows-gnullvm)

**Status: pipeline written in V12.1.4, hardened in V12.1.4.1; NEVER RUN YET. Nothing here is a verified result until a GitHub Actions run has passed.**
Source of truth: `.github/workflows/windows-build.yml` + `tools/toolchain.env` (pins: Rust `1.100.1`, llvm-mingw `20260616`, archive SHA-256 `534b92e067b22a6b4441f48ae9240a3341b17825d04d577eab0cf85c44b4deda`).

## IMPORTANT: Linux library tests need an explicit target
`.cargo/config.toml` defaults to `x86_64-pc-windows-gnullvm`, so a plain `cargo test --lib` tries to build Windows tests. Use:

    cargo +1.100.1 test --lib --locked --target x86_64-unknown-linux-gnu      # expect 123 passed (not yet confirmed)

(Earlier docs said plain `cargo test --lib`; that was incorrect for this repository.)

## Windows build (what CI does; reproduce locally on Linux x86_64 with the same pins)
    rustup toolchain install 1.100.1 --profile minimal --target x86_64-pc-windows-gnullvm
    sudo apt-get install binutils-mingw-w64-x86-64        # GNU objdump: tools/build-windows.sh parses GNU export-table format
    sh tools/ci/install-llvm-mingw.sh ~/llvm-mingw /tmp/llvm-mingw.info   # no token; verifies the archive against the pinned SHA-256 (fails closed)
    mkdir -p ~/shim && ln -sf /usr/bin/x86_64-w64-mingw32-objdump ~/shim/
    export PATH=~/shim:~/llvm-mingw/bin:$PATH RUSTUP_TOOLCHAIN=1.100.1
    export BOOSTOPIA_LIBUNWIND_DLL=~/llvm-mingw/x86_64-w64-mingw32/bin/libunwind.dll LLVM_MINGW_INFO=/tmp/llvm-mingw.info
    cargo check --locked --bin boostopia --target x86_64-pc-windows-gnullvm
    sh tools/build-windows.sh                               # unchanged locked release build (invoked via sh; mode-independent)
    python3 tools/ci/package_windows.py target/x86_64-pc-windows-gnullvm/release/boostopia.exe ~/llvm-mingw/x86_64-w64-mingw32/bin dist local

`package_windows.py` inspects the PE import table, ships every non-system import found in the llvm-mingw runtime (fails on any
unresolved non-system import), and writes `IMPORTS.txt`, `BUILD_INFO.txt` (exact versions), `SHA256SUMS.txt`, the ZIP and its `.sha256`.

## Script checks (also run by CI before the build; need only python3 and sh)
    sh -n tools/build-windows.sh && sh -n tools/ci/install-llvm-mingw.sh && sh -n tools/toolchain.env
    python3 -m py_compile tools/ci/package_windows.py tools/ci/test_package_windows.py
    python3 -m unittest discover -s tools/ci -p 'test_*.py' -v      # 14 packager tests (synthetic PE headers)

## Architecture gate (V12.1.4.1)
`package_windows.py` parses PE headers itself and requires `boostopia.exe` and every bundled DLL to be **PE32+ / AMD64** (and EXE-vs-DLL as expected); i386, ARM64, ARMNT, PE32 or non-PE files abort packaging. Architectures are listed in `IMPORTS.txt` and `BUILD_INFO.txt`. Limitation: ARM64EC images also report machine AMD64, so this check cannot tell them apart; the runtime is only taken from `x86_64-w64-mingw32/bin`.

## Toolchain download trust
The pin lives in `tools/toolchain.env` and is REQUIRED. The installer compares the downloaded archive to it and aborts on mismatch, on an empty/malformed pin, or on a missing asset. It also cross-checks GitHub's recorded asset digest when the unauthenticated public API answers; if the API is rate-limited it warns and relies on the pin. No `GITHUB_TOKEN` or other credential is sent to upstream.

## Known risks the first CI run will settle (not assumed to work)
1. Rust 1.100.1 / llvm-mingw asset `llvm-mingw-20260616-ucrt-ubuntu-22.04-x86_64.tar.xz` must exist upstream (CI lists assets if not).
2. `build-windows.sh` calls plain `clang --target=x86_64-w64-windows-gnu`; llvm-mingw's clang must find its mingw sysroot for that triple.
3. `build.rs` needs `x86_64-w64-mingw32-windres` (llvm-mingw provides it).
4. llvm-objdump output differs from GNU objdump, hence the apt `binutils-mingw-w64-x86-64` shim for objdump only.
Cross-compilation is not native runtime verification: Windows runtime stays UNVERIFIED until tested on a real PC.
