# Windows adapter instructions

- Read [the platform contract](README.md) and [the model contract](../pet/README.md) before changing the adapter.
- Keep Win32 calls, explicit operating-system effects, and resource ownership in this module.
  Translate input into model actions before applying the resulting view.
- Keep rendering and user preferences private to the adapter unless the source architecture explicitly documents a new caller.
  Review each new Win32 unsafe block against its documented lifetime and thread invariants.
- For input, timing, and rendering changes, verify the release binary on Windows and measure idle CPU time and working-set memory.
  When altering a sprite or pose, verify per-pixel alpha, common registration, and the reaction in the Windows window.
