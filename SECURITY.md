# Security policy

An input method sees everything its user types, so security problems matter
here. Thank you for reporting them responsibly.

## Supported versions

Only the [latest release](https://github.com/farout101/burmify/releases/latest)
gets security fixes. Please update before reporting.

## Reporting a vulnerability

Please **don't open a public issue**. Report it privately on GitHub instead:
[Report a vulnerability](https://github.com/farout101/burmify/security/advisories/new)
(Security tab → "Report a vulnerability").

Please include:

- the platform and version (Linux with IBus or Fcitx 5, Windows, macOS, or the
  web editor);
- what an attacker can do, and the steps to reproduce it;
- whether it is already known publicly.

You'll get a first answer within a week. The fix will be released as soon as
it's ready, and you'll be credited in the release notes unless you'd rather not
be.

## What counts

For example:

- typed text leaking somewhere other than the app it was typed into, including
  password fields;
- learned words or settings readable or writable by other users on the same
  computer;
- a file in the user's Burmify folder, or a crafted dictionary or settings
  file, making the keyboard run code or crash the app it runs in;
- a way to make the package repositories (`burmify.site/repo`) or the
  installers deliver something that isn't from this project.

Wrong suggestions and ordinary crashes are bugs, not security problems: use the
[issue forms](https://github.com/farout101/burmify/issues/new/choose).

## Signing

The apt and dnf repository metadata and the RPMs served through dnf are signed
with the [Burmify repository key](https://burmify.site/repo/burmify.asc). Its
public identity is **Burmify packages (github.com/farout101/burmify)** and its fingerprint is
`804B F84A 904D E698 4493 BE1A 1A7E 4780 97D1 956F`. Existing installations
can continue using a copy that displays the earlier name. Every GitHub release
lists the SHA-256 checksum of each downloadable package in `SHA256SUMS`.
