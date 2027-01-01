---
cairn: delta
change: a-google-client-of-your-own
---

# Delta: config, provider-quirks

## ADDED Requirements

## MODIFIED Requirements

### Requirement: One sample configuration, the provider accounts in the README (config)
The sentence on the blocks becomes: Each block SHALL hold the client, the endpoints, the redirection, the resources and the scopes the provider needs, on Pimalaya's application, but at Google, where `client-id` and `client-secret.raw` SHALL be blank under the steps to create a client of the user's own in Google's Personal mode, with the `mail.google.com`, `calendar`, `contacts` and `tasks` scopes; and storage commands written with `pass` as the example (`pass show ortie/<name>`, `pass insert -m -f ortie/<name>`).

### Requirement: Current Google endpoints (provider-quirks)
From "Google publishes no `registration_endpoint`" to the CardDAV scope becomes: Google publishes no `registration_endpoint`, and lets 100 users at most, over a project's whole life, sign in with an application it has not verified: the README's account takes a Desktop client of the user's own, created in Personal mode, which signs in the account that created it alone, with no verification, no cap, no unverified-app warning and no 7-day expiry. The APIs it reaches SHALL be enabled in its project. Its scopes are `https://mail.google.com/` (Gmail, IMAP and SMTP), the whole `calendar` (the Calendar API and CalDAV), `contacts` (the People API) and `tasks`; CardDAV takes `carddav`. The last sentence becomes: A client in a project of the External type has its refresh tokens expire after 7 days while its consent screen stays in testing.

## REMOVED Requirements
