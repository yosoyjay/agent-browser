import { describe, it, expect, beforeAll, afterAll, afterEach } from 'vitest';
import { BrowserManager } from '../src/browser.js';
import { existsSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs';
import path from 'node:path';
import os from 'node:os';

describe('Profile Isolation', () => {
  let browser: BrowserManager;
  const sourceProfile = path.join(os.tmpdir(), 'agent-browser-test-profile-source');
  const savedSession = process.env.AGENT_BROWSER_SESSION;

  beforeAll(() => {
    // Create a minimal source profile directory
    if (existsSync(sourceProfile)) {
      rmSync(sourceProfile, { recursive: true, force: true });
    }
    mkdirSync(sourceProfile, { recursive: true });
    writeFileSync(path.join(sourceProfile, 'test-marker.txt'), 'profile-data');
  });

  afterEach(async () => {
    // Restore env
    if (savedSession === undefined) {
      delete process.env.AGENT_BROWSER_SESSION;
    } else {
      process.env.AGENT_BROWSER_SESSION = savedSession;
    }

    if (browser?.isLaunched()) {
      await browser.close();
    }
  });

  afterAll(() => {
    rmSync(sourceProfile, { recursive: true, force: true });
  });

  it('should copy profile to an isolated directory on launch', async () => {
    const session = `test-iso-${Date.now()}`;
    process.env.AGENT_BROWSER_SESSION = session;
    const isolatedDir = path.join(os.tmpdir(), `agent-browser-profile-${session}`);

    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });

    // Isolated dir should exist with copied content
    expect(existsSync(isolatedDir)).toBe(true);
    expect(existsSync(path.join(isolatedDir, 'test-marker.txt'))).toBe(true);
    expect(readFileSync(path.join(isolatedDir, 'test-marker.txt'), 'utf-8')).toBe('profile-data');

    // Marker file should record the source profile path
    const marker = readFileSync(path.join(isolatedDir, '.agent-browser-source'), 'utf-8');
    expect(marker).toBe(sourceProfile);
  });

  it('should clean up isolated directory on close', async () => {
    const session = `test-cleanup-${Date.now()}`;
    process.env.AGENT_BROWSER_SESSION = session;
    const isolatedDir = path.join(os.tmpdir(), `agent-browser-profile-${session}`);

    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });

    expect(existsSync(isolatedDir)).toBe(true);

    await browser.close();

    expect(existsSync(isolatedDir)).toBe(false);
  });

  it('should skip isolation for setup-auth sessions', async () => {
    process.env.AGENT_BROWSER_SESSION = 'setup-auth';
    const isolatedDir = path.join(os.tmpdir(), 'agent-browser-profile-setup-auth');

    // Clean up in case a previous run left it
    if (existsSync(isolatedDir)) {
      rmSync(isolatedDir, { recursive: true, force: true });
    }

    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });

    // Should NOT have created an isolated copy
    expect(existsSync(isolatedDir)).toBe(false);
    expect(browser.isLaunched()).toBe(true);
  });

  it('should reuse existing copy when source has not changed', async () => {
    const session = `test-reuse-${Date.now()}`;
    process.env.AGENT_BROWSER_SESSION = session;
    const isolatedDir = path.join(os.tmpdir(), `agent-browser-profile-${session}`);

    // First launch -- creates the copy
    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });
    expect(existsSync(isolatedDir)).toBe(true);

    // Close without deleting (simulate re-launch by closing browser first)
    await browser.close();

    // The close() cleans up the isolated dir, so recreate it to simulate
    // a scenario where the dir already exists (e.g., from a crashed session).
    // We'll manually create the dir with correct marker to test skip-copy logic.
    mkdirSync(isolatedDir, { recursive: true });
    writeFileSync(path.join(isolatedDir, '.agent-browser-source'), sourceProfile);
    writeFileSync(path.join(isolatedDir, 'sentinel.txt'), 'should-survive');
    // Set isolatedDir mtime to be newer than source so needsCopy is false
    const futureTime = Date.now() / 1000 + 60;
    const { utimesSync } = await import('node:fs');
    utimesSync(isolatedDir, futureTime, futureTime);

    // Second launch -- should reuse the existing copy
    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });

    // Sentinel file should still be there (copy was skipped)
    expect(existsSync(path.join(isolatedDir, 'sentinel.txt'))).toBe(true);
  });

  it('should re-copy when source profile is newer', async () => {
    const session = `test-recopy-${Date.now()}`;
    process.env.AGENT_BROWSER_SESSION = session;
    const isolatedDir = path.join(os.tmpdir(), `agent-browser-profile-${session}`);

    // Pre-create an isolated dir with a correct marker but older mtime
    mkdirSync(isolatedDir, { recursive: true });
    writeFileSync(path.join(isolatedDir, '.agent-browser-source'), sourceProfile);
    writeFileSync(path.join(isolatedDir, 'stale-file.txt'), 'old-data');

    // Make the isolated dir older than the source profile
    const pastTime = Date.now() / 1000 - 3600;
    const { utimesSync } = await import('node:fs');
    utimesSync(isolatedDir, pastTime, pastTime);

    // Touch the source profile to make it newer
    const now = Date.now() / 1000;
    utimesSync(sourceProfile, now, now);

    browser = new BrowserManager();
    await browser.launch({ headless: true, profile: sourceProfile });

    // Stale file should be gone (dir was replaced)
    expect(existsSync(path.join(isolatedDir, 'stale-file.txt'))).toBe(false);
    // Fresh copy should have the source content
    expect(existsSync(path.join(isolatedDir, 'test-marker.txt'))).toBe(true);
  });
});
