# One-time GitHub setup (private repository)
1. github.com -> New repository -> **Private**, no README/.gitignore/license.
2. Unzip the repo package into a new folder (its root is this project: `Cargo.toml`, `.github/`, `src/`) and run:
       git init -b main && git add -A
       git update-index --chmod=+x tools/build-windows.sh tools/ci/install-llvm-mingw.sh tools/ci/package_windows.py
       git ls-files -s tools/build-windows.sh tools/ci/install-llvm-mingw.sh tools/ci/package_windows.py     # each line must start with 100755
       git commit -m "V12.1.4.1 baseline"
       git remote add origin git@github.com:<you>/boostopia.git && git push -u origin main
   The `update-index` step matters when you unzip on Windows (ZIP execute bits are not applied there, so Git would record 100644). The workflow
   fails early with a clear message if any of those three files is not 100755. The workflow itself runs the scripts through `sh`, so execution
   does not depend on the mode.
3. Repo -> Settings -> Actions -> General: leave "Workflow permissions" on **Read repository contents**. No secrets, tokens or API keys are needed or used for the toolchain download (the public upstream API is called unauthenticated).
4. Repo -> Actions -> **windows-build** -> *Run workflow* (manual dispatch) any time.
5. On success open the run -> Artifacts -> `boostopia-windows-x64-gnullvm` (ZIP + `.sha256`). Artifacts are visible only to repo members; they contain no source.
6. The llvm-mingw archive SHA-256 is already pinned in `tools/toolchain.env` (verified, see CHANGELOG V12.1.4.1). Do not edit it unless you change the tag/asset and re-verify.
7. If a step fails, send me that step's log text. Do not edit `tools/build-windows.sh` blindly.
Cost: Free plan = 2,000 Actions minutes/month for private repos; a run should use roughly 10-20 minutes (estimate, unmeasured).
Hardening (optional): pin `actions/checkout` and `actions/upload-artifact` to commit SHAs; they are tag-pinned (`@v4`) because SHAs could not be verified here.
**Status: the workflow has NEVER RUN.** Nothing above is a passed result.
