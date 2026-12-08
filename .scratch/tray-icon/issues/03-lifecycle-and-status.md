# How should the tray follow and report the shared SLS server?

Label: wayfinder:grilling
Type: grilling
Status: open
Parent: ../map.md
Blocked by: 01

## Question

Should the tray appear with the server automatically or be launched separately? Compare a server
with an integrated UI event loop against an independent desktop companion observing existing
discovery and HTTP contracts. Determine duplicate prevention, desktop/headless behavior, and the
tray's behavior when the server stops, restarts, or cannot be verified.

Define what green means: the discovered server's current boot identity is verified ready, rather
than merely having a discovery file or a live process. Distinguish server state from job state.
Choose whether the displayed SLS version identifies the tray package or the running server, with
an explicit rule for a mixed-version installation. Do not invent healthy status on an error.

Use the existing CLI's discover-only status operation and ADR-0006 as context. Preserve headless
CLI and server use.

## Comments

The user confirmed "Yes, follow the server's lifetime" in response to automatic appearance whenever
SLS starts its local server in a desktop session, disappearing when the server stops, with headless
use preserved. This settles the desired behavior; it does not require the tray and server to share
a process. An automatically launched companion remains an architectural option.
