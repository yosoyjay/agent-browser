---
'agent-browser': minor
---

## Corporate authentication (Azure AD / Entra ID)

Add support for accessing internal websites protected by Azure AD Conditional Access policies, which reject Playwright's bundled Chromium because it lacks device compliance signals.

### New commands

- **`setup-auth [url]`** -- One-command setup for corporate auth. Detects Edge or Chrome (asks user to choose if both are installed), creates a dedicated browser profile, saves config, and opens an interactive login window. After setup, all commands automatically use the corporate profile with no extra flags.

- **`auth <url>`** -- Interactive login for AAD-protected sites. Opens a headed browser, navigates to the target URL, waits for the user to complete login + MFA, and saves cookies to a persistent `--profile` directory.

### New CLI flags

- **`--channel <name>`** -- Use a system-installed browser (`msedge`, `chrome`, `msedge-beta`, `chrome-dev`, etc.) instead of bundled Chromium. Passed to Playwright as the browser channel.

### Profile isolation

Sessions automatically copy the source profile to an isolated temp directory on launch, avoiding Chromium's one-process-per-profile lock. Multiple concurrent sessions can share the same auth cookies. The `setup-auth` session writes directly to the source profile; all other sessions get independent copies that are refreshed when the source is newer.

### Browser support

`setup-auth` supports both Edge and Chrome:
- **Edge**: Recommended on managed devices. Carries device compliance signals (SSO extension, device enrollment, certificates) for Conditional Access. WAM broker is disabled during setup so cookies flow through the browser-based OAuth path.
- **Chrome**: Works for standard AAD login. No WAM broker, so no `--disable-features` flags needed. Good alternative when Edge is not installed.

If only one browser is installed, `setup-auth` auto-selects it. If both are found, the user must specify `--channel`.

### Files changed

- `cli/src/flags.rs` -- `--channel` flag with env var `AGENT_BROWSER_CHANNEL`
- `cli/src/config.rs` -- Config persistence, browser detection (Edge + Chrome, all platforms)
- `cli/src/commands.rs` -- `auth` and `setup-auth` command parsing
- `cli/src/main.rs` -- `setup-auth` flow, daemon lifecycle for auth sessions
- `cli/src/connection.rs` -- Propagate profile/channel env vars to daemon (Unix + Windows)
- `src/types.ts` -- `AuthCommand` interface
- `src/protocol.ts` -- Auth command validation
- `src/actions.ts` -- Auth handler (AAD redirect detection, login wait)
- `src/browser.ts` -- Profile isolation, `relaunchHeaded()`, profile copy logic
- `test/profile-isolation.test.ts` -- Integration tests for profile copy, cleanup, relaunch
