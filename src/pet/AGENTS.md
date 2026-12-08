# Pet model instructions

- Read [the model contract](README.md) before changing any caller.
- Keep Win32, rendering, storage, and real-time clock reads out of this module.
  Callers provide timestamps from a single monotonic epoch.
- Exercise the contract with synthetic actions and time.
  Assert the screen outcome, gesture result, or timer demand without inspecting the representation of model state.
- Keep the outward interface in the README and Rustdoc and restrict visibility to existing consumers.
