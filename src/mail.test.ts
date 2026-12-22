import { expect, test } from 'vitest';
import { canManageMail, type MailAccount, type MailCapabilities, type NotificationEvent } from './mail';

const scope = { workspaceId: 'default', accountId: '10000000-0000-4000-8000-000000000001' };
const account: MailAccount = {
  scope, displayName: '', address: '', createdAtMs: 1,
  connection: { mode: 'standard', imap: { host: 'mock.invalid', port: 993, tls: 'implicit', auth: 'oauth' }, smtp: null },
};
const caps: MailCapabilities = {
  read: true, idle: false, incrementalSync: true, markRead: true, star: false,
  moveMessages: false, archiveMessages: false, deleteMessages: false, smtpSubmission: false,
};
const event: NotificationEvent = {
  id: '1', workspaceId: scope.workspaceId, kind: 'newMail', state: 'pending',
  origin: { source: 'mail', accountId: scope.accountId, remoteId: { folder: 'INBOX', uidValidity: 7, uid: 11 } },
  title: '', sender: null, occurredAtMs: 1, unread: true,
};
test('requires a matching account, workspace and advertised operation', () => {
  expect(canManageMail(event, account, caps, 'markRead')).toBe(true);
  expect(canManageMail(event, account, caps, 'deleteMessages')).toBe(false);
  expect(canManageMail(event, account, null, 'markRead')).toBe(false);
  expect(canManageMail({ ...event, workspaceId: 'other' }, account, caps, 'markRead')).toBe(false);
  expect(canManageMail(event, { ...account, scope: { ...scope, accountId: 'other' } }, caps, 'markRead')).toBe(false);
});
test('web sessions and non-mail events grant no server operation', () => {
  expect(canManageMail(event, { ...account, connection: { mode: 'web' } }, caps, 'markRead')).toBe(false);
  for (const origin of [
    { source: 'social', platform: 'telegram', eventId: '1' },
    { source: 'application', accountId: scope.accountId, eventId: '1' },
  ] as const) {
    expect(canManageMail({ ...event, origin }, account, caps, 'markRead')).toBe(false);
  }
});
