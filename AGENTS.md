# Repository instructions

These instructions apply throughout CargoPets.

## Start here

- Read [README.md](README.md), [PLAN.md](PLAN.md), and any applicable nested `AGENTS.md` before editing.
- Inspect Git status and read the relevant contracts and tests.
  For caller-only changes, use the contract of an unaffected dependency as described in [Module boundaries](#module-boundaries).
- Follow the [milestone workflow](docs/agent-workflows/codex-milestone-workflow.md) to plan work and hand it off.
- Follow the [documentation rules](docs/agent-workflows/codex-documentation-rules.md) and select checks from the [validation workflow](docs/agent-workflows/codex-validation-workflow.md).
- Preserve unrelated work and existing behavior unless the task changes the contract.

## Rust and Cargo

- Use Rust 2024 and the current stable toolchain through the [validation commands](docs/agent-workflows/codex-validation-workflow.md#cargo-commands).
- Change the edition or adopt nightly only when explicitly requested.
- If the project adopts a minimum supported Rust version (MSRV), declare it in `package.rust-version`, document it in the README, and verify builds and tests on that version.
- Treat `Cargo.toml` as the source for package settings, dependencies, and features.
- Keep `Cargo.lock` in Git, update it through Cargo with dependency changes, and review the resulting version changes.
- Use `--locked` for routine build, test, and dependency checks.
- Add a dependency or enable a Cargo feature for a concrete need.
  Check its maintenance, license, known vulnerabilities, and toolchain compatibility.
- Keep credentials, private configuration, and personal data out of source, examples, fixtures, logs, and reports.

## Module boundaries

- Keep a single Cargo package with explicit Rust module boundaries.
  Follow the dependency direction and ownership map in [src/README.md](src/README.md) when adding modules or expanding an interface.
- Give each architectural module directory a local `AGENTS.md` and `README.md`.
  List the module in its parent README, follow all applicable ancestor rules, and use the local instructions for module-specific rules.
- Use the module README as the starting point for caller work.
  It lists the outward API, inputs, outputs, side effects, and extension points.
  Read the dependency implementation when changing its behavior, investigating a defect, or resolving an unclear contract.
- Document exported symbols, including crate-internal module exports, with Rustdoc, the Rust equivalent of KDoc.
  Keep the nearest README and Rustdoc current in the same change, review visibility against the declared contract, and run the [documented Rustdoc check](docs/agent-workflows/codex-validation-workflow.md#cargo-commands).
- Keep data flow one-way.
  Platform input becomes model actions, state changes in the model, and platform effects consume the resulting view.
  Keep operating-system, rendering, and localization dependencies out of the model.
  Translate model events into user-facing text in the adapter and check the resulting captions in Windows tests.
- Apply SOLID through focused module and type responsibilities, composition, and narrow interfaces.
  Avoid types that coordinate unrelated concerns and introduce traits only for a real boundary with interchangeable behavior.
  Review module dependencies and the size of the outward API when extending a component.
- Use the [desktop design system](src/windows/menu/README.md#дизайн-система) when adding settings controls.
  Keep the design tokens and their documented roles in sync and verify mouse and keyboard behavior on Windows.
- Open the main settings window and show the pet on manual launch.
  Windows login uses `--autostart` to show only the pet and tray icon.
  Check both new and repeated launches and migrate only this copy's legacy Run command.
  Keep the pet running when the main window closes, and keep the pet menu Settings page limited to size, hide, and restart.
- Keep the main settings window resizable, with DPI-aware layout, scrolling, and keyboard navigation at narrow sizes.
  Exercise controls in both one- and two-column layouts when the window changes.
  Keep mouse scrolling independent of keyboard focus and verify that it cannot change settings values.
  Leave the rendered settings window untouched when a wheel gesture cannot move the viewport.
- Use visible taskbar tops as desktop supports under the same geometry rules as window tops.
  The jump command uses an in-place jump when no destination is reachable and waits for landing when issued midair.

## Implementation and tests

- Use rustfmt and address Clippy findings.
  Scope any lint exception to the affected item and explain its rationale.
- Prefer concrete types and the narrowest visibility.
  Use enums for finite states, `Option` for absence, and borrowed inputs when the function needs no ownership.
- Use `Result` for recoverable failures.
  Propagate errors with `?` and add actionable context at the relevant boundary.
  Reserve panics, `unwrap`, and `expect` for tests and justified invariants.
- Use safe Rust by default.
  Keep required `unsafe` blocks small and explain the upheld invariants in `// SAFETY:` comments.
  Document caller obligations for public unsafe APIs.

### Behavioral tests

- Follow the [testing policy](docs/testing.md).
  Cover new or changed logic with focused tests of observable contracts at the narrowest meaningful boundary.
  Keep tests valid across refactors that preserve those contracts.
- Write scenarios with a starting condition, an action, and an independently derived expected outcome.
  Place unit tests in `#[cfg(test)]` modules and integration tests in `tests/`.
- For bug fixes, verify that a regression test fails for the expected reason before the fix and passes afterward.
  Record the reproduction, verified subset, and remaining gap when the required boundary is unavailable.
- Source-text assertions, private state inspection, internal call order, and screenshot comparison are prohibited as evidence of behavior unless the observed detail is itself an explicit contract.
  Derive expectations from requirements, independent fixtures, or simple examples.
- Control input, time, and external services.
  Keep tests independent of execution order, arbitrary sleeps, shared mutable state, and live infrastructure.
- Review the actual cases executed and any skips before claiming coverage.
  Preserve meaningful failing tests and their assertions while investigating a defect.

## Runtime resource use

- Keep the desktop pet event-driven.
  When idle, wait for operating system messages or the next behavior deadline without periodic input polling, animation timers, or recurring redraws.
- Schedule frame updates only while handling input or playing a reaction.
  Use individual deadlines for random reactions, break reminders, and speech dismissal.
  Reuse rendering resources and update the window only when its position or visible frame changes.
- Default the shared inactivity pause for break reminders to enabled with a 15-minute timeout.
  Persist the toggle and timeout independently and keep the session lock and suspend pause in both modes.
- Keep random reactions silent and give stretch and eye reminders independent settings and active-use countdowns.
  Verify countdowns and simultaneous reminders with synthetic time through the model interface.
- Limit all New Year controls, hats and events to December 15 through January 15 inclusive in local time.
  Default the single seasonal checkbox in the main settings to checked for profiles without a saved choice and preserve the choice across seasons.
  Verify the initial check mark and the saved state by reopening the panel with an isolated profile.
  Before January 1 a random reaction may show a silent countdown bubble.
  Trigger snow on all screens once after ten minutes without input in an active session, independently of the reminder pause.
  Also offer the same chase immediately through the seasonal Snowfall action and verify that the next automatic run still requires ten minutes without input.
  Keep the gift and the eight-guest party manual, with chimes and Esc cancellation scoped to the party.
  Draw the party directly over the desktop, with a transparent background and click-through effects.
  Verify date boundaries, interruptions and contacts with synthetic time, and check that the real paw holds the glass throughout the toast.
- Use a user-configurable inactivity timeout for both countdowns and send at most one Windows notification for each displayed reminder when system notifications are enabled.
  Keep the pet's reminder visible independently of the notification setting and verify timing and delivery with synthetic events.
- Keep runtime dependencies and assets limited to what the application needs.
  For changes to input, rendering, or scheduling, check idle CPU time and working-set memory in a representative Windows run and record the conditions in [PLAN.md](PLAN.md).
- Keep animation phases, frame requirements, anchors, and contact landmarks in the [animation catalog](assets/animation-catalog.json).
  Draw all eight appearances and props procedurally with Rust and tiny-skia, using the same timed poses and contact geometry.
  Default to the newly drawn giraffe for new profiles and unknown choices.
  Verify selection, legibility, transparent margins, anchors and motion at display scales using the [animation guide](docs/animation-assets.md).
- Record serious application and platform failures, panics, native exceptions, and detected GUI stalls in the [local diagnostic journal](src/windows/diagnostics/README.md).
  Keep the current and previous logs beside the executable, each at most 128 KiB.
  Store safe operation identifiers and numeric error details without raw messages, input data, personal paths, or routine activity.
  Treat logging as best effort, keep the stall detector parked during ordinary waits, and test fault records, rotation, and repeat suppression.

## Windows installation

- Publish the Windows x64 graphical installer and ZIP through the [release workflow](docs/releases.md) on `vA.B.C` tags.
  Keep the setup asset name aligned with the README download URL and verify installation, updates, and graphical uninstall before publication.
  Verify the installer registers CargoPets in Windows Apps and the portable ZIP runs directly after extraction.
  Derive the published executable and installer versions from the tag and verify the Windows version resources before publishing.
- Keep installation per user, with the application in a stable location and a shortcut in the system-provided desktop directory.
  Keep graphical updates of registered installations in their existing directories and verify that a different requested path cannot leave a second registered copy behind.
  Embed the shared icon in the executable and verify installation, updates, and shortcut launch in disposable directories.
  Use the shared application icon for branding in the installer and the public README. Check that wizard images preserve the icon's proportions.
- Check for app updates once per launch and on demand through the published release of the official repository.
  Verify the selected installer against release metadata before execution, and apply it only after the running copy closes.
  Update the launched copy in place and preserve the registration of any separately installed copy.

## Documentation ownership

- Keep application and installer copy in the [localization catalog](docs/localization.md), including any application-authored error details shown to users.
  The build resolves keys and checks Rust format arguments, and Windows tests exercise the resulting text and controls.
  Keep protocol identifiers, file names, and system or dependency error details under their existing ownership.
- Ship complete translations for each supported language with English fallback for unsupported Windows UI languages.
  Let users choose the language at installation and in the main settings, and preserve the saved choice during updates.
- Keep the personal noncommercial use terms in English in [LICENSE](LICENSE), including the allowance for private local modifications and the restrictions on commercial use and redistribution.
  Keep the license notice and link near the top of the README so repository visitors see the restriction before the installation instructions.
  Keep the README summary and Cargo license file declaration aligned with the license, and verify that the license is included in Cargo's package file list when licensing or packaging changes.
- Write this file, any nested `AGENTS.md`, the agent workflows, and [PLAN.md](PLAN.md) in English.
- Write project documentation, rustdoc, and production comments in technical Russian.
  Preserve identifiers, flags, and established API terms.
- Record every new lasting project constraint in this root file in the same change.
  State its scope, enforcement or verification, and any relevant rationale or exceptions.
  Revise the existing rule and its linked instructions when a constraint changes.
- Update the owner of every changed contract in the same change, including the README for setup and usage and rustdoc for public APIs.
- Keep both root READMEs focused on people installing and using the app.
  Lead with the application's purpose and a verified installation path, then cover current controls and support.
  Keep contributor validation commands in the validation workflow.
- Refer to the desktop pet without naming its species in public copy or UI translations.
  Keep platform requirements, preview assets, and download claims aligned with the checkout and published artifacts.
- Keep task progress, verification results, blockers, and handoff in [PLAN.md](PLAN.md).
  Keep reusable project facts in the document that owns them.

## Validation and handoff

- Use `dev` for development and `main` as the default branch for integration through pull requests.
  Prevent force pushes and deletion on both branches, including for administrators.
  Verify the default branch and protection settings on GitHub when changing them.
- The main agent owns scope, the live plan, integration, validation, and handoff.
  When delegating scans or diagnostics, keep that work read-only and verify its findings against the checkout.
- Review the final diff and report the checks that ran, their outcomes, and any remaining gaps.
- Create commits only at the user's explicit request.
  Include live task state in a commit only if the user requests it.

## References

- [Rust Style Guide](https://doc.rust-lang.org/stable/style-guide/)
- [The Cargo Book](https://doc.rust-lang.org/cargo/)
- [Clippy](https://doc.rust-lang.org/clippy/)
- [Rust API Guidelines for documentation](https://rust-lang.github.io/api-guidelines/documentation.html)
