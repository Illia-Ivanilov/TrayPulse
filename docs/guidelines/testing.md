# Testing guidelines

- Test against the acceptance criteria in the spec; name tests after the requirement ID (e.g. `fn fr_2_1_stopwatch_resumes_after_pause()`).
- The coder writes the tests for a task and commits them together with the code. Use plain `cargo test`: unit tests in `#[cfg(test)]` modules, integration tests in `tests/`, doc tests for public examples.
- Pure logic is tested directly. Code that talks to the OS (Win32, WinRT, drivers, files) sits behind a trait or function argument, so tests pass fake data (a battery of 15 %, a missing sensor, a failing read). Real hardware is never needed to pass the suite.
- Time is passed in (`Instant` or a clock argument), never read inside the logic being tested: no sleeping in tests.
- Tests must be deterministic: no network, no shared state, no dependence on this machine's hardware.
- A bug fix starts with a failing test that reproduces it.
- Never delete or weaken a test to get green; if a test is wrong, say why.
- Before a commit: the check command from `CLAUDE.md` must pass.
