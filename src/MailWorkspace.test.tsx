import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { App } from './App';
import type { MailBody, MailCapabilities, MailMessage } from './mail';
import { FakeBridge } from './test/FakeBridge';

test('opens mail workspace from rail button and Ctrl+5, and closes back to platform', async () => {
  const bridge = new FakeBridge();
  render(<App bridge={bridge} systemLocale="zh-CN" />);

  const mailButton = await screen.findByRole('button', { name: '邮箱' });
  expect(mailButton).toHaveAttribute('title', '邮箱 · Ctrl+5');

  fireEvent.click(mailButton);
  await waitFor(() => {
    expect(screen.getByRole('main', { name: '邮箱工作台' })).toBeInTheDocument();
  });
  expect(mailButton).toHaveAttribute('aria-pressed', 'true');

  fireEvent.click(screen.getByRole('button', { name: '返回平台' }));
  await waitFor(() => {
    expect(screen.queryByRole('main', { name: '邮箱工作台' })).not.toBeInTheDocument();
  });

  fireEvent.keyDown(window, { key: '5', ctrlKey: true });
  await waitFor(() => {
    expect(screen.getByRole('main', { name: '邮箱工作台' })).toBeInTheDocument();
  });
});

test('switches to webmail account and triggers embedded mount and detach', async () => {
  const bridge = new FakeBridge();
  await bridge.mailAccounts('default', {
    kind: 'addWeb',
    displayName: 'Test Webmail',
    address: 'web@example.invalid',
    webmailUrl: 'https://mail.example.invalid/',
  });

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  const mailButton = await screen.findByRole('button', { name: '邮箱' });
  fireEvent.click(mailButton);

  await waitFor(() => {
    expect(screen.getByText(/隔离 WebView2/)).toBeInTheDocument();
  });
  expect(bridge.calls.some((call) => call.endsWith(':openEmbeddedWebmail'))).toBe(true);
  expect(bridge.calls.some((call) => call.endsWith(':closeEmbeddedWebmail'))).toBe(false);

  fireEvent.click(screen.getByRole('button', { name: '拆出独立窗口' }));
  await waitFor(() => {
    expect(bridge.calls.some((call) => call.endsWith(':detachWebmail'))).toBe(true);
  });
});

test('updates credentials without echoing secret and copies workspace snippet to clipboard', async () => {
  const bridge = new FakeBridge();
  await bridge.mailAccounts('default', {
    kind: 'addStandard',
    displayName: 'Work IMAP',
    address: 'work@example.invalid',
    login: 'work@example.invalid',
    imap: { host: 'imap.example.invalid', port: 993, tls: 'implicit', auth: 'appPassword' },
    smtp: null,
    password: 'old-synthetic-secret',
  });
  await bridge.snippets('default', {
    kind: 'create',
    title: '跟进模板',
    content: '您好，这边已收到您的邮件。',
  });

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));

  await waitFor(() => {
    expect(screen.getByRole('button', { name: '更新凭据' })).toBeInTheDocument();
  });

  fireEvent.click(screen.getByRole('button', { name: '更新凭据' }));
  const secretInput = screen.getByLabelText('新凭据（保存后不回显）');
  fireEvent.change(secretInput, { target: { value: 'new-synthetic-secret' } });
  fireEvent.click(screen.getByRole('button', { name: '保存凭据' }));

  await waitFor(() => {
    expect(screen.getByText('凭据已更新。')).toBeInTheDocument();
  });
  expect(bridge.calls.some((call) => call.endsWith(':updateCredentials'))).toBe(true);

  const main = screen.getByRole('main', { name: '邮箱工作台' });
  fireEvent.click(within(main).getByRole('button', { name: '话术' }));
  const snippetBtn = await within(main).findByRole('button', { name: '跟进模板' });
  fireEvent.click(snippetBtn);

  await waitFor(() => {
    expect(screen.getByText('已复制话术到剪贴板。')).toBeInTheDocument();
  });
  expect(bridge.calls.some((call) => call.startsWith('copy_text'))).toBe(true);
});

async function addStandardAccount(bridge: FakeBridge, name: string, address: string) {
  const state = await bridge.mailAccounts('default', {
    kind: 'addStandard',
    displayName: name,
    address,
    login: address,
    imap: { host: 'imap.example.invalid', port: 993, tls: 'implicit', auth: 'appPassword' },
    smtp: null,
    password: 'synthetic-secret',
  });
  return state.accounts[state.accounts.length - 1];
}

function messageFor(accountId: string, uid: number, subject: string): MailMessage {
  return {
    scope: { workspaceId: 'default', accountId },
    remoteId: { folder: 'INBOX', uidValidity: 1, uid },
    subject,
    sender: 'sender@example.invalid',
    receivedAtMs: 1,
    flags: { seen: false, flagged: false, answered: false, deleted: false },
    notificationState: 'pending',
  };
}

function bodyFor(message: MailMessage, text: string | null, html: string | null): MailBody {
  return {
    scope: message.scope,
    remoteId: message.remoteId,
    subject: message.subject,
    sender: message.sender,
    receivedAtMs: message.receivedAtMs,
    text,
    sanitizedHtml: html,
    blockedRemoteImages: 0,
    remoteImagesAllowed: false,
    truncated: false,
    rawBytes: 1,
  };
}

test('switching mail accounts clears the previous selected message, body and secret input', async () => {
  const bridge = new FakeBridge();
  const a = await addStandardAccount(bridge, 'Account A', 'a@example.invalid');
  const b = await addStandardAccount(bridge, 'Account B', 'b@example.invalid');
  const message = messageFor(a.scope.accountId, 10, 'Only in account A');
  bridge.mailMessages.set(`default:${a.scope.accountId}:INBOX`, [message]);
  bridge.mailBodies.set(
    `default:${a.scope.accountId}:INBOX:1:10`,
    bodyFor(message, 'Private body of account A', null),
  );

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));
  const subject = await screen.findByText('Only in account A');
  fireEvent.click(subject.closest('button')!);
  await screen.findByText('Private body of account A');

  fireEvent.click(screen.getByRole('button', { name: '更新凭据' }));
  fireEvent.change(screen.getByLabelText('新凭据（保存后不回显）'), {
    target: { value: 'secret-for-a' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Account B' }));

  await waitFor(() => {
    expect(screen.queryByText('Only in account A')).not.toBeInTheDocument();
  });
  expect(screen.queryByText('Private body of account A')).not.toBeInTheDocument();
  expect(screen.queryByDisplayValue('secret-for-a')).not.toBeInTheDocument();
  expect(b.scope.accountId).not.toBe(a.scope.accountId);
});

test('syncs the selected account on entry and loads server folders', async () => {
  const bridge = new FakeBridge();
  await addStandardAccount(bridge, 'Inbox', 'inbox@example.invalid');

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));

  await waitFor(() => {
    expect(bridge.calls).toContain('mail_workspace:default:listFolders');
    expect(bridge.calls).toContain('mail_workspace:default:syncFolder');
  });
  expect(screen.getByRole('button', { name: 'Archive' })).toBeInTheDocument();
});

test('renders write actions only from capabilities and confirms archive before sending', async () => {
  const bridge = new FakeBridge();
  const account = await addStandardAccount(bridge, 'Gated', 'gated@example.invalid');
  const message = messageFor(account.scope.accountId, 20, 'Gated subject');
  bridge.mailMessages.set(`default:${account.scope.accountId}:INBOX`, [message]);
  bridge.mailBodies.set(
    `default:${account.scope.accountId}:INBOX:1:20`,
    bodyFor(message, 'Gated body', null),
  );
  const caps: MailCapabilities = {
    read: true,
    idle: true,
    incrementalSync: true,
    markRead: false,
    star: false,
    moveMessages: false,
    archiveMessages: true,
    deleteMessages: false,
    smtpSubmission: false,
  };
  bridge.mailCapabilities.set('default', { [account.scope.accountId]: caps });

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));
  fireEvent.click((await screen.findByText('Gated subject')).closest('button')!);
  await screen.findByText('Gated body');

  expect(screen.queryByRole('button', { name: '删除' })).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: '标为已读' })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: '归档' }));
  expect(bridge.calls.some((call) => call.endsWith(':applyMessageAction'))).toBe(false);
  const dialog = screen.getByRole('dialog');
  fireEvent.click(within(dialog).getByRole('button', { name: '归档' }));
  await waitFor(() => {
    expect(bridge.calls.some((call) => call.endsWith(':applyMessageAction'))).toBe(true);
  });
});

test('keeps the selected message state in sync after marking it read', async () => {
  const bridge = new FakeBridge();
  const account = await addStandardAccount(bridge, 'Read state', 'read@example.invalid');
  const message = messageFor(account.scope.accountId, 40, 'Unread subject');
  bridge.mailMessages.set(`default:${account.scope.accountId}:INBOX`, [message]);
  bridge.mailBodies.set(
    `default:${account.scope.accountId}:INBOX:1:40`,
    bodyFor(message, 'Unread body', null),
  );
  bridge.mailCapabilities.set('default', {
    [account.scope.accountId]: {
      read: true,
      idle: true,
      incrementalSync: true,
      markRead: true,
      star: false,
      moveMessages: false,
      archiveMessages: false,
      deleteMessages: false,
      smtpSubmission: false,
    },
  });

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));
  fireEvent.click((await screen.findByText('Unread subject')).closest('button')!);
  await screen.findByText('Unread body');

  fireEvent.click(screen.getByRole('button', { name: '标为已读' }));
  await waitFor(() => {
    expect(screen.getByRole('button', { name: '标为未读' })).toBeInTheDocument();
  });
});

test('routes sanitized HTML link clicks through the shell external-link confirmation bridge', async () => {
  const bridge = new FakeBridge();
  const account = await addStandardAccount(bridge, 'Links', 'links@example.invalid');
  const message = messageFor(account.scope.accountId, 30, 'Link subject');
  bridge.mailMessages.set(`default:${account.scope.accountId}:INBOX`, [message]);
  bridge.mailBodies.set(
    `default:${account.scope.accountId}:INBOX:1:30`,
    bodyFor(
      message,
      null,
      '<p>Hello <a href="https://example.org/doc" rel="noopener noreferrer" target="_blank" data-external-link="true">Example link</a></p>',
    ),
  );

  render(<App bridge={bridge} systemLocale="zh-CN" />);
  fireEvent.click(await screen.findByRole('button', { name: '邮箱' }));
  fireEvent.click((await screen.findByText('Link subject')).closest('button')!);
  const link = await screen.findByRole('link', { name: 'Example link' });
  fireEvent.click(link);
  await waitFor(() => {
    expect(bridge.calls).toContain('open_external_link:https://example.org/doc');
  });
});
