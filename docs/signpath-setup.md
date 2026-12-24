# Free Open-Source Code Signing (SignPath Foundation)

Windows SmartScreen warns on unsigned executables (`SiftTab-Setup.exe` and `sifttab.exe`).
Because **SiftTab** is open source under `MIT OR Apache-2.0`, you can apply for free code signing via **SignPath Foundation**:

1. Apply at https://signpath.org/ with the public GitHub repo `https://github.com/Muhamde21/sifttab`.
2. Ensure all releases are built transparently from source via `.github/workflows/release.yml` (already configured).
3. Once approved, add the `SIGNPATH_API_TOKEN` repository secret in GitHub Settings → Secrets and enable the `signpath/github-action-submit-signing-request` step before uploading `SiftTab-Setup.exe` and `sifttab.exe`.
