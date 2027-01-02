import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { FakeBridge } from './test/FakeBridge';

async function openSettings(
  bridge: FakeBridge,
  options: { systemLocale?: string; settingsLabel?: string; heading?: string } = {},
) {
  render(<App bridge={bridge} systemLocale={options.systemLocale} />);
  const button = await screen.findByRole('button', { name: options.settingsLabel ?? '设置' });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  await screen.findByRole('heading', { name: options.heading ?? '设置', level: 1 });
  await waitFor(() =>
    expect(within(screen.getByRole('main')).getByRole('combobox', { name: /WhatsApp/ })).toBeEnabled(),
  );
  return screen.getByRole('main');
}

function uiGroup(name = '界面语言 / Language') {
  return screen.getByRole('group', { name });
}

function webGroup(name = '全局网页首选语言') {
  return screen.getByRole('group', { name });
}

beforeEach(() => {
  document.documentElement.dataset.theme = 'system';
  document.documentElement.lang = '';
});

describe('设置 → 语言与网页偏好', () => {
  it('renders interface, global web and per-site preferences with native language names and guidance', async () => {
    const bridge = new FakeBridge();
    const main = await openSettings(bridge);

    expect(within(uiGroup()).getByRole('radio', { name: '简体中文' })).toBeChecked();
    expect(within(uiGroup()).getByRole('radio', { name: '繁體中文' })).toBeEnabled();
    expect(within(uiGroup()).getByRole('radio', { name: 'English' })).toBeEnabled();
    expect(within(uiGroup()).getByRole('radio', { name: '跟随 Windows' })).toBeEnabled();

    expect(
      within(webGroup()).getByRole('radio', { name: '跟随界面（简体中文）' }),
    ).toBeChecked();
    for (const name of ['简体中文', '繁體中文', 'English', '网站默认']) {
      expect(within(webGroup()).getByRole('radio', { name })).toBeEnabled();
    }
    expect(within(main).getByText('网页偏好')).toHaveClass('boundary-tag');
    expect(within(main).getByText('平台显示语言')).toHaveClass('boundary-tag');
    expect(within(main).getByText(/SocialDeck 发送给网站的语言请求/)).toBeInTheDocument();
    expect(within(main).getByText(/由平台账号、地区或站内设置决定/)).toBeInTheDocument();

    for (const site of ['WhatsApp', 'X', 'Instagram', 'Telegram', 'Muse']) {
      const select = within(main).getByRole('combobox', { name: `${site} 的网页首选语言例外` });
      expect(select).toHaveValue('');
      expect(within(select).getByRole('option', { name: '跟随全局（跟随界面（简体中文））' })).toBeInTheDocument();
      expect(within(main).getByRole('button', { name: `恢复跟随：${site}` })).toBeDisabled();
      expect(within(main).getByText(`${site} 手动切换指引`)).toBeInTheDocument();
    }
    expect(within(main).getByText(/WhatsApp 网页版 → 设置 → 语言/)).toBeInTheDocument();
    expect(within(main).getByText(/Accessibility, display, and languages/)).toBeInTheDocument();
    expect(within(main).getByText(/Language and translations/)).toBeInTheDocument();
    expect(within(main).getByText(/Telegram 网页版 → Settings → Language/)).toBeInTheDocument();
    expect(within(main).getByRole('heading', { name: '平台与会话' })).toBeInTheDocument();
    expect(within(main).getByRole('radio', { name: /浅色/ })).toBeEnabled();
  });

  it('updates the interface immediately, warns about websites following it, and defers reload on next launch', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    fireEvent.click(within(uiGroup()).getByRole('radio', { name: 'English' }));

    const dialog = await screen.findByRole('alertdialog', { name: 'Interface language updated' });
    expect(dialog).toHaveAccessibleDescription(/The preferred web language changed with the interface/);
    expect(document.documentElement.lang).toBe('en-US');
    expect(screen.getByRole('button', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Settings', level: 1 })).toBeInTheDocument();
    expect(bridge.preferences.languages).toEqual({ ui: 'en', web: 'interface' });
    expect(bridge.calls).toContain('workspace:languages:nextStart');
    expect(bridge.calls).not.toContain('workspace:languages:reloadNow');
    for (const site of ['WhatsApp', 'X', 'Instagram', 'Telegram', 'Muse']) {
      expect(within(dialog).getByText(site)).toBeInTheDocument();
    }
    expect(within(screen.getByRole('main')).getByRole('combobox', { name: /WhatsApp/ })).toBeDisabled();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply on next launch' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(screen.getByText('Interface language saved. Web language for affected sites will apply on next launch.')).toBeInTheDocument();
    expect(screen.getByText('Applies on next launch: WhatsApp, X, Instagram, Telegram, Muse')).toBeInTheDocument();
    expect(bridge.calls).not.toContain('workspace:languages:reloadNow');
    expect(within(uiGroup('Interface language')).getByRole('radio', { name: '简体中文' })).toBeEnabled();
    expect(within(uiGroup('Interface language')).getByRole('radio', { name: 'English' })).toBeChecked();
    expect(screen.getByRole('button', { name: 'Settings' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('reloads affected sites immediately when Traditional Chinese is chosen and confirmed', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    fireEvent.click(within(uiGroup()).getByRole('radio', { name: '繁體中文' }));
    const dialog = await screen.findByRole('alertdialog', { name: '介面語言已更新' });
    expect(document.documentElement.lang).toBe('zh-TW');
    expect(screen.getByRole('button', { name: '設定' })).toBeInTheDocument();
    expect(within(dialog).getByText('受影響的站點')).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: '立即重新載入' }));

    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages).toEqual({ ui: 'zhHant', web: 'interface' });
    expect(bridge.calls.filter((call) => call === 'workspace:languages:reloadNow')).toHaveLength(1);
    expect(document.documentElement.lang).toBe('zh-TW');
    expect(screen.getByRole('heading', { name: '設定', level: 1 })).toBeInTheDocument();
    expect(screen.getByText('偏好已儲存，受影響站點已重新載入。')).toBeInTheDocument();
    expect(screen.queryByText(/將在下次啟動生效：/)).not.toBeInTheDocument();
    expect(within(uiGroup('介面語言 / Language')).getByRole('radio', { name: '繁體中文' })).toBeChecked();
  });

  it('asks before changing web language, cancels with Escape without saving, then supports next launch and reload now', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);

    fireEvent.click(within(webGroup()).getByRole('radio', { name: 'English' }));
    let dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    expect(within(dialog).getByText('受影响的站点')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: '现在重新加载' })).toHaveFocus();
    fireEvent.keyDown(window, { key: 'Escape', isComposing: true });
    expect(dialog).toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages?.web).toBe('interface');
    expect(bridge.calls.some((call) => call === 'workspace:languages:nextStart' || call === 'workspace:languages:reloadNow')).toBe(false);
    expect(within(webGroup()).getByRole('radio', { name: '跟随界面（简体中文）' })).toBeChecked();

    fireEvent.click(within(webGroup()).getByRole('radio', { name: 'English' }));
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '暂不更改' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages?.web).toBe('interface');
    expect(bridge.calls).not.toContain('workspace:languages:reloadNow');

    fireEvent.click(within(webGroup()).getByRole('radio', { name: 'English' }));
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '下次启动生效' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages?.web).toBe('en');
    expect(bridge.calls).toContain('workspace:languages:nextStart');
    expect(within(webGroup()).getByRole('radio', { name: 'English' })).toBeChecked();
    expect(screen.getByText('已保存，将在下次启动生效。')).toBeInTheDocument();
    expect(screen.getByText('将在下次启动生效：WhatsApp、X、Instagram、Telegram、Muse')).toBeInTheDocument();
    expect(bridge.calls).not.toContain('workspace:languages:reloadNow');

    fireEvent.click(within(webGroup()).getByRole('radio', { name: '繁體中文' }));
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    expect(within(dialog).getByText('受影响的站点')).toBeInTheDocument();
    expect(within(dialog).getByText('WhatsApp')).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: '现在重新加载' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages?.web).toBe('zhHant');
    expect(bridge.calls.filter((call) => call === 'workspace:languages:reloadNow')).toHaveLength(1);
    expect(within(webGroup()).getByRole('radio', { name: '繁體中文' })).toBeChecked();
    expect(screen.getByText('偏好已保存，受影响站点已重新加载。')).toBeInTheDocument();
    expect(screen.queryByText(/将在下次启动生效：/)).not.toBeInTheDocument();
  });

  it('reports a partial reload failure while keeping the saved preference for next launch', async () => {
    const bridge = new FakeBridge();
    bridge.reloadFailures = ['instagram'];
    await openSettings(bridge);
    fireEvent.click(within(webGroup()).getByRole('radio', { name: 'English' }));
    const dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '现在重新加载' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.preferences.languages?.web).toBe('en');
    expect(screen.getByText('偏好已保存；Instagram 当前重新加载失败，将在下次启动生效。')).toBeInTheDocument();
    expect(screen.getByText('将在下次启动生效：Instagram')).toBeInTheDocument();
    expect(within(webGroup()).getByRole('radio', { name: 'English' })).toBeChecked();
  });
});

describe('单站例外与空间隔离', () => {
  it('reloads only the selected site, restores inheritance, and keeps another workspace independent', async () => {
    const bridge = new FakeBridge();
    let main = await openSettings(bridge);
    let selectX = within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' });
    fireEvent.change(selectX, { target: { value: 'en' } });
    let dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    expect(within(dialog).getByText('X')).toBeInTheDocument();
    expect(within(dialog).queryByText('WhatsApp')).not.toBeInTheDocument();
    expect(bridge.preferences.languages?.web).toBe('interface');
    fireEvent.click(within(dialog).getByRole('button', { name: '现在重新加载' }));

    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.space().overrides).toEqual([null, 'en', null, null, null]);
    expect(bridge.calls).toContain('workspace:override:reloadNow');
    expect(within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' })).toHaveValue('en');
    expect(within(main).getByText('已设置网页偏好（本空间）')).toBeInTheDocument();
    expect(within(main).getByRole('button', { name: '恢复跟随：X' })).toBeEnabled();
    expect(within(main).getByRole('combobox', { name: 'WhatsApp 的网页首选语言例外' })).toHaveValue('');

    fireEvent.click(screen.getByRole('button', { name: /返回当前平台/ }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: '当前空间：个人。打开空间管理' }));
    await screen.findByRole('heading', { name: '工作空间', level: 1 });
    const workspaceMain = screen.getByRole('main');
    await waitFor(() => expect(within(workspaceMain).getByRole('button', { name: /新建空间/ })).toBeEnabled());
    fireEvent.click(within(workspaceMain).getByRole('button', { name: /新建空间/ }));
    dialog = await screen.findByRole('dialog', { name: '新建工作空间' });
    fireEvent.change(within(dialog).getByLabelText('空间名称'), { target: { value: '工作' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「工作」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(bridge.index.active).toBe('space-1');
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '返回当前平台' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工作空间', level: 1 })).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    await screen.findByRole('heading', { name: '设置', level: 1 });
    await waitFor(() =>
      expect(screen.getByRole('combobox', { name: 'X 的网页首选语言例外' })).toBeEnabled(),
    );
    main = screen.getByRole('main');
    expect(within(main).getByText(/只影响「工作」中的对应平台/)).toBeInTheDocument();
    selectX = within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' });
    expect(selectX).toHaveValue('');
    expect(within(main).queryByText('已设置网页偏好（本空间）')).not.toBeInTheDocument();

    fireEvent.change(selectX, { target: { value: 'zhHant' } });
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    expect(within(dialog).getByText('X')).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: '下次启动生效' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.space('space-1').overrides[1]).toBe('zhHant');
    expect(bridge.calls).toContain('workspace:override:nextStart');
    expect(within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' })).toHaveValue('zhHant');
    expect(within(main).getByText('已保存，将在下次启动生效。')).toBeInTheDocument();
    expect(within(main).getByText('将在下次启动生效：X')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /返回当前平台/ }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '设置', level: 1 })).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: '当前空间：工作。打开空间管理' }));
    await screen.findByRole('heading', { name: '工作空间', level: 1 });
    await waitFor(() => expect(within(screen.getByRole('main')).getByRole('button', { name: '切换到「个人」' })).toBeEnabled());
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '切换到「个人」' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「个人」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '返回当前平台' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工作空间', level: 1 })).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    await screen.findByRole('heading', { name: '设置', level: 1 });
    await waitFor(() => expect(screen.getByRole('combobox', { name: 'X 的网页首选语言例外' })).toBeEnabled());
    main = screen.getByRole('main');
    expect(within(main).getByText(/只影响「个人」中的对应平台/)).toBeInTheDocument();
    expect(within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' })).toHaveValue('en');
    expect(within(main).getByRole('button', { name: '恢复跟随：X' })).toBeEnabled();

    fireEvent.click(within(main).getByRole('button', { name: '恢复跟随：X' }));
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '暂不更改' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.space().overrides[1]).toBe('en');
    expect(within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' })).toHaveValue('en');

    fireEvent.click(within(main).getByRole('button', { name: '恢复跟随：X' }));
    dialog = await screen.findByRole('alertdialog', { name: '更改网页语言偏好？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '下次启动生效' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(bridge.space().overrides).toEqual([null, null, null, null, null]);
    expect(within(main).getByRole('combobox', { name: 'X 的网页首选语言例外' })).toHaveValue('');
    expect(within(main).getByRole('button', { name: '恢复跟随：X' })).toBeDisabled();
    expect(within(main).getByText('已保存，将在下次启动生效。')).toBeInTheDocument();
    expect(within(main).getByText('将在下次启动生效：X')).toBeInTheDocument();
    expect(bridge.space('space-1').overrides[1]).toBe('zhHant');
  });
});

describe('系统语言、旧配置与失败回滚', () => {
  it('follows Windows when set to system', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'dark', languages: { ui: 'system', web: 'interface' } };
    await openSettings(bridge, { systemLocale: 'en-US', settingsLabel: 'Settings', heading: 'Settings' });

    expect(document.documentElement.lang).toBe('en-US');
    expect(screen.getByRole('button', { name: 'Current workspace: 个人. Open workspace manager' })).toBeInTheDocument();
    expect(within(uiGroup('Interface language')).getByRole('radio', { name: 'Follow Windows' })).toBeChecked();
    expect(within(webGroup('Preferred web language (all sites)')).getByRole('radio', { name: 'Match interface (English)' })).toBeChecked();
    expect(screen.getByRole('button', { name: /Back to active platform/ })).toBeEnabled();
  });

  it('lets a manual Simplified Chinese choice override an English system and keeps it after cancelling reload', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'dark', languages: { ui: 'system', web: 'interface' } };
    await openSettings(bridge, { systemLocale: 'en-US', settingsLabel: 'Settings', heading: 'Settings' });
    fireEvent.click(within(uiGroup('Interface language')).getByRole('radio', { name: '简体中文' }));

    const dialog = await screen.findByRole('alertdialog', { name: '界面语言已更新' });
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(screen.getByRole('heading', { name: '设置', level: 1 })).toBeInTheDocument();
    expect(bridge.preferences.languages?.ui).toBe('zhHans');
    expect(within(dialog).getByRole('button', { name: '下次启动生效' })).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: '下次启动生效' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument());
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(screen.getByRole('button', { name: '设置' })).toBeInTheDocument();
    expect(within(uiGroup()).getByRole('radio', { name: '简体中文' })).toBeChecked();
    expect(bridge.calls).not.toContain('workspace:languages:reloadNow');
    expect(screen.getByText('界面语言已保存；受影响站点的网页语言将在下次启动生效。')).toBeInTheDocument();
  });

  it('restores Simplified Chinese when a persisted manual choice is read on an English system', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'light', languages: { ui: 'zhHans', web: 'siteDefault' } };
    await openSettings(bridge, { systemLocale: 'en-US' });
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(within(uiGroup()).getByRole('radio', { name: '简体中文' })).toBeChecked();
    expect(within(webGroup()).getByRole('radio', { name: '网站默认' })).toBeChecked();
  });

  it('keeps the original Chinese experience for a theme-only legacy fixture without adding a language save', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'light' };
    await openSettings(bridge, { systemLocale: 'en-US' });
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(screen.getByRole('heading', { name: '设置', level: 1 })).toBeInTheDocument();
    expect(within(uiGroup()).getByRole('radio', { name: '简体中文' })).toBeChecked();
    expect(bridge.calls.some((call) => call.startsWith('workspace:languages'))).toBe(false);
  });

  it('rolls back an optimistic interface choice and leaves web preferences unchanged when the bridge rejects', async () => {
    const bridge = new FakeBridge();
    await openSettings(bridge);
    bridge.failWorkspaceKinds = ['languages'];
    fireEvent.click(within(uiGroup()).getByRole('radio', { name: 'English' }));
    await waitFor(() =>
      expect(screen.getByText('界面语言保存失败，已恢复原样。请重试。')).toBeInTheDocument(),
    );
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(screen.getByRole('heading', { name: '设置', level: 1 })).toBeInTheDocument();
    expect(within(uiGroup()).getByRole('radio', { name: '简体中文' })).toBeChecked();
    expect(bridge.preferences.languages?.ui).toBe('zhHans');

    fireEvent.click(within(webGroup()).getByRole('radio', { name: 'English' }));
    await waitFor(() =>
      expect(screen.getByText('无法检查受影响的站点，未作更改。请重试。')).toBeInTheDocument(),
    );
    expect(bridge.preferences.languages?.web).toBe('interface');
    expect(within(webGroup()).getByRole('radio', { name: '跟随界面（简体中文）' })).toBeChecked();
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
    expect(screen.getByText('无法检查受影响的站点，未作更改。请重试。')).toBeInTheDocument();
  });
});
