import { version as packageVersion } from '../package.json';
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
  it('requires confirmation to release sites and persists only a confirmed preference', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    const toggle = screen.getByRole('checkbox', {name: /自动释放/});
    expect(toggle).not.toBeChecked();
    fireEvent.click(toggle);
    expect(screen.getByRole('alert')).toHaveTextContent('草稿');
    fireEvent.click(screen.getByRole('button', {name: '取消'}));
    expect(bridge.calls).not.toContain('workspace:autoRelease');
    fireEvent.click(toggle);
    fireEvent.click(screen.getByRole('button', {name: '确认开启'}));
    await waitFor(() => expect(toggle).toBeChecked());
    fireEvent.click(toggle);
    await waitFor(() => expect(toggle).not.toBeChecked());
    fireEvent.click(screen.getByRole('button', {name: '立即释放后台站点'}));
    expect(bridge.calls).not.toContain('workspace:releaseBackground');
    fireEvent.click(screen.getByRole('button', {name: '确认释放'}));
    await screen.findByText('没有可释放的后台站点');
    expect(bridge.calls).toContain('workspace:releaseBackground');
  });

  it('loads the saved theme, options and active platform', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);

    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'));
    expect(screen.getByRole('radio', { name: /深色/ })).toBeChecked();
    expect(screen.getByRole('radio', { name: /浅色/ })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: /跟随系统/ })).not.toBeChecked();
    expect(screen.getByText('当前')).toBeInTheDocument();
    expect(screen.getByText('官方网页管理')).toBeInTheDocument();
    expect(settingsRegion().getByText(packageVersion)).toBeInTheDocument();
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
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'));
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
    expect(bridge.calls).toEqual(['connect', 'workspace:list']);
    expect(bridge.calls).not.toContain('get_preferences');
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
    fireEvent.click(within(screen.getByRole('complementary')).getByRole('button', { name: /重试/ }));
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
    fireEvent.click(within(screen.getByRole('complementary')).getByRole('button', { name: /重试/ }));
    expect(bridge.calls).toContain('retry_site:whatsapp');
  });

  it('handles deck split, focus, navigation shortcuts and ignores shortcuts in overlays', async () => {
    const bridge = new FakeBridge();
    render(<App bridge={bridge} />);
    const splitSelect = await screen.findByRole('combobox', { name: '选择第二个平台' });
    fireEvent.change(splitSelect, { target: { value: 'x' } });
    await waitFor(() => expect(screen.getByRole('separator')).toBeInTheDocument());

    fireEvent.keyDown(window, { key: '2', ctrlKey: true });
    await waitFor(() => expect(bridge.calls).toContain('select_site:x'));
    expect(screen.getByRole('button', { name: /聚焦 · 右栏 · X/ })).toHaveAttribute('aria-pressed', 'true');

    fireEvent.keyDown(window, { key: 'r', ctrlKey: true });
    await waitFor(() => expect(bridge.calls).toContain('deck:default:x:reload'));
    await waitFor(() => expect(screen.getByRole('button', { name: '刷新网页 · X' })).toBeEnabled());
    fireEvent.keyDown(window, { key: 'ArrowLeft', altKey: true });
    await waitFor(() => expect(bridge.calls).toContain('deck:default:x:back'));
    await waitFor(() => expect(screen.getByRole('button', { name: '刷新网页 · X' })).toBeEnabled());
    fireEvent.keyDown(window, { key: 'ArrowRight', altKey: true });
    await waitFor(() => expect(bridge.calls).toContain('deck:default:x:forward'));
    await waitFor(() => expect(screen.getByRole('button', { name: '刷新网页 · X' })).toBeEnabled());
    fireEvent.keyDown(window, { key: 'Home', altKey: true });
    await waitFor(() => expect(bridge.calls).toContain('deck:default:x:home'));
    await waitFor(() => expect(screen.getByRole('button', { name: '刷新网页 · X' })).toBeEnabled());

    const beforeOverlay = bridge.calls.length;
    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    await screen.findByRole('heading', { name: '设置', level: 1 });
    expect(screen.queryByRole('separator')).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'r', ctrlKey: true });
    fireEvent.keyDown(window, { key: '1', ctrlKey: true });
    expect(bridge.calls.slice(beforeOverlay)).not.toContain('select_site:whatsapp');
    expect(bridge.calls.slice(beforeOverlay)).not.toContain('deck:default:x:reload');
  });

  it('opens notification center overlay from rail and webmail/sound controls in settings', async () => {
    const bridge = new FakeBridge();
    bridge.notificationEvents.set('default', [
      {
        id: 'ev-1',
        workspaceId: 'default',
        origin: { source: 'social', platform: 'x', eventId: 's-1' },
        kind: 'webNotification',
        title: 'X web notice',
        sender: null,
        occurredAtMs: Date.now(),
        unread: true,
        state: 'shown',
      },
    ]);
    render(<App bridge={bridge} />);
    const alertsBtn = await screen.findByRole('button', { name: '通知' });
    await waitFor(() => expect(alertsBtn).toBeEnabled());
    fireEvent.click(alertsBtn);

    await screen.findByText('X web notice');
    expect(bridge.calls).toContain('notifications:default:listEvents');
    fireEvent.click(within(screen.getByRole('listitem')).getByRole('button', { name: '标为已读' }));
    await waitFor(() => expect(bridge.calls).toContain('notifications:default:setEventsRead'));

    // Switch to settings, verify SoundSettings and Webmail account open flow
    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    await screen.findByRole('heading', { name: '设置', level: 1 });
    expect(screen.getByRole('button', { name: '管理提示音' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '管理通知' }));
    const manageAccounts = await screen.findByRole('button', { name: '管理标准邮箱' });
    fireEvent.click(manageAccounts);
    const webTab = await screen.findByRole('tab', { name: '通用网页邮箱' });
    fireEvent.click(webTab);
    fireEvent.change(screen.getByLabelText('显示名称'), { target: { value: 'Corp Web' } });
    fireEvent.change(screen.getByLabelText('邮箱地址'), { target: { value: 'me@corp.invalid' } });
    fireEvent.change(screen.getByLabelText('HTTPS 网页邮箱地址'), {
      target: { value: 'https://mail.corp.invalid/inbox' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存账号' }));
    const openWebBtn = await screen.findByRole('button', { name: '打开网页邮箱' });
    fireEvent.click(openWebBtn);
    await waitFor(() => expect(bridge.calls).toContain('mail_accounts:default:openWebmail'));
  });
});

it('maps rail markers to the latest pane order, not platform order, and clears them outside split view', async () => {
  const bridge = new FakeBridge();
  bridge.space().split = true;
  bridge.space().right = 'telegram';
  bridge.snapshot.mail_entry_mode = 'gmail-primary';
  const { container } = render(<App bridge={bridge} />);
  const pin = (site: string) => container.querySelector(`.site-button.${site} .pane-mark`);
  await waitFor(() => expect(pin('whatsapp')).toHaveTextContent('左'));
  expect(pin('telegram')).toHaveTextContent('右');
  expect(pin('x')).toBeNull();
  expect(screen.getByRole('button', { name: 'WhatsApp' })).toHaveAttribute('aria-pressed', 'true');
  fireEvent.click(screen.getByRole('button', { name: '交换左右位置' }));
  await waitFor(() => expect(pin('whatsapp')).toHaveTextContent('右'));
  expect(pin('telegram')).toHaveTextContent('左');
  await act(async () => bridge.openMail());
  expect(container.querySelector('.pane-mark')).toBeNull();
  await act(async () => bridge.closeMail());
  expect(pin('telegram')).toHaveTextContent('左');
  fireEvent.click(screen.getByRole('button', { name: '只保留当前栏' }));
  await waitFor(() => expect(container.querySelector('.pane-mark')).toBeNull());
});

it.each(['workspace', 'gmail-primary'] as const)('places Muse below mail and preserves Ctrl+5 in %s', async (mode) => {
  const bridge = new FakeBridge();
  bridge.snapshot.mail_entry_mode = mode;
  const { container } = render(<App bridge={bridge} systemLocale="zh-CN" />);
  const mail = await screen.findByRole('button', { name: mode === 'workspace' ? '邮箱' : 'Gmail' });
  await waitFor(() => expect(mail).toBeEnabled());
  const muse = screen.getByRole('button', { name: 'Muse' });
  expect(mail.nextElementSibling).toBe(muse);
  expect(muse).toHaveAttribute('aria-keyshortcuts', 'Control+6');
  const capsule = () => container.querySelector<HTMLElement>('.rail-capsule')?.style.getPropertyValue('--selection-index');
  fireEvent.click(muse);
  await waitFor(() => expect(bridge.snapshot.active).toBe('muse'));
  expect(muse).toHaveAttribute('aria-pressed', 'true');
  expect(capsule()).toBe('5');
  fireEvent.keyDown(window, { key: '5', ctrlKey: true });
  await waitFor(() => expect(mail).toHaveAttribute('aria-pressed', 'true'));
  expect(capsule()).toBe('4');
  fireEvent.keyDown(window, { key: '6', ctrlKey: true });
  await waitFor(() => expect(muse).toHaveAttribute('aria-pressed', 'true'));
  expect(bridge.calls.filter(call => call === 'select_site:muse')).toHaveLength(2);
  expect(bridge.snapshot.panel).toBe('rail');
});

it('restores the real selection when a cold Muse view fails to display', async () => {
  const bridge = new FakeBridge();
  bridge.selectSite = async site => bridge.push({ target: site, phase: 'creating' });
  render(<App bridge={bridge} />);
  const active = await screen.findByRole('button', { name: 'WhatsApp' });
  await waitFor(() => expect(active).toHaveAttribute('aria-pressed', 'true'));
  const muse = screen.getByRole('button', { name: 'Muse' });
  fireEvent.click(muse);
  expect(muse).toHaveAttribute('aria-pressed', 'true');
  act(() => bridge.push({ target: 'muse', phase: 'display' }));
  expect(active).toHaveAttribute('aria-pressed', 'true');
  expect(muse).toHaveAttribute('aria-pressed', 'false');
  expect(within(screen.getByRole('complementary')).getByRole('button', {name: /重试/})).toBeEnabled();
});

it('keeps Gmail visible when switching to other mail fails and exposes navigation shortcuts', async () => {
  const bridge = new FakeBridge();
  bridge.snapshot.mail_entry_mode = 'gmail-primary';
  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: 'Gmail' }));
  const other = await screen.findByRole('button', { name: '其他邮箱' });
  expect(screen.getByRole('button', { name: '后退 · Gmail' })).toHaveAttribute('aria-keyshortcuts', 'Alt+ArrowLeft');
  bridge.fail.mailWorkspace = true;
  await act(async () => fireEvent.click(other));
  expect(other).toBeEnabled();
  expect(screen.getByRole('region', { name: 'Gmail' })).toBeInTheDocument();
  expect(screen.queryByRole('main', { name: '邮箱工作台' })).toBeNull();
});
