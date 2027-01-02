import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { FakeBridge } from './test/FakeBridge';

beforeEach(() => {
  document.documentElement.dataset.theme = 'system';
  document.documentElement.lang = '';
});

async function openSnippets(bridge: FakeBridge, title = '常用话术', buttonName = '话术') {
  const view = render(<App bridge={bridge} />);
  const button = await screen.findByRole('button', { name: buttonName });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  await screen.findByRole('heading', { name: title, level: 1 });
  await waitFor(() => expect(screen.queryByText('正在读取话术…')).not.toBeInTheDocument());
  return { view, main: screen.getByRole('main'), button };
}

async function closeSnippets(main: HTMLElement) {
  fireEvent.click(within(main).getByRole('button', { name: '返回当前平台' }));
  await waitFor(() => expect(screen.queryByRole('heading', { name: '常用话术', level: 1 })).not.toBeInTheDocument());
}

async function createSnippet(main: HTMLElement, title: string, content: string) {
  fireEvent.click(within(main).getAllByRole('button', { name: '新增话术' })[0]);
  const dialog = await screen.findByRole('dialog', { name: '新增话术' });
  fireEvent.change(within(dialog).getByLabelText('标题'), { target: { value: title } });
  fireEvent.change(within(dialog).getByLabelText('内容'), { target: { value: content } });
  fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
}

describe('本地话术面板', () => {
  it('labels the current workspace, explains local-only behavior, and shows its empty state', async () => {
    const bridge = new FakeBridge();
    const { main, button } = await openSnippets(bridge);

    expect(button).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('heading', { name: '常用话术', level: 1 })).toBeInTheDocument();
    expect(main.querySelector('[data-snippets-workspace]')).toHaveTextContent('个人');
    expect(within(main).getByText('当前空间')).toBeInTheDocument();
    expect(within(main).getByText('这里的话术只属于此空间，其他空间看不到。')).toBeInTheDocument();
    expect(within(main).getByText(/只写入你点击复制的文字，不读取聊天页面/)).toBeInTheDocument();
    expect(within(main).getByText('这个空间还没有话术。')).toBeInTheDocument();
    expect(within(main).getByRole('searchbox', { name: '搜索话术' })).toBeEnabled();
    expect(bridge.calls).toContain('open_settings');
    expect(bridge.calls).toContain('snippets:default:list');

    await closeSnippets(main);
    expect(screen.getByRole('button', { name: '话术' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('validates, creates, searches, copies, edits, confirms deletion, and keeps saved state after remount', async () => {
    const bridge = new FakeBridge();
    const opened = await openSnippets(bridge);
    const main = opened.main;

    fireEvent.click(within(main).getAllByRole('button', { name: '新增话术' })[0]);
    let dialog = await screen.findByRole('dialog', { name: '新增话术' });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('请输入话术标题。');

    fireEvent.change(within(dialog).getByLabelText('标题'), { target: { value: 'x'.repeat(121) } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('标题不能超过 120 个字符。');

    fireEvent.change(within(dialog).getByLabelText('标题'), { target: { value: '报\u0001价' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('标题不能包含换行或控制字符。');

    fireEvent.change(within(dialog).getByLabelText('标题'), { target: { value: '报价回复' } });
    fireEvent.change(within(dialog).getByLabelText('内容'), { target: { value: '   ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent('请输入话术内容。');

    const personalContent = '您好！\n个人报价：¥100';
    fireEvent.change(within(dialog).getByLabelText('内容'), { target: { value: personalContent } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(within(main).getByText('已新增「报价回复」。')).toBeInTheDocument();
    expect(within(main).getByRole('heading', { name: '报价回复', level: 3 })).toBeInTheDocument();
    expect(within(main).getByText(/个人报价：¥100/)).toBeInTheDocument();
    expect(bridge.calls).toContain('snippets:default:create');

    await createSnippet(main, '到货通知', '预计明天送达');
    expect(within(main).getByRole('heading', { name: '到货通知', level: 3 })).toBeInTheDocument();
    expect(within(main).getByText('共 2 条，当前显示 2 条')).toBeInTheDocument();

    const search = within(main).getByRole('searchbox', { name: '搜索话术' });
    fireEvent.change(search, { target: { value: '报价' } });
    expect(within(main).getByRole('heading', { name: '报价回复', level: 3 })).toBeInTheDocument();
    expect(within(main).queryByRole('heading', { name: '到货通知', level: 3 })).not.toBeInTheDocument();
    expect(within(main).getByText('共 2 条，当前显示 1 条')).toBeInTheDocument();

    fireEvent.change(search, { target: { value: '明天' } });
    expect(within(main).getByRole('heading', { name: '到货通知', level: 3 })).toBeInTheDocument();
    expect(within(main).queryByRole('heading', { name: '报价回复', level: 3 })).not.toBeInTheDocument();

    fireEvent.change(search, { target: { value: '不存在的内容' } });
    expect(within(main).getByText('没有匹配的话术。')).toBeInTheDocument();
    fireEvent.click(within(main).getAllByRole('button', { name: '清除搜索' })[0]);
    expect(within(main).getByRole('heading', { name: '报价回复', level: 3 })).toBeInTheDocument();

    const copyButton = within(main).getByRole('button', { name: '复制话术「报价回复」' });
    fireEvent.click(copyButton);
    await waitFor(() => expect(bridge.copiedText).toBe(personalContent));
    expect(within(copyButton).getByText('已复制')).toBeInTheDocument();
    expect(within(main).getByText('已复制「报价回复」。请自行粘贴到对话中。')).toBeInTheDocument();
    expect(bridge.calls.filter((call) => call === 'copy_text')).toHaveLength(1);

    bridge.failSnippetKinds = ['copy'];
    fireEvent.click(copyButton);
    await waitFor(() =>
      expect(within(main).getByText('复制失败，未复制任何内容。请重试。')).toBeInTheDocument(),
    );
    expect(within(copyButton).getByText('复制')).toBeInTheDocument();
    bridge.failSnippetKinds = [];

    fireEvent.click(within(main).getByRole('button', { name: '编辑话术「报价回复」' }));
    dialog = await screen.findByRole('dialog', { name: '编辑话术' });
    expect(within(dialog).getByLabelText('标题')).toHaveValue('报价回复');
    expect(within(dialog).getByLabelText('内容')).toHaveValue(personalContent);
    const editedContent = '您好！\n个人报价：¥120';
    bridge.failSnippetKinds = ['update'];
    fireEvent.change(within(dialog).getByLabelText('内容'), { target: { value: editedContent } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent('保存失败，未作更改。请重试。'),
    );
    expect(within(dialog).getByLabelText('内容')).toHaveValue(editedContent);
    bridge.failSnippetKinds = [];
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(within(main).getByText('已保存「报价回复」。')).toBeInTheDocument();
    expect(within(main).getByText(/个人报价：¥120/)).toBeInTheDocument();
    expect(bridge.calls).toContain('snippets:default:update');
    expect(within(copyButton).getByText('复制')).toBeInTheDocument();

    fireEvent.click(within(main).getByRole('button', { name: '删除话术「到货通知」' }));
    dialog = await screen.findByRole('dialog', { name: '删除这条话术？' });
    expect(dialog).toHaveAccessibleDescription(/到货通知.*个人.*无法恢复/);
    fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(within(main).getByRole('heading', { name: '到货通知', level: 3 })).toBeInTheDocument();
    expect(bridge.calls).not.toContain('snippets:default:delete');

    bridge.failSnippetKinds = ['delete'];
    fireEvent.click(within(main).getByRole('button', { name: '删除话术「到货通知」' }));
    dialog = await screen.findByRole('dialog', { name: '删除这条话术？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '确认删除' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent('删除失败，话术仍保留。请重试。'),
    );
    expect(within(main).getByRole('heading', { name: '到货通知', level: 3 })).toBeInTheDocument();
    bridge.failSnippetKinds = [];
    fireEvent.click(within(dialog).getByRole('button', { name: '确认删除' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(within(main).getByText('已删除「到货通知」。')).toBeInTheDocument();
    expect(within(main).queryByRole('heading', { name: '到货通知', level: 3 })).not.toBeInTheDocument();
    expect(bridge.calls).toContain('snippets:default:delete');

    await closeSnippets(main);
    opened.view.unmount();
    const reopened = await openSnippets(bridge);
    expect(reopened.main.querySelector('[data-snippets-workspace]')).toHaveTextContent('个人');
    expect(within(reopened.main).getByRole('heading', { name: '报价回复', level: 3 })).toBeInTheDocument();
    expect(within(reopened.main).getByText(/个人报价：¥120/)).toBeInTheDocument();
    expect(within(reopened.main).queryByRole('heading', { name: '到货通知', level: 3 })).not.toBeInTheDocument();
  });

  it('shows load failure without stale content and recovers on retry', async () => {
    const bridge = new FakeBridge();
    bridge.fail.snippets = true;
    const { main } = await openSnippets(bridge, '常用话术');
    await waitFor(() =>
      expect(within(main).getByRole('alert')).toHaveTextContent('无法读取话术，未作更改。请重试或检查本地文件。'),
    );
    expect(within(main).queryByText('这个空间还没有话术。')).not.toBeInTheDocument();
    bridge.fail.snippets = false;
    fireEvent.click(within(main).getByRole('button', { name: '重新读取' }));
    await waitFor(() => expect(within(main).getByText('这个空间还没有话术。')).toBeInTheDocument());
  });

  it('keeps the editor open and explains the snippet limit', async () => {
    const bridge = new FakeBridge();
    const { main } = await openSnippets(bridge);
    fireEvent.click(within(main).getAllByRole('button', { name: '新增话术' })[0]);
    const dialog = await screen.findByRole('dialog', { name: '新增话术' });
    fireEvent.change(within(dialog).getByLabelText('标题'), { target: { value: '超限' } });
    fireEvent.change(within(dialog).getByLabelText('内容'), { target: { value: '正文' } });
    bridge.failSnippetCreate = 'snippet_limit';
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert')).toHaveTextContent(
        '话术数量已达上限（10000 条）。请删除不需要的话术后再新增。',
      ),
    );
    expect(within(dialog).getByLabelText('标题')).toHaveValue('超限');
    expect(within(dialog).getByLabelText('内容')).toHaveValue('正文');
  });
});

describe('话术按空间隔离', () => {
  it('shows empty in a new workspace, keeps same titles separate, and keeps each workspace after switching back', async () => {
    const bridge = new FakeBridge();
    let opened = await openSnippets(bridge);
    let main = opened.main;
    await createSnippet(main, '报价回复', '个人版报价：100 元');
    expect(within(main).getByText(/个人版报价：100 元/)).toBeInTheDocument();
    await closeSnippets(main);

    fireEvent.click(screen.getByRole('button', { name: '当前空间：个人。打开空间管理' }));
    await screen.findByRole('heading', { name: '工作空间', level: 1 });
    const workspaceMain = screen.getByRole('main');
    await waitFor(() => expect(within(workspaceMain).getByRole('button', { name: /新建空间/ })).toBeEnabled());
    fireEvent.click(within(workspaceMain).getByRole('button', { name: /新建空间/ }));
    let dialog = await screen.findByRole('dialog', { name: '新建工作空间' });
    fireEvent.change(within(dialog).getByLabelText('空间名称'), { target: { value: '工作' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「工作」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    await waitFor(() => expect(bridge.snapshot.workspace).toBe('space-1'));
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '返回当前平台' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工作空间', level: 1 })).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: '话术' }));
    await screen.findByRole('heading', { name: '常用话术', level: 1 });
    await waitFor(() => expect(screen.queryByText('正在读取话术…')).not.toBeInTheDocument());
    main = screen.getByRole('main');
    expect(main.querySelector('[data-snippets-workspace]')).toHaveTextContent('工作');
    expect(within(main).getByText('这个空间还没有话术。')).toBeInTheDocument();
    expect(within(main).queryByText(/个人版报价：100 元/)).not.toBeInTheDocument();
    await createSnippet(main, '报价回复', '工作版报价：200 元');
    expect(within(main).getByText(/工作版报价：200 元/)).toBeInTheDocument();
    expect(bridge.calls).toContain('snippets:space-1:list');
    expect(bridge.calls).toContain('snippets:space-1:create');
    await closeSnippets(main);

    fireEvent.click(screen.getByRole('button', { name: '当前空间：工作。打开空间管理' }));
    await screen.findByRole('heading', { name: '工作空间', level: 1 });
    await waitFor(() => expect(within(screen.getByRole('main')).getByRole('button', { name: '切换到「个人」' })).toBeEnabled());
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '切换到「个人」' }));
    dialog = await screen.findByRole('dialog', { name: '切换到「个人」？' });
    fireEvent.click(within(dialog).getByRole('button', { name: '切换空间' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: '返回当前平台' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工作空间', level: 1 })).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: '话术' }));
    await screen.findByRole('heading', { name: '常用话术', level: 1 });
    await waitFor(() => expect(screen.queryByText('正在读取话术…')).not.toBeInTheDocument());
    main = screen.getByRole('main');
    expect(main.querySelector('[data-snippets-workspace]')).toHaveTextContent('个人');
    expect(within(main).getByText(/个人版报价：100 元/)).toBeInTheDocument();
    expect(within(main).queryByText(/工作版报价：200 元/)).not.toBeInTheDocument();
  });
});

describe('话术面板的多语言资源', () => {
  it('shows English labels and workspace context when English is selected', async () => {
    const bridge = new FakeBridge();
    bridge.preferences = { theme: 'dark', languages: { ui: 'en', web: 'interface' } };
    const { main } = await openSnippets(bridge, 'Saved replies', 'Snippets');
    expect(within(main).getByText('Current workspace')).toBeInTheDocument();
    expect(main.querySelector('[data-snippets-workspace]')).toHaveTextContent('个人');
    expect(within(main).getByText('No snippets in this workspace yet.')).toBeInTheDocument();
    expect(within(main).getByRole('searchbox', { name: 'Search snippets' })).toBeInTheDocument();
    fireEvent.click(within(main).getAllByRole('button', { name: 'New snippet' })[0]);
    const dialog = await screen.findByRole('dialog', { name: 'New snippet' });
    expect(within(dialog).getByLabelText('Title')).toBeInTheDocument();
    expect(within(dialog).getByLabelText('Content')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Cancel' })).toBeEnabled();
    expect(within(dialog).getByRole('button', { name: 'Create' })).toBeEnabled();
  });
});

it('reveals a saved snippet when the previous filter would hide it', async () => {
  const { main } = await openSnippets(new FakeBridge());
  await createSnippet(main, '旧回复', '原文');
  const search = within(main).getByRole('searchbox');
  fireEvent.change(search, { target: { value: '旧回复' } });
  await createSnippet(main, '新回复', '新内容');
  expect(search).toHaveValue('');
  expect(within(main).getByRole('heading', { name: '新回复' })).toBeInTheDocument();
});
