---
cairn: log
change: every-wait-has-a-deadline
landed: 2026-12-26
---

# Every wait has a deadline

The audit before the merge had a token endpoint accept the connection and never answer the TLS handshake: `token show` waited for ever, and with it the program running it for a password, where 3.1.0 failed after a minute. The connect, the handshake and each write now wait one minute at most, as a read did.

Capabilities touched: auth.
