# Security

Report vulnerabilities **in private**, through GitHub: [Report a vulnerability](https://github.com/waldirjunior/apk-runtime/security/advisories/new) (Security tab). Do not open a public issue or pull request for them.

Say which commit, which Mac and macOS version, and how to reproduce it. Do not include secrets or anyone's personal data.

This is an experiment maintained without a promised response time. There are no releases: only `main` is fixed.

**Scope.** The sandbox separates apps from each other and from your files. It was not designed to contain hostile code, apps can read the clipboard and reach the network, and you should only run APKs you trust. Those limits are [documented](README.md#what-works-and-what-does-not). A way for an app to get past what the README says it cannot do is a vulnerability.
