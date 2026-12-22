import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import { resolveSoundRule, SoundSettings, validateAudioFileName } from './SoundSettings';
import { FakeBridge } from './test/FakeBridge';

test('resolves source > workspace > global priority', () => {
  const effective = resolveSoundRule(
    {
      global: { soundId: 'system', volume: 50, muted: false },
      workspace: { default: { soundId: 'ws.wav', volume: 70, muted: false } },
      sources: { mail: { soundId: null, volume: 90, muted: true } },
    },
    'default',
    'mail',
  );
  expect(effective).toEqual({ soundId: 'ws.wav', volume: 90, muted: true });
});

test('validates audio file names and previews respecting mute state', () => {
  expect(validateAudioFileName('chime.wav', 1024)).toBeNull();
  expect(validateAudioFileName('../chime.wav', 1024)).toBe('invalid_audio_path');
  expect(validateAudioFileName('run.exe', 1024)).toBe('unsupported_audio_extension');
  expect(validateAudioFileName('huge.mp3', 6 * 1024 * 1024)).toBe('invalid_audio_size');

  const onPreview = vi.fn();
  render(<SoundSettings ui="zhHans" workspaceId="default" onPreview={onPreview} />);
  fireEvent.click(screen.getByRole('button', { name: '试听 邮箱' }));
  expect(onPreview).toHaveBeenCalledTimes(1);
  expect(screen.getByRole('status')).toHaveTextContent('已触发试听');

  fireEvent.click(screen.getByLabelText('邮箱 静音'));
  fireEvent.click(screen.getByRole('button', { name: '试听 邮箱' }));
  expect(onPreview).toHaveBeenCalledTimes(1);
  expect(screen.getByRole('status')).toHaveTextContent('已静音');
});

test('persists sound settings and imports real audio bytes through bridge', async () => {
  const bridge = new FakeBridge();
  render(<SoundSettings ui="zhHans" workspaceId="default" bridge={bridge} />);
  fireEvent.click(screen.getByRole('button', { name: '管理提示音' }));
  await waitFor(() => expect(bridge.calls).toContain('notifications:default:status'));

  const wavBytes = new Uint8Array(44);
  wavBytes.set([0x52, 0x49, 0x46, 0x46], 0);
  wavBytes.set([0x57, 0x41, 0x56, 0x45], 8);
  wavBytes.set([0x66, 0x6d, 0x74, 0x20], 12);
  const file = new File([wavBytes], 'ping.wav', { type: 'audio/wav' });
  Object.defineProperty(file, 'arrayBuffer', {
    value: async () => wavBytes.buffer,
  });
  const input = screen.getByLabelText(/导入音频/);
  fireEvent.change(input, { target: { files: [file] } });
  await waitFor(() => expect(bridge.calls).toContain('notifications:default:importAudio'));
  expect(screen.getByRole('status')).toHaveTextContent('已通过校验并保存到本机目录');
  expect(bridge.importedSounds.length).toBe(1);
});
