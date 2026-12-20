# Native Redline UI integration

This branch implements the supplied Boostopia Redline Preflight v7.4 visual direction in the existing Rust + Win32/GDI application. The browser prototype is the design reference; the Windows application remains native and does not embed the HTML through a WebView.

## Integrated native UI

- Replaced the former shell layout with a single-row branded header, five primary destinations, page-level masthead, expanded workspace, and fixed bottom command dock.
- Added Persona-inspired clipped panel geometry, diagonal accent strips, the Redline ink/paper/crimson palette, and a lightweight halftone/background treatment.
- Kept all eleven native page destinations and their real data/handlers, with five primary tabs and Utilities/Quick Access drawers for the remaining pages and contextual actions.
- Implemented in-window Utilities and Quick Access drawers, click-away dismissal, close controls, Escape handling, and drawer-aware keyboard/controller focus.
- Added responsive header/navigation behavior for compact client widths and adjusted the workspace/dock geometry.
- Reworked Settings into six native categories: Interface, Sound, Motion, Mascot, Behavior, and Customize.
- Added local greeting preview using the existing paired launch-copy selector.
- Added Redline, Christmas, Halloween, and Thanksgiving seasonal accents; automatic local Windows calendar selection; manual override; and US/Canada Thanksgiving calendar selection.
- Retained the native mascot resource as an optional visual element rather than replacing the brand mark.
- Kept transition motion subordinate to Reduced Motion and avoided adding a continuous particle loop.

## Native page mapping

| Prototype destination | Native page / action path |
| --- | --- |
| Overview | Native overview and local telemetry |
| Profiles | Native game library, cover art, and game actions |
| Tweaks | Native reversible tweaks and change journal handlers |
| Benchmarks | Native Black Box / PresentMon |
| Settings | Native settings page with six categories |
| Utilities drawer | Maintenance, Startup, Hardware, Journal & Safety, Crash Center, Settings, Appearance |
| Quick Access drawer | Boost/Restore, Mark Lag, Benchmarks, Journal, Utilities |
| Appearance | Native theme, accent, seasonal calendar, typography, motion, density, mascot and window-size controls |

## Safety and preserved foundations

- No HTML wrapper, external browser launch, or WebView was added.
- Existing diagnostics, game/session workers, change journal, exact-undo logic, and shutdown restoration path remain in the application.
- Existing native action handlers are used for optimization and settings controls; no demo optimization engine or placeholder telemetry was added.
- All system changes remain explicit and use the existing journal-aware worker/action paths.
- Seasonal calendar detection is local-only; it uses the Windows local date and makes no network request.
- UI animation is intentionally cosmetic and must not delay the restoration lifecycle.

## Remaining prototype parity and release gates

- The prototype's full 694-entry dialogue library is not yet ported; the native build continues to use its smaller paired greeting/tagline set.
- The prototype's cinematic shutdown presentation is not included. Any future work here must remain subordinate to the shutdown/restore handshake and must never delay restoration.
- The full HTML interaction and responsive QA matrix has not yet been repeated against a real native Windows runtime.
- Physical XInput controller behavior, different Windows DPI scales, windowed/maximized/fullscreen modes, and the complete restore/exit paths still require real Windows smoke testing.

## Verification status

Automated Linux library tests and the Windows x64 cross-build are run through GitHub Actions for the draft pull request. Check the PR's current Actions run for its latest result. A successful cross-build is not proof of a successful real Windows desktop runtime test.

This document describes the implemented scope and outstanding gates; it is not a release approval.
