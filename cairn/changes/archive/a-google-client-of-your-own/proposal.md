---
cairn: change
id: a-google-client-of-your-own
status: landed
created: 2026-12-31
---

# A Google client of your own

## Why

The README's Google account runs on Pimalaya's Desktop client since 3.1.0. The plan was to have it verified together with the Android app, but each needs a yearly security assessment of its own, and the project cannot afford both now, in time nor in money (owner, 2026-12-31). The Android app goes first. Google wants every client of a project ready when it is submitted (support.google.com/cloud/answer/13463817), so the Desktop client leaves the project, planned for 2027-01-15, until the command-line tools have a review of their own.

A side effect of the wait: on 2026-12-31 the project had reached the 100 users Google allows an application it has not verified, over its whole life (support.google.com/cloud/answer/15549945), so by that rule nobody new can sign in with it before the verification.

Another shared client, in another project, would meet the same cap. Google's Personal mode has none: the project signs in the one account that created it, with no verification, no cap, no warning and no 7-day expiry, and gives a Desktop client in one step (support.google.com/cloud/answer/15544987).

## What

- The README's Google account leaves `client-id` and `client-secret.raw` blank, under the steps to create a client in Personal mode and the APIs to enable.
- It says when an account on Pimalaya's client stops working and what to do.
- The code does not change: the disclosure `auth get` shows on Pimalaya's client stays, for the accounts still on it and for the client's return.

## Out of scope

- The Microsoft and Fastmail accounts, which keep Pimalaya's clients.
