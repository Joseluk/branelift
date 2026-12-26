# Security policy

Fixes go to `main` and into the next release. Only the latest [release](https://github.com/Joseluk/branelift/releases) is supported.

Please report vulnerabilities privately, not in a public issue:
[open a private report](https://github.com/Joseluk/branelift/security/advisories/new). Include the version or commit, your operating system, target architecture, and the smallest CLIF, ISLE, or Blood program that shows the problem. We answer in the report, fix it there with you, and credit you in the advisory if you like.

Miscompilation of verified IR, a verifier soundness bypass, a W^X page-permission violation in `branelift-jit-mem`, or a crash, hang, or unbounded memory allocation triggered through the public Blood or C11 API counts as a vulnerability.
