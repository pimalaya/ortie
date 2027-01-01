---
cairn: log
change: a-google-client-of-your-own
landed: 2027-01-01
---

# A Google client of your own

The README's Google account no longer runs on Pimalaya's application: `client-id` and `client-secret.raw` are blank, under the steps to create a Desktop client in Google's Personal mode and the APIs to enable. The blog post https://blog.pimalaya.org/waiting-for-google/ tells why, published the same day.

- The code does not change: `auth get` still shows the data notice on Pimalaya's client, for the accounts on it and for its return.
- An account on Pimalaya's client works until the client is deleted from the Google project, planned for 2027-01-15.

Not tried: a client made in Personal mode. The README's account was run with a made-up client up to the sign-in link.

Capabilities touched: config, provider-quirks.
