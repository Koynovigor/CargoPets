# Source instructions

- Start with the [repository rules](../AGENTS.md) and [source architecture](README.md).
- Keep composition in `main.rs`, state transitions in `pet`, and the Windows entry points and effects in `windows`.
  Extend the nearest owning module and preserve the declared dependency direction.
- Add a child README and AGENTS file when introducing an architectural module directory.
  Update the parent architecture index and the public contract in the same change.
- Review every visibility change against the owning README and generate Rustdoc with private items.
  Use the dependency README and Rustdoc for caller-only changes.
