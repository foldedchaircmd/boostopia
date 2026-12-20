# Native Redline UI integration

This branch ports the approved Redline direction into the Win32 owner-drawn application while preserving the existing native page implementations and worker/journal lifecycle.

## Included in this slice

- Five primary destinations: Overview, Profiles, Tweaks, Benchmarks and Settings.
- Utilities and Quick Access popup menus for the remaining native pages and common actions.
- Context-aware dock actions and A/B/X/Y labels.
- XInput polling while the window is active, with D-pad navigation, A to activate, B to go back, X/Y for the current page's mapped actions.
- Keyboard navigation: arrow keys and Tab move focus, Enter activates, Escape goes back, 1-5 select primary tabs, U opens Utilities and Q opens Quick Access.
- Short launch-specific sidebar and Overview copy, selected as a pair and avoiding an immediate repeat.
- Typography presets, motion presets, reduced-motion support and a short red/cream page transition.
- Existing theme, accent, density, sound, window size, mascot and reversible optimization actions remain in place.

## Safety and scope

- The branch does not replace the native diagnostics, worker, journal, exact-undo or shutdown-restore systems.
- Menu actions call existing native actions rather than demo handlers.
- The full seasonal calendar scheduler, the 694-line dialogue library, and a cinematic shutdown sequence are not included in this slice. The shutdown/restore handshake remains unchanged apart from cleaning up the new UI timers.
- Gamepad behavior is implemented through XInput but still requires testing with a physical controller on Windows.
- The native Windows build and runtime must pass the repository CI and a real Windows smoke test before release.

## Verification status

The branch was created from the exact source commit recorded by the supplied Windows build metadata. This document records implementation scope, not a claim that the native application has already been compiled or run successfully.
