# Authentication Patterns

Login flows, session persistence, OAuth, 2FA, and authenticated browsing.

**Related**: [session-management.md](session-management.md) for state persistence details, [SKILL.md](../SKILL.md) for quick start.

## Contents

- [Basic Login Flow](#basic-login-flow)
- [Saving Authentication State](#saving-authentication-state)
- [Restoring Authentication](#restoring-authentication)
- [Azure AD / Corporate SSO](#azure-ad--corporate-sso)
- [AIP-Protected PDFs](#aip-protected-pdfs-microsoft-purview--azure-information-protection)
- [OAuth / SSO Flows](#oauth--sso-flows)
- [Two-Factor Authentication](#two-factor-authentication)
- [HTTP Basic Auth](#http-basic-auth)
- [Cookie-Based Auth](#cookie-based-auth)
- [Token Refresh Handling](#token-refresh-handling)
- [Security Best Practices](#security-best-practices)

## Basic Login Flow

```bash
# Navigate to login page
agent-browser open https://app.example.com/login
agent-browser wait --load networkidle

# Get form elements
agent-browser snapshot -i
# Output: @e1 [input type="email"], @e2 [input type="password"], @e3 [button] "Sign In"

# Fill credentials
agent-browser fill @e1 "user@example.com"
agent-browser fill @e2 "password123"

# Submit
agent-browser click @e3
agent-browser wait --load networkidle

# Verify login succeeded
agent-browser get url  # Should be dashboard, not login
```

## Saving Authentication State

After logging in, save state for reuse:

```bash
# Login first (see above)
agent-browser open https://app.example.com/login
agent-browser snapshot -i
agent-browser fill @e1 "user@example.com"
agent-browser fill @e2 "password123"
agent-browser click @e3
agent-browser wait --url "**/dashboard"

# Save authenticated state
agent-browser state save ./auth-state.json
```

## Restoring Authentication

Skip login by loading saved state:

```bash
# Load saved auth state
agent-browser state load ./auth-state.json

# Navigate directly to protected page
agent-browser open https://app.example.com/dashboard

# Verify authenticated
agent-browser snapshot -i
```

## Azure AD / Corporate SSO

For internal websites protected by Azure AD (Entra ID), use the `auth` command with a persistent profile. This handles the interactive login (including MFA) once, then all subsequent commands run headless with cached cookies.

### One-time interactive login

```bash
# Opens a headed browser, navigates to the URL, detects AAD redirect
# User completes login + MFA in the browser window
agent-browser --profile ~/.corp-profile auth https://internal.example.com

# With Edge for better AAD SSO on corporate devices
agent-browser --channel msedge --profile ~/.corp-profile auth https://internal.example.com
```

The `auth` command automatically:
1. Launches a headed browser (relaunches if currently headless)
2. Navigates to the target URL
3. Detects redirect to `login.microsoftonline.com` and prints the URL
4. Waits for login + MFA completion (default timeout: 120 seconds)
5. Confirms authentication and returns the final URL

> **Note**: On managed/corporate devices, AAD Conditional Access policies may reject logins from Playwright's bundled Chromium because it lacks device compliance signals. Use `setup-auth` instead -- it automatically detects Edge or Chrome with the correct device enrollment and SSO extensions.

### Headless use after login

```bash
# Cached AAD cookies enable silent SSO -- no login prompt
agent-browser --profile ~/.corp-profile open https://internal.example.com
agent-browser snapshot -i
```

### Session lifecycle

- **ESTSAUTHPERSISTENT** cookie lasts up to 90 days (rolling window, renewed on use)
- Site-specific session cookies vary (hours to days)
- When auth expires, re-run the `auth` command
- If already authenticated (no AAD redirect), `auth` returns immediately

### Environment variables for scripted use

```bash
export AGENT_BROWSER_CHANNEL=msedge
export AGENT_BROWSER_PROFILE=~/.corp-profile
agent-browser open https://internal.example.com
agent-browser snapshot -i
```

### Managed devices (browser profile)

On managed/corporate devices, AAD Conditional Access policies may reject logins from Playwright's bundled Chromium because it lacks device compliance signals (SSO extension, device enrollment, certificates). Use `setup-auth` to set up a dedicated browser profile with Edge or Chrome:

```bash
# Set up with Chrome
agent-browser setup-auth --channel chrome https://internal.example.com

# Or with Edge (recommended on managed devices for Conditional Access)
agent-browser setup-auth --channel msedge https://internal.example.com

# If only one browser is installed, --channel is optional
agent-browser setup-auth https://internal.example.com

# After setup, all commands automatically use the configured browser with corporate auth
agent-browser open https://internal.example.com
agent-browser snapshot -i
```

The `setup-auth` command:
1. Detects your Edge or Chrome installation (if both are found, asks you to choose with `--channel`)
2. Creates a dedicated profile directory (e.g., `~/.agent-browser/edge-profile` or `~/.agent-browser/chrome-profile`)
3. Saves configuration to `~/.agent-browser/config.json`
4. Opens the browser in a dedicated `setup-auth` session for interactive login

The saved configuration persists in `~/.agent-browser/config.json`. No additional flags are needed for subsequent commands.

### Concurrent authenticated sessions

After `setup-auth`, multiple sessions can use the same auth profile simultaneously. Each session automatically copies the source profile to an isolated temp directory, avoiding Chromium's one-process-per-profile restriction:

```bash
# Run setup-auth once
agent-browser setup-auth https://internal.example.com

# Launch multiple concurrent sessions -- each gets its own profile copy
agent-browser --session scrape1 open https://site-a.internal.com &
agent-browser --session scrape2 open https://site-b.internal.com &
wait

# Both sessions have independent browser instances with shared auth cookies
agent-browser --session scrape1 snapshot -i
agent-browser --session scrape2 snapshot -i
```

How it works:
- `setup-auth` writes directly to the dedicated profile (e.g., `~/.agent-browser/edge-profile` or `~/.agent-browser/chrome-profile`)
- All other sessions copy the source to `$TMPDIR/agent-browser-profile-{session}` before launching
- Copies are refreshed automatically when the source profile is newer (e.g., after re-running `setup-auth`)
- Isolated profile directories are cleaned up when the session closes

#### Manual setup (alternative)

For manual control, use Edge's profile directory directly. Edge must be closed when agent-browser uses its profile (Chromium enforces exclusive profile locking).

```bash
# Find your Edge profile directory name
ls ~/Library/Application\ Support/Microsoft\ Edge/ | grep -E "^(Default|Profile)"
# Example output: Default, Profile 3

# Or inspect profile names in Edge's Local State
cat ~/Library/Application\ Support/Microsoft\ Edge/Local\ State | python3 -c "
import json, sys
data = json.load(sys.stdin)
for name, info in data.get('profile', {}).get('info_cache', {}).items():
    print(f'{name}: {info.get(\"name\", \"unnamed\")}')"

# Close Edge, then run interactive auth with the real profile
agent-browser --channel msedge \
  --profile "~/Library/Application Support/Microsoft Edge" \
  --args "--profile-directory=Profile 3" \
  auth https://internal.example.com

# Headless access after auth
agent-browser --channel msedge \
  --profile "~/Library/Application Support/Microsoft Edge" \
  --args "--profile-directory=Profile 3" \
  open https://internal.example.com
agent-browser snapshot -i
```

`--profile` maps to Chromium's `--user-data-dir` (the parent directory). To select a specific sub-directory (e.g., `Default`, `Profile 3`), pass it via `--args`.

## AIP-Protected PDFs (Microsoft Purview / Azure Information Protection)

AIP/MIP-protected PDFs use a separate in-viewer decryption layer that is independent of AAD web cookies. Even with `setup-auth` completed, opening an AIP PDF will show a "Sign in to open this file" dialog the first time. This dialog runs inside Edge's native PDF viewer and does **not** expose DOM elements -- `snapshot -i` returns nothing, and `click`/`find` commands cannot target the Sign In button.

### Workflow

```bash
# Prerequisite: setup-auth must be completed first
agent-browser setup-auth https://login.microsoftonline.com

# Open the protected PDF using the setup-auth session
agent-browser --session setup-auth open "file:///path/to/protected.pdf"
agent-browser --session setup-auth wait 3000
agent-browser --session setup-auth screenshot

# Check the screenshot:
# - If "Sign in to open this file" dialog appears, the user must
#   click Sign In manually in the headed browser window and complete
#   any MFA prompts. Wait for the PDF content to render.
# - If the PDF renders directly, auth was cached from a prior session.

# Once PDF is visible, extract text via clipboard
agent-browser --session setup-auth press "Meta+a"   # Select all
agent-browser --session setup-auth wait 500
agent-browser --session setup-auth press "Meta+c"   # Copy

# Read from clipboard (macOS)
pbpaste > extracted_text.txt
```

### Session persistence

After the first manual sign-in, subsequent AIP PDFs opened in the same `setup-auth` session do not require re-authentication. The AIP decryption token is cached for the duration of the Edge session.

```bash
# Second PDF -- opens immediately, no sign-in prompt
agent-browser --session setup-auth open "file:///path/to/another.pdf"
agent-browser --session setup-auth wait 3000
agent-browser --session setup-auth press "Meta+a"
agent-browser --session setup-auth wait 500
agent-browser --session setup-auth press "Meta+c"
```

### Limitations and workarounds

| Issue | Workaround |
|---|---|
| `snapshot -i` returns no elements | Use keyboard shortcuts (`Meta+a`, `Meta+c`, `press PageDown`) |
| `scroll down` does not work | Use `press PageDown` or `press End` to navigate pages |
| `get text body` returns empty | Use clipboard: `Meta+a` + `Meta+c`, then `pbpaste` |
| Sign-in dialog not clickable | User must manually click Sign In in the headed browser |
| `--allow-file-access` flag | Not needed when using `--session setup-auth` (Edge profile handles file access) |

### Troubleshooting

- **PDF shows "Sign in" on every open**: The `setup-auth` session may have been closed. Reopen it and sign in again.
- **Clipboard is empty after copy**: The PDF may still be loading. Increase the wait time after opening.
- **Multi-page extraction**: `Meta+a` + `Meta+c` captures all pages at once. No need to navigate page by page.

## OAuth / SSO Flows

For OAuth redirects:

```bash
# Start OAuth flow
agent-browser open https://app.example.com/auth/google

# Handle redirects automatically
agent-browser wait --url "**/accounts.google.com**"
agent-browser snapshot -i

# Fill Google credentials
agent-browser fill @e1 "user@gmail.com"
agent-browser click @e2  # Next button
agent-browser wait 2000
agent-browser snapshot -i
agent-browser fill @e3 "password"
agent-browser click @e4  # Sign in

# Wait for redirect back
agent-browser wait --url "**/app.example.com**"
agent-browser state save ./oauth-state.json
```

## Two-Factor Authentication

Handle 2FA with manual intervention:

```bash
# Login with credentials
agent-browser open https://app.example.com/login --headed  # Show browser
agent-browser snapshot -i
agent-browser fill @e1 "user@example.com"
agent-browser fill @e2 "password123"
agent-browser click @e3

# Wait for user to complete 2FA manually
echo "Complete 2FA in the browser window..."
agent-browser wait --url "**/dashboard" --timeout 120000

# Save state after 2FA
agent-browser state save ./2fa-state.json
```

## HTTP Basic Auth

For sites using HTTP Basic Authentication:

```bash
# Set credentials before navigation
agent-browser set credentials username password

# Navigate to protected resource
agent-browser open https://protected.example.com/api
```

## Cookie-Based Auth

Manually set authentication cookies:

```bash
# Set auth cookie
agent-browser cookies set session_token "abc123xyz"

# Navigate to protected page
agent-browser open https://app.example.com/dashboard
```

## Token Refresh Handling

For sessions with expiring tokens:

```bash
#!/bin/bash
# Wrapper that handles token refresh

STATE_FILE="./auth-state.json"

# Try loading existing state
if [[ -f "$STATE_FILE" ]]; then
    agent-browser state load "$STATE_FILE"
    agent-browser open https://app.example.com/dashboard

    # Check if session is still valid
    URL=$(agent-browser get url)
    if [[ "$URL" == *"/login"* ]]; then
        echo "Session expired, re-authenticating..."
        # Perform fresh login
        agent-browser snapshot -i
        agent-browser fill @e1 "$USERNAME"
        agent-browser fill @e2 "$PASSWORD"
        agent-browser click @e3
        agent-browser wait --url "**/dashboard"
        agent-browser state save "$STATE_FILE"
    fi
else
    # First-time login
    agent-browser open https://app.example.com/login
    # ... login flow ...
fi
```

## Security Best Practices

1. **Never commit state files** - They contain session tokens
   ```bash
   echo "*.auth-state.json" >> .gitignore
   ```

2. **Use environment variables for credentials**
   ```bash
   agent-browser fill @e1 "$APP_USERNAME"
   agent-browser fill @e2 "$APP_PASSWORD"
   ```

3. **Clean up after automation**
   ```bash
   agent-browser cookies clear
   rm -f ./auth-state.json
   ```

4. **Use short-lived sessions for CI/CD**
   ```bash
   # Don't persist state in CI
   agent-browser open https://app.example.com/login
   # ... login and perform actions ...
   agent-browser close  # Session ends, nothing persisted
   ```
