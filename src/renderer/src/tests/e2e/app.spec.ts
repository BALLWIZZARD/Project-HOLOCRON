import { test, expect } from '@playwright/test';

test.describe('Project Holocron E2E', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
  });

  test('loads dashboard', async ({ page }) => {
    await expect(page.locator('h1')).toContainText('Dashboard');
    await expect(page.locator('text=Total Evidence')).toBeVisible();
    await expect(page.locator('text=Hashed')).toBeVisible();
  });

  test('navigates to evidence workspace', async ({ page }) => {
    await page.click('nav >> text=Workspace / Evidence');
    await expect(page.locator('h1')).toContainText('Hashing & Signing');
  });

  test('navigates to timeline', async ({ page }) => {
    await page.click('nav >> text=Timeline & Gaps');
    await expect(page.locator('h1')).toContainText('Timeline & Gaps');
  });

  test('navigates to redaction', async ({ page }) => {
    await page.click('nav >> text=Privacy Redactor');
    await expect(page.locator('h1')).toContainText('Privacy Redactor');
  });

  test('navigates to dossier', async ({ page }) => {
    await page.click('nav >> text=Export Dossier');
    await expect(page.locator('h1')).toContainText('Export Dossier');
  });

  test('navigates to verify', async ({ page }) => {
    await page.click('nav >> text=Verify Integrity');
    await expect(page.locator('h1')).toContainText('Verify Integrity');
  });

  test('navigates to settings', async ({ page }) => {
    await page.click('nav >> text=Settings');
    await expect(page.locator('h1')).toContainText('Settings');
  });

  test('collapses sidebar', async ({ page }) => {
    await page.click('button[aria-label="Collapse sidebar"]');
    await expect(page.locator('.sidebar')).toHaveClass(/collapsed/);
  });

  test('toggles theme', async ({ page }) => {
    await page.click('button[aria-label="Switch to light mode"]');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  });
});