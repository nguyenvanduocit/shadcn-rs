**FIXED** — `listener.rs:350–375`, `recognizer.rs:268–275`. A queued `Reopen` leaves `opening` false until the previous microphone has been dropped. If `Slow` arrives first, closure waits for the worker’s acknowledgement after the autorelease pool drains (`listener.rs:341–344`). An opening still in progress at the watchdog deadline falls under ADR-0061 rule 12 (`183–185`).

**IMPORTANT regressions:** none.

Static verification only. The project review skill was unavailable. No audio, permission, recognition or test operations were performed.