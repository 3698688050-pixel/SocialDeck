import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { FakeBridge } from './test/FakeBridge';
import type { Workspace } from './model';

const workSpace = (overrides: Partial<Workspace> = {}): Workspace => ({
  id: 'work',
  name: '工作',
  archived: false,
  lastSite: 'x',
  split: false,
  left: 'x',
  right: 'instagram',
  focus: 'left',
  ratioPercent: 50,
  overrides: [null, null, null, null, null],
  ...overrides,
});

async function boot(bridge: FakeBridge) {
  render(<App bridge={bridge} />);
  const workspaceButton = await screen.findByRole('button', { name: /打开空间管理/ });
  await waitFor(() => expect(workspaceButton).toBeEnabled());
  return workspaceButton;
}

async function openManager(bridge: FakeBridge) {
  const button = await boot(bridge);
  fireEvent.click(button);
  await screen.findByRole('heading', { name: '工作空间', level: 1 });
  await waitFor(() => expect(screen.queryByText('正在读取空间…')).not.toBeInTheDocument());
  return { button, main: screen.getByRole('main') };
}

beforeEach(() => {
  document.documentElement.dataset.theme = 'system';
  document.documentElement.lang = '';
});

describe('侧栏空间入口与工作空间管理', () => {
  it('shows the active workspace at the rail top and opens the real manager view', async () => {
    const bridge = new FakeBridge();
    const { main } = await openManager(bridge);

    expect(
      screen.getByRole('button', { name: '当前空间：个人。打开空间管理' }),
    ).toHaveAttribute('aria-pressed', 'true');
    expect(within(main).getByRole('heading', { name: '正在使用的空间' })).toBeInTheDocument();
    expect(within(main).getByRole('heading', { name: '个人', level: 3 })).toBeInTheDocument();
    expect(within(main).getByText('默认空间不可归档，原有账号和目录保持不变。')).toBeInTheDocument();
    expect(within(main).getByRole('button', { name: '归档「个人」' })).toBeDisabled();
    expect(within(main).getByRole('button', { name: '重命名「个人」' })).toBeEnabled();
    expect(within(main).getByRole('heading', { name: '已归档' })).toBeInTheDocument();
    expect(bridge.calls).toContain('open_settings');
    expect(bridge.calls).toContain('workspace:list');
  });

  it('validates long and control-character names, warns before switching and supports rename, archive and restore', async () => {
    const bridge = new FakeBridge();
    const { main } = await openManager(bridge);

    fireEvent.click(within(main).getByRole('button', { name: /新建空间/ }));
    let dialog = await screen.findByRole('dialog', { name: '新建工作空间' });
    const input = within(dialog).getByLabelText('空间名称');
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('请输入空间名称。');

    fireEvent.change(input, { target: { value: '   ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('请输入空间名称。');

    fireEvent.change(input, { target: { value: 'x'.repeat(65) } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('空间名称不能超过 64 个字符。');
    expect(within(dialog).getByText('65/64')).toBeInTheDocument();

    fireEvent.change(input, { target: { value: '工作\u0001群' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('空间名称不能包含换行或控制字符。');
    expect(bridge.index.spaces).toHaveLength(1);
    expect(bridge.calls.filter((call) => call === 'workspace:create')).toHaveLength(0);

    const longName = Array.from({ length: 64 }, (_, index) => '协作工作空间'[index % 6]).join('');
    fireEvent.change(input, { target: { value: longName } });
    expect(within(dialog).getByText('64/64')).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));

    dialog = await screen.findByRole('dialog', { name: `切换到「${longName}」？` });
    expect(dialog).toHaveAccessibleDescription(/上传或编辑中的内容可能丢失/);
    expect(bridge.index.active).toBe('default');
    expect(within(main).getByRole('status')).toHaveTextContent(`已新建「${longName}」，尚未切换。`);
    fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(bridge.calls).not.toContain('workspace:switch');
    expect(bridge.index.active).toBe('default');
    expect(within(main).getByRole('button', { name: `切换到「${longName}」` })).toBeInTheDocument();

    fireEvent.click(within(main).getByRole('button', { name: `切换到「${longName}」` }));
    dialog = await screen.findByRole('dialog', { name: `切换到「${longName}」？` });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(bridge.index.active).toBe('space-1');
    expect(bridge.snapshot.workspace).toBe('space-1');
    await waitFor(() =>
      expect(within(main).getByRole('heading', { name: longName, level: 3 })).toBeInTheDocument(),
    );
    expect(within(main).getByRole('status')).toHaveTextContent(`已切换到「${longName}」。`);
    expect(screen.getByRole('button', { name: `当前空间：${longName}。打开空间管理` })).toBeEnabled();
    expect(within(main).getByRole('button', { name: `归档「${longName}」` })).toBeDisabled();

    fireEvent.click(within(main).getByRole('button', { name: `重命名「${longName}」` }));
    dialog = await screen.findByRole('dialog', { name: '重命名空间' });
    const renameInput = within(dialog).getByLabelText('空间名称');
    expect(renameInput).toHaveValue(longName);
    fireEvent.change(renameInput, { target: { value: '  工作 · 客服  ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存名称' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(bridge.space('space-1').name).toBe('工作 · 客服');
    expect(within(main).getByRole('status')).toHaveTextContent('已重命名为「工作 · 客服」。');
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '当前空间：工作 · 客服。打开空间管理' })).toBeEnabled(),
    );

    fireEvent.click(within(main).getByRole('button', { name: '切换到「个人」' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「个人」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(bridge.index.active).toBe('default');
    expect(within(main).getByRole('button', { name: '归档「个人」' })).toBeDisabled();

    fireEvent.click(within(main).getByRole('button', { name: '归档「工作 · 客服」' }));
    await waitFor(() => expect(bridge.space('space-1').archived).toBe(true));
    expect(within(main).getByRole('status')).toHaveTextContent('已归档「工作 · 客服」。浏览数据已保留。');
    expect(within(main).getByRole('button', { name: '恢复「工作 · 客服」' })).toBeInTheDocument();
    expect(within(main).queryByRole('button', { name: '切换到「工作 · 客服」' })).not.toBeInTheDocument();

    fireEvent.click(within(main).getByRole('button', { name: '恢复「工作 · 客服」' }));
    await waitFor(() => expect(bridge.space('space-1').archived).toBe(false));
    expect(within(main).getByRole('status')).toHaveTextContent('已恢复「工作 · 客服」。');
    expect(within(main).getByRole('button', { name: '切换到「工作 · 客服」' })).toBeInTheDocument();

    fireEvent.click(within(main).getByRole('button', { name: '返回当前平台' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工作空间', level: 1 })).not.toBeInTheDocument());
    expect(bridge.calls).toContain('close_settings');
    expect(screen.getByRole('button', { name: '当前空间：个人。打开空间管理' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('keeps the original workspace on failed create or switch and allows cancel and retry', async () => {
    const bridge = new FakeBridge();
    bridge.index.spaces.push(workSpace());
    const { main } = await openManager(bridge);

    bridge.failWorkspaceKinds = ['create'];
    fireEvent.click(within(main).getByRole('button', { name: /新建空间/ }));
    let dialog = await screen.findByRole('dialog', { name: '新建工作空间' });
    fireEvent.change(within(dialog).getByLabelText('空间名称'), { target: { value: '失败的空间' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent('新建空间失败，未作更改。请重试。'),
    );
    expect(dialog).toBeInTheDocument();
    expect(bridge.index.spaces).toHaveLength(2);
    bridge.failWorkspaceKinds = [];
    fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    bridge.failWorkspaceKinds = ['switch'];
    fireEvent.click(within(main).getByRole('button', { name: '切换到「工作」' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「工作」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent('切换失败，仍保留原空间和当前页面。'),
    );
    expect(dialog).toBeInTheDocument();
    expect(bridge.index.active).toBe('default');
    expect(bridge.snapshot.workspace).toBe('default');
    expect(within(main).getByRole('heading', { name: '个人', level: 3 })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '当前空间：个人。打开空间管理' })).toBeDisabled();

    bridge.failWorkspaceKinds = [];
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(bridge.index.active).toBe('work');
    await waitFor(() =>
      expect(within(main).getByRole('heading', { name: '工作', level: 3 })).toBeInTheDocument(),
    );
    expect(within(main).getByRole('status')).toHaveTextContent('已切换到「工作」。');
    expect(bridge.calls.filter((call) => call === 'workspace:switch')).toHaveLength(2);
  });

  it('rejects rename, archive and restore without removing data, then retries cleanly', async () => {
    const bridge = new FakeBridge();
    bridge.index.spaces.push(workSpace({ overrides: [null, 'en', null, null, null] }));
    const { main } = await openManager(bridge);

    fireEvent.click(within(main).getByRole('button', { name: '切换到「工作」' }));
    let dialog = await screen.findByRole('dialog', { name: '切换到「工作」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    bridge.failWorkspaceKinds = ['rename'];
    fireEvent.click(within(main).getByRole('button', { name: '重命名「工作」' }));
    dialog = await screen.findByRole('dialog', { name: '重命名空间' });
    fireEvent.change(within(dialog).getByLabelText('空间名称'), { target: { value: '新名字' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存名称' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent('重命名失败，名称未更改。请重试。'),
    );
    expect(bridge.space('work').name).toBe('工作');
    expect(within(dialog).getByLabelText('空间名称')).toHaveValue('新名字');
    bridge.failWorkspaceKinds = [];
    fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    fireEvent.click(within(main).getByRole('button', { name: '切换到「个人」' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「个人」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    bridge.failWorkspaceKinds = ['archive'];
    fireEvent.click(within(main).getByRole('button', { name: '归档「工作」' }));
    await waitFor(() =>
      expect(within(main).getByRole('alert')).toHaveTextContent('归档失败，未作更改。请重试。'),
    );
    expect(bridge.space('work').archived).toBe(false);
    bridge.failWorkspaceKinds = [];
    fireEvent.click(within(main).getByRole('button', { name: '归档「工作」' }));
    await waitFor(() => expect(bridge.space('work').archived).toBe(true));

    bridge.failWorkspaceKinds = ['restore'];
    fireEvent.click(within(main).getByRole('button', { name: '恢复「工作」' }));
    await waitFor(() =>
      expect(within(main).getByRole('alert')).toHaveTextContent('恢复失败，请重试。'),
    );
    expect(bridge.space('work').archived).toBe(true);
    expect(bridge.space('work').overrides[1]).toBe('en');
    bridge.failWorkspaceKinds = [];
    fireEvent.click(within(main).getByRole('button', { name: '恢复「工作」' }));
    await waitFor(() => expect(bridge.space('work').archived).toBe(false));
    expect(bridge.space('work').overrides[1]).toBe('en');
  });
});
