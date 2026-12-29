# 002 · Per-user background process

**Decision** A per-user executable owns League integration, configuration, the tray and the overlay. It runs in the interactive user session without Windows service registration.

Closing the desktop can release its rendering resources while the HUD stays connected. This requires two IPC channels, a single-instance guard and version-compatible distribution of three binaries.

Test snapshot recovery, manual and automatic window closure, service restart and coordinated shutdown. Measure the combined cost of all active processes.
