import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import { NotificationSettings } from './NotificationSettings';
import { FakeBridge } from './test/FakeBridge';

test('expands, updates web notification permission, mutes a source, saves and tests', async () => {
  const bridge = new FakeBridge();
  const opened: string[] = [];
  render(
    <NotificationSettings
      workspace="default"
      bridge={bridge}
      ui="zhHans"
      disabled={false}
      onOpenSite={(site) => opened.push(site)}
    />,
  );

  fireEvent.click(screen.getByRole('button', { name: '管理通知' }));
  await waitFor(() => {
    expect(screen.getByLabelText('Windows 桌面通知')).toBeInTheDocument();
  });

  fireEvent.click(screen.getByLabelText('Windows 桌面通知'));
  fireEvent.change(screen.getByLabelText('X 网页通知权限'), { target: { value: 'allow' } });
  fireEvent.click(screen.getByLabelText('静音 新邮件'));
  fireEvent.click(screen.getByRole('button', { name: '应用通知设置' }));

  await waitFor(() => {
    expect(screen.getByText(/通知设置已保存/)).toBeInTheDocument();
  });

  fireEvent.click(screen.getByRole('button', { name: '测试桌面通知' }));
  await waitFor(() => {
    expect(screen.getByText(/仅模拟投递/)).toBeInTheDocument();
  });

  fireEvent.click(screen.getByRole('button', { name: '打开原平台 X' }));
  expect(opened).toEqual(['x']);
});
