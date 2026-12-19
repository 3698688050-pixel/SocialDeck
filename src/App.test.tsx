import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { FakeBridge } from './test/FakeBridge';

async function openSettings(bridge: FakeBridge) {
  render(<App bridge={bridge} />);
  const button = await screen.findByRole('button', { name: '设置' });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  await screen.findByRole('heading', { name: '设置', level: 1 });
  await waitFor(() => expect(screen.getByRole('radio', { name: /跟随系统/ })).toBeEnabled());
  return button;
}

function settingsRegion() {
  return within(screen.getByRole('main'));
}

beforeEach(() => {
  document.documentElement.dataset.theme = 'system';
});

describe('设置页面', () => {
  it('loads the saved theme, options and active platform', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);

    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(screen.getByRole('radio', { name: /深色/ })).toBeChecked();
    expect(screen.getByRole('radio', { name: /浅色/ })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: /跟随系统/ })).not.toBeChecked();
    expect(screen.getByText('当前')).toBeInTheDocument();
    expect(screen.getByText('官方网页管理')).toBeInTheDocument();
    expect(bridge.calls).toContain('open_settings');
    expect(settingsRegion().getByRole('button', { name: /返回当前平台/ })).toBeEnabled();
  });

  it('applies and saves a new theme immediately', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    fireEvent.click(screen.getByRole('radio', { name: /浅色/ }));

    await waitFor(() => expect(bridge.preferences.theme).toBe('light'));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
    expect(screen.getByRole('radio', { name: /浅色/ })).toBeChecked();
    expect(screen.getByRole('radio', { name: /深色/ })).not.toBeChecked();
    expect(screen.getByText('设置已保存')).toBeInTheDocument();
    expect(bridge.calls).toContain('save_preferences:light');
    expect(screen.getByRole('radio', { name: /跟随系统/ })).toBeEnabled();
  });

  it('reverts the preview and reports an error when saving fails, then allows retry', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    bridge.fail.savePreferences = true;
    fireEvent.click(screen.getByRole('radio', { name: /浅色/ }));

    await waitFor(() =>
      expect(settingsRegion().getByRole('alert')).toHaveTextContent(
        '保存失败，已恢复原主题。请重试。',
      ),
    );
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(screen.getByRole('radio', { name: /深色/ })).toBeChecked();
    expect(bridge.preferences.theme).toBe('dark');

    bridge.fail.savePreferences = false;
    fireEvent.click(screen.getByRole('radio', { name: /浅色/ }));
    await waitFor(() => expect(bridge.preferences.theme).toBe('light'));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(settingsRegion().getByRole('status')).toHaveTextContent('设置已保存');
  });

  it('returns to the active platform when the back button is used', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    fireEvent.click(screen.getByRole('button', { name: /返回当前平台/ }));

    await waitFor(() =>
      expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument(),
    );
    expect(bridge.calls).toContain('close_settings');
    expect(screen.getByRole('button', { name: '设置' })).toHaveAttribute('aria-pressed', 'false');
    expect(screen.getByRole('button', { name: 'WhatsApp' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('lets the manager close settings and switch platform from the rail', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    fireEvent.click(screen.getByRole('button', { name: 'X' }));

    await waitFor(() =>
      expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument(),
    );
    expect(bridge.calls).toContain('select_site:x');
    expect(bridge.calls).not.toContain('close_settings');
    expect(screen.getByRole('button', { name: 'X' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '设置' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('reports an open failure and allows another attempt', async () => {
    const bridge = new FakeBridge();
    render(<App bridge={bridge} />);
    const button = await screen.findByRole('button', { name: '设置' });
    await waitFor(() => expect(button).toBeEnabled());
    bridge.fail.openSettings = true;
    fireEvent.click(button);

    await waitFor(() => expect(screen.getByText('无法打开设置，请重试。')).toBeInTheDocument());
    expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument();
    expect(button).toBeEnabled();

    bridge.fail.openSettings = false;
    fireEvent.click(button);
    await screen.findByRole('heading', { name: '设置', level: 1 });
    expect(screen.queryByText('无法打开设置，请重试。')).not.toBeInTheDocument();
  });

  it('shows a load error and recovers after retry without changing the saved theme', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'light' };
    bridge.fail.getPreferences = true;
    render(<App bridge={bridge} />);
    const button = await screen.findByRole('button', { name: '设置' });
    await waitFor(() => expect(button).toBeEnabled());
    fireEvent.click(button);
    await screen.findByRole('heading', { name: '设置', level: 1 });

    await waitFor(() =>
      expect(settingsRegion().getByRole('alert')).toHaveTextContent('无法读取本地设置，请重试。'),
    );
    expect(screen.getByRole('radio', { name: /浅色/ })).toBeDisabled();
    expect(screen.getByRole('radio', { name: /深色/ })).toBeDisabled();

    bridge.fail.getPreferences = false;
    fireEvent.click(screen.getByRole('button', { name: /重新读取/ }));
    await waitFor(() => expect(screen.getByRole('radio', { name: /浅色/ })).toBeEnabled());
    expect(screen.getByRole('radio', { name: /浅色/ })).toBeChecked();
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(bridge.calls.some((call) => call.startsWith('save_preferences:'))).toBe(false);
  });

  it('stays open and displays an error when closing fails', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    bridge.fail.closeSettings = true;
    fireEvent.click(screen.getByRole('button', { name: /返回当前平台/ }));

    await waitFor(() =>
      expect(settingsRegion().getByRole('alert')).toHaveTextContent('暂时无法返回，请重试。'),
    );
    expect(screen.getByRole('heading', { name: '设置', level: 1 })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /返回当前平台/ })).toBeEnabled();

    bridge.fail.closeSettings = false;
    fireEvent.click(screen.getByRole('button', { name: /返回当前平台/ }));
    await waitFor(() =>
      expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument(),
    );
  });
});

describe('侧栏状态', () => {
  it('uses the initial theme from connect without another settings request', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'light' };
    render(<App bridge={bridge} />);
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
    expect(bridge.calls).toEqual(['connect']);
  });

  it('keeps active highlighted while target loads, then retries only the target', async () => {
    const bridge = new FakeBridge();
    render(<App bridge={bridge} />);
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'WhatsApp' })).toHaveAttribute(
        'aria-pressed',
        'true',
      ),
    );
    act(() => bridge.push({ active: 'whatsapp', target: 'x', phase: 'loading', host: '' }));
    expect(screen.getByRole('button', { name: 'WhatsApp' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'X' })).toHaveAttribute('aria-pressed', 'false');
    expect(screen.getByText('加载中')).toBeInTheDocument();

    act(() =>
      bridge.push({
        active: 'x',
        target: 'x',
        phase: 'failed',
        host: 'x.com',
        blocked: 'accounts.google.com',
        saved: false,
      }),
    );
    await screen.findByText('加载失败');
    expect(screen.getByText(/已拦截 · accounts\.google\.com/)).toBeInTheDocument();
    expect(screen.getByText('未保存选择')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /重试/ }));
    expect(bridge.calls).toContain('retry_site:x');
    expect(screen.getByRole('button', { name: '设置' })).toBeEnabled();
  });

  it('shows unresponsive state as retryable warning and retries target site', async () => {
    const bridge = new FakeBridge();
    render(<App bridge={bridge} />);
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'WhatsApp' })).toHaveAttribute(
        'aria-pressed',
        'true',
      ),
    );
    act(() =>
      bridge.push({
        active: 'whatsapp',
        target: 'whatsapp',
        phase: 'unresponsive',
        host: 'web.whatsapp.com',
      }),
    );
    const label = await screen.findByText('页面无响应');
    expect(label).toHaveClass('warn');
    fireEvent.click(screen.getByRole('button', { name: /重试/ }));
    expect(bridge.calls).toContain('retry_site:whatsapp');
  });
});
