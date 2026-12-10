# Windows diagnostics instructions

- Follow the [Windows adapter rules](../AGENTS.md).
- Keep records local, bounded, and limited to serious failures and stalls.
- Pass static operation identifiers and numeric error details instead of user data or formatted error messages.
- Keep diagnostics best-effort and keep the watchdog parked during user waits.
