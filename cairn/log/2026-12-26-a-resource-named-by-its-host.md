---
cairn: log
change: a-resource-named-by-its-host
landed: 2026-12-26
---

# A resource named by its host

`resources = ["imap.fastmail.com", "smtp.fastmail.com"]` was refused when the configuration loaded, `relative URL without a base`: no account could ask Fastmail for a token over IMAP and SMTP, which lists its servers that way.

- The list holds strings, sent as written, on io-oauth's own change. `https://caldav.fastmail.com` no longer goes out with a trailing slash the server did not write.
- Nothing validates an entry: a hostname and a mistyped URL look alike, and the server names the fault itself, `invalid_target`.

Not seen on a live account: that Fastmail takes several resources in one grant, and that Pimalaya's registered client may ask for IMAP.

Capabilities touched: config.
