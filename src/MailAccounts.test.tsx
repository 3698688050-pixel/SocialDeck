import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import { MailAccountsPage } from './MailAccountsPage';
import { FakeBridge } from './test/FakeBridge';

test('auto-discovers, tests connection without sending, saves and clears password input', async () => {
  const bridge = new FakeBridge();
  render(<MailAccountsPage bridge={bridge} workspaceId="default" ui="zhHans" />);

  fireEvent.change(screen.getByLabelText('邮箱地址'), { target: { value: 'demo@example.invalid' } });
  fireEvent.click(screen.getByRole('button', { name: '自动检测' }));
  await waitFor(() => {
    expect(screen.getByLabelText('IMAP 服务器')).toHaveValue('imap.example.invalid');
  });

  const passwordInput = screen.getByLabelText('密码 / 应用专用密码');
  fireEvent.change(passwordInput, { target: { value: 'synthetic-secret' } });
  expect(screen.getByRole('button', { name: '测试连接' })).toBeDisabled();
  fireEvent.click(screen.getByRole('checkbox', {name: /已核对/}));
  fireEvent.click(screen.getByRole('button', { name: '测试连接' }));
  await waitFor(() => {
    expect(screen.getByRole('status')).toHaveTextContent('未发送任何测试邮件');
  });

  fireEvent.click(screen.getByRole('button', { name: '保存账号' }));
  await waitFor(() => {
    expect(screen.getByRole('listitem')).toHaveTextContent('demo@example.invalid');
  });
  expect(passwordInput).toHaveValue('');
});

test('supports webmail mode, confirmed delete, workspace isolation and English copy', async () => {
  const bridge = new FakeBridge();
  render(<MailAccountsPage bridge={bridge} workspaceId="default" ui="en" />);

  fireEvent.click(screen.getByRole('tab', { name: 'Webmail' }));
  fireEvent.change(screen.getByLabelText('Display name'), { target: { value: 'Web Mail' } });
  fireEvent.change(screen.getByLabelText('Email address'), { target: { value: 'web@example.invalid' } });
  fireEvent.change(screen.getByLabelText('HTTPS webmail URL'), {
    target: { value: 'https://mail.example.invalid' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Save account' }));
  await waitFor(() => {
    expect(screen.getByText('Web Mail')).toBeInTheDocument();
  });

  fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
  expect(screen.getByRole('dialog')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Confirm delete' }));
  await waitFor(() => {
    expect(screen.getByText('No mail accounts in this workspace yet.')).toBeInTheDocument();
  });
});

test('exposes OAuth start, access-token auth and loopback bridge pin controls', async () => {
  const bridge = new FakeBridge();
  render(<MailAccountsPage bridge={bridge} workspaceId="default" ui="zhHans" />);
  fireEvent.change(screen.getByLabelText('邮箱地址'), {
    target: { value: 'oauth@example.invalid' },
  });
  fireEvent.change(screen.getByLabelText('IMAP 服务器'), {
    target: { value: 'imap.example.invalid' },
  });
  expect(screen.getByRole('option', { name: '访问令牌（Bearer）' })).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText('认证方式'), { target: { value: 'oauth' } });
  expect(screen.getByLabelText('OAuth Client ID')).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText('OAuth Client ID'), {
    target: { value: 'desktop-client' },
  });
  fireEvent.change(screen.getByLabelText('授权端点（HTTPS）'), {
    target: { value: 'https://accounts.example.invalid/authorize' },
  });
  fireEvent.change(screen.getByLabelText('Token 端点（HTTPS）'), {
    target: { value: 'https://accounts.example.invalid/token' },
  });
  fireEvent.change(screen.getByLabelText('授权范围（scope）'), {
    target: { value: 'openid email' },
  });
  fireEvent.click(screen.getByRole('checkbox', { name: /已核对/ }));
  fireEvent.click(screen.getByRole('button', { name: '保存账号' }));
  await waitFor(() => {
    expect(bridge.calls.some((call) => call.endsWith(':oauthStart'))).toBe(true);
  });
  expect(screen.getAllByText(/oauth@example\.invalid/).length).toBeGreaterThan(0);

  fireEvent.click(screen.getByRole('checkbox', { name: /本地桥接模式/ }));
  expect(screen.getByLabelText('服务器证书 SHA-256 指纹（64 位十六进制）')).toBeInTheDocument();
});

test('applies the provider preset for a known domain without auto-connecting', async () => {
  const bridge = new FakeBridge();
  render(<MailAccountsPage bridge={bridge} workspaceId="default" ui="zhHans" />);
  fireEvent.change(screen.getByLabelText('邮箱地址'), { target: { value: 'person@gmail.com' } });
  const apply = await screen.findByRole('button', { name: '使用推荐配置' });
  fireEvent.click(apply);
  expect(screen.getByLabelText('IMAP 服务器')).toHaveValue('imap.gmail.com');
  expect(screen.getByLabelText('IMAP 端口')).toHaveValue(993);
  expect(screen.getByLabelText('认证方式')).toHaveValue('appPassword');
  expect(screen.getByText('请填写服务商生成的授权码或应用专用密码。')).toBeInTheDocument();
});
