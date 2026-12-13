# Security Policy

## Reporting a vulnerability

Please **do not** open a public issue for security problems.
Instead, use GitHub's private vulnerability reporting:
<https://github.com/sudu-mahaththaya/rust-book/security/advisories/new>
(or email the maintainer via the GitHub profile).

You can expect an acknowledgment within a few days.

## Scope notes

RustBook runs fully offline after installation: it makes no network requests
at runtime. Attack surface is mainly (a) the install/data-fetch scripts,
which download the Piper binary, voices, and book sources over HTTPS from
pinned upstream URLs, and (b) parsing of local HTML files from the installed
library/rustdoc. Please report anything that breaks those assumptions.
