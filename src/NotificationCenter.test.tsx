import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { MailAccount, MailCapabilities, NotificationEvent } from './mail';
import { FakeBridge } from './test/FakeBridge';
import { NotificationCenterOverlay, NotificationCenterPage } from './NotificationCenterPage';

const account: MailAccount = {
  scope: { workspaceId: 'default', accountId: '10000000-0000-4000-8000-000000000001' },
  displayName: 'Demo Mail',
  address: 'demo@example.invalid',
  connection: {
    mode: 'standard',
    imap: { host: 'imap.example.invalid', port: 993, tls: 'implicit', auth: 'appPassword' },
    smtp: null,
  },
  createdAtMs: 1,
};

const readOnlyCaps: MailCapabilities = {
  read: true,
  idle: true,
  incrementalSync: true,
  markRead: false,
  star: true,
  moveMessages: false,
  archiveMessages: false,
  deleteMessages: false,
  smtpSubmission: false,
};

const events: NotificationEvent[] = [
  {
    id: 'm1',
    workspaceId: 'default',
    origin: {
      source: 'mail',
      accountId: account.scope.accountId,
      remoteId: { folder: 'INBOX', uidValidity: 1, uid: 10 },
    },
    kind: 'newMail',
    title: 'VeryLongSubject'.repeat(8),
    sender: 'very-long-sender-address@subdomain.example.invalid',
    occurredAtMs: 100,
    unread: true,
    state: 'pending',
  },
  {
    id: 's1',
    workspaceId: 'default',
    origin: { source: 'social', platform: 'x', eventId: 'evt-1' },
    kind: 'webNotification',
    title: 'X web alert',
    sender: null,
    occurredAtMs: 200,
    unread: false,
    state: 'shown',
  },
];

test('filters by source, unread state, hides unsupported mail actions and handles mute/open', () => {
  const onToggleRead = vi.fn();
  const onToggleMute = vi.fn();
  const onDismiss = vi.fn();
  const onOpenSite = vi.fn();
  const onMailAction = vi.fn();

  render(
    <NotificationCenterPage
      ui="zhHans"
      workspaceId="default"
      events={events}
      accounts={[account]}
      capabilities={{ [account.scope.accountId]: readOnlyCaps }}
      links={{ [account.scope.accountId]: 'disconnected' }}
      mutedSources={['x']}
      onToggleRead={onToggleRead}
      onToggleMute={onToggleMute}
      onDismiss={onDismiss}
      onOpenSite={onOpenSite}
      onMailAction={onMailAction}
    />,
  );

  expect(screen.getByText(/已断线，正在重连/)).toBeInTheDocument();
  expect(screen.getByText('声音已静音')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: '标星' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: '删除' })).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: '移动' })).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole('button', { name: '打开原平台' }));
  expect(onOpenSite).toHaveBeenCalledWith('x');

  fireEvent.click(screen.getByLabelText('仅未读'));
  expect(screen.queryByText('X web alert')).not.toBeInTheDocument();
  expect(screen.getByText('VeryLongSubject'.repeat(8))).toBeInTheDocument();
});

test('renders English copy and empty state', () => {
  render(
    <NotificationCenterPage
      ui="en"
      workspaceId="default"
      events={[]}
      accounts={[]}
      capabilities={{}}
      links={{}}
      mutedSources={[]}
      onToggleRead={() => {}}
      onToggleMute={() => {}}
      onDismiss={() => {}}
      onOpenSite={() => {}}
    />,
  );

  expect(screen.getByText('Notification center')).toBeInTheDocument();
  expect(screen.getByText('No notifications match the current filter.')).toBeInTheDocument();
});

test('offers a direct open-mail action with the event account and remote id', () => {
  const onOpenMail = vi.fn();
  render(
    <NotificationCenterPage
      ui="zhHans"
      workspaceId="default"
      events={events}
      accounts={[account]}
      capabilities={{ [account.scope.accountId]: readOnlyCaps }}
      links={{}}
      mutedSources={[]}
      onToggleRead={() => {}}
      onDismiss={() => {}}
      onOpenSite={() => {}}
      onOpenMail={onOpenMail}
    />,
  );
  fireEvent.click(screen.getByRole('button', { name: '打开邮件' }));
  expect(onOpenMail).toHaveBeenCalledWith(account.scope.accountId, {
    folder: 'INBOX',
    uidValidity: 1,
    uid: 10,
  });
});

test('requires confirmation for single/batch mail delete & move, filters out social/hidden items, and mutes idempotently', () => {
  const writableCaps: MailCapabilities = {
    ...readOnlyCaps,
    moveMessages: true,
    archiveMessages: true,
    deleteMessages: true,
  };
  const onSetSourceMuted = vi.fn();
  const onMailAction = vi.fn();
  const onResolveConflict = vi.fn();
  render(
    <NotificationCenterPage
      ui="zhHans"
      workspaceId="default"
      workspaceName="个人"
      events={events}
      accounts={[account]}
      capabilities={{ [account.scope.accountId]: writableCaps }}
      links={{ [account.scope.accountId]: 'conflict' }}
      mutedSources={['x']}
      onToggleRead={() => {}}
      onSetSourceMuted={onSetSourceMuted}
      onDismiss={() => {}}
      onOpenSite={() => {}}
      onMailAction={onMailAction}
      onResolveConflict={onResolveConflict}
    />,
  );

  // Single delete requires confirmation dialog first
  fireEvent.click(screen.getByRole('button', { name: '删除' }));
  expect(onMailAction).not.toHaveBeenCalled();
  expect(screen.getByRole('dialog')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '取消' }));

  // Single move focuses target folder input inside confirmation dialog and supports Escape
  fireEvent.click(screen.getByRole('button', { name: '移动' }));
  const folderInput = screen.getByLabelText('目标文件夹');
  expect(folderInput).toHaveFocus();
  fireEvent.keyDown(folderInput, { key: 'Escape' });
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '移动' }));
  fireEvent.change(screen.getByLabelText('目标文件夹'), { target: { value: 'Projects' } });
  fireEvent.click(screen.getByRole('button', { name: '确认执行' }));
  expect(onMailAction).toHaveBeenCalledWith('m1', 'moveMessages', 'Projects');
  onMailAction.mockClear();

  // Selecting social + mail items: batch delete must only count and act on eligible mail item
  fireEvent.click(screen.getByLabelText('select-m1'));
  fireEvent.click(screen.getByLabelText('select-s1'));
  fireEvent.click(screen.getByRole('button', { name: '批量删除' }));
  expect(screen.getByRole('dialog')).toHaveTextContent('1 封邮件');
  fireEvent.click(screen.getByRole('button', { name: '确认执行' }));
  expect(onMailAction).toHaveBeenCalledTimes(1);
  expect(onMailAction).toHaveBeenCalledWith('m1', 'deleteMessages', undefined);
  onMailAction.mockClear();

  // Batch mute sets muted=true idempotently (never unmutes already-muted 'x')
  // Note: m1 was unselected after batch delete, while s1 remains selected.
  fireEvent.click(screen.getByLabelText('select-m1'));
  fireEvent.click(screen.getAllByRole('button', { name: '静音来源' })[0]);
  expect(onSetSourceMuted).toHaveBeenCalledWith('mail', true);
  expect(onSetSourceMuted).toHaveBeenCalledWith('x', true);

  // Hiding selected mail via filter excludes it from batch operations
  fireEvent.change(screen.getByLabelText('类型'), { target: { value: 'webNotification' } });
  expect(screen.queryByRole('button', { name: '批量删除' })).not.toBeInTheDocument();

  // Conflict recovery requires confirmation
  fireEvent.click(screen.getByRole('button', { name: '重置冲突游标' }));
  expect(onResolveConflict).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: '确认执行' }));
  expect(onResolveConflict).toHaveBeenCalledWith(account.scope.accountId, 'INBOX');
});

test('sends one read and one dismiss command for the selected notifications', async () => {
  const bridge = new FakeBridge();
  bridge.notificationEvents.set('default', Array.from({ length: 20 }, (_, i) => ({ ...events[1], id: `s${i}`, unread: true })));
  const calls = vi.spyOn(bridge, 'notifications');
  render(<NotificationCenterOverlay bridge={bridge} ui="en" workspaceId="default" onOpenSite={vi.fn()} onClose={vi.fn()} />);
  fireEvent.click(await screen.findByLabelText('Select all'));
  const batch = within(screen.getByLabelText('batch-actions'));
  await act(async () => fireEvent.click(batch.getByText('Mark read')));
  expect(calls.mock.calls.filter(([, action]) => action.kind === 'setEventsRead')).toHaveLength(1);
  expect(bridge.notificationEvents.get('default')?.every(e => !e.unread)).toBe(true);
  await act(async () => fireEvent.click(batch.getByText('Dismiss')));
  expect(calls.mock.calls.filter(([, action]) => action.kind === 'dismissEvents')).toHaveLength(1);
  expect(screen.queryByText('X web alert')).toBeNull();
});

test('a hidden mail item cannot be confirmed after filtering; IME Escape keeps the dialog open', () => {
  const onMailAction = vi.fn();
  render(<NotificationCenterPage ui="zhHans" workspaceId="default" events={events} accounts={[account]}
    capabilities={{ [account.scope.accountId]: { ...readOnlyCaps, moveMessages: true } }}
    links={{}} mutedSources={[]} onToggleRead={vi.fn()} onDismiss={vi.fn()} onOpenSite={vi.fn()} onMailAction={onMailAction} />);
  fireEvent.click(screen.getByText('移动'));
  fireEvent.keyDown(screen.getByLabelText('目标文件夹'), { key: 'Escape', isComposing: true });
  expect(screen.queryByRole('dialog')).not.toBeNull();
  fireEvent.change(screen.getByLabelText('类型'), { target: { value: 'webNotification' } });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(onMailAction).not.toHaveBeenCalled();
});

test('a refresh cannot supersede an in-flight dismiss', async () => {
  const bridge = new FakeBridge();
  bridge.notificationEvents.set('default', [{ ...events[1] }]);
  render(<NotificationCenterOverlay bridge={bridge} ui="en" workspaceId="default" onOpenSite={vi.fn()} onClose={vi.fn()} />);
  fireEvent.click(await screen.findByLabelText('Select all'));
  let resume!: () => void;
  const wait = new Promise<void>(resolve => { resume = resolve; });
  const original = bridge.notifications.bind(bridge);
  const calls = vi.spyOn(bridge, 'notifications').mockImplementation(async (...args) => {
    await wait;
    return original(...args);
  });
  fireEvent.click(within(screen.getByLabelText('batch-actions')).getByText('Dismiss'));
  fireEvent.click(screen.getByText('Refresh'));
  expect(calls).toHaveBeenCalledTimes(1);
  await act(async () => resume());
  expect(screen.queryByText('X web alert')).toBeNull();
});
