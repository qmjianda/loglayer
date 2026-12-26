import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { DEFAULT_SETTINGS, SettingsProvider, useSettings } from './useSettings';

const STORAGE_KEY = 'loglayer_settings';

function Probe() {
  const { settings, resolvedTheme, isLoaded } = useSettings();
  return (
    <>
      <div data-testid="loaded">{isLoaded ? '1' : '0'}</div>
      <div data-testid="theme">{resolvedTheme}</div>
      <div data-testid="settings">{JSON.stringify(settings)}</div>
    </>
  );
}

function renderSettings() {
  return render(
    <SettingsProvider>
      <Probe />
    </SettingsProvider>,
  );
}

async function loadedSettings() {
  await waitFor(() => expect(screen.getByTestId('loaded').textContent).toBe('1'));
  return JSON.parse(screen.getByTestId('settings').textContent || '{}');
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  document.documentElement.removeAttribute('data-theme');
});

describe('useSettings 持久化边界', () => {
  it('非法 JSON 回退默认设置', async () => {
    localStorage.setItem(STORAGE_KEY, '{bad json');
    renderSettings();

    expect(await loadedSettings()).toEqual(DEFAULT_SETTINGS);
  });

  it('非对象载荷回退默认设置', async () => {
    for (const raw of ['[]', '"text"', 'null', '123']) {
      localStorage.setItem(STORAGE_KEY, raw);
      renderSettings();
      expect(await loadedSettings()).toEqual(DEFAULT_SETTINGS);
      cleanup();
    }
  });

  it('字段类型错误回退默认值，不进入 React state', async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        theme: 'neon',
        fontSize: 'big',
        lineHeight: null,
        showLineNumbers: 'false',
        showWhitespace: 1,
        cacheSizeMB: 'x',
        searchHistoryLimit: 'many',
      }),
    );
    renderSettings();
    const settings = await loadedSettings();

    expect(settings).toEqual(DEFAULT_SETTINGS);
    expect(screen.getByTestId('theme').textContent).toBe('dark');
  });

  it('越界数值按 UI 范围夹取', async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        fontSize: 999,
        lineHeight: 0,
        searchHistoryLimit: 9999,
        cacheSizeMB: 1,
        maxWorkers: 0,
        debugMode: 1,
      }),
    );
    renderSettings();
    const settings = await loadedSettings();

    expect(settings.fontSize).toBe(24);
    expect(settings.lineHeight).toBe(14);
    expect(settings.searchHistoryLimit).toBe(200);
    expect(settings.cacheSizeMB).toBe(128);
    expect(settings.maxWorkers).toBe(1);
    expect(settings.debugMode).toBe(false);
  });

  it('保留合法部分设置并使用默认值补齐', async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ theme: 'light', fontSize: 16, showLineNumbers: false }),
    );
    renderSettings();
    const settings = await loadedSettings();

    expect(settings.theme).toBe('light');
    expect(settings.fontSize).toBe(16);
    expect(settings.showLineNumbers).toBe(false);
    expect(settings.lineHeight).toBe(DEFAULT_SETTINGS.lineHeight);
    expect(screen.getByTestId('theme').textContent).toBe('light');
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
  });
});
