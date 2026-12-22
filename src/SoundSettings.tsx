import { useEffect, useRef, useState } from 'react';
import type { AppBridge } from './bridge';
import type { ResolvedUi } from './i18n';
import { SITE_NAMES, SITE_ORDER, type SiteId } from './model';
import type { PreviewAudio, SoundRule, SoundSettingsData, Source } from './notifications';

export type { SoundRule, SoundSettingsData };

const DEFAULT_RULE: SoundRule = { soundId: 'system', volume: 80, muted: false };
const SOURCES: readonly Source[] = ['mail', 'application', ...SITE_ORDER];
const MAX_AUDIO_BYTES = 5 * 1024 * 1024;

export function resolveSoundRule(
  settings: SoundSettingsData,
  workspaceId: string,
  source: Source,
): SoundRule {
  const effective: SoundRule = { ...settings.global };
  const ws = settings.workspace[workspaceId];
  if (ws) {
    if (ws.soundId) effective.soundId = ws.soundId;
    effective.volume = ws.volume;
    effective.muted = ws.muted;
  }
  const src = settings.sources[source];
  if (src) {
    if (src.soundId) effective.soundId = src.soundId;
    effective.volume = src.volume;
    effective.muted = src.muted;
  }
  return effective;
}

export function validateAudioFileName(fileName: string, size: number): string | null {
  if (!fileName || fileName.includes('..') || /[\\/\0]/.test(fileName)) {
    return 'invalid_audio_path';
  }
  if (size <= 0 || size > MAX_AUDIO_BYTES) {
    return 'invalid_audio_size';
  }
  const lower = fileName.toLowerCase();
  if (!lower.endsWith('.wav') && !lower.endsWith('.mp3')) {
    return 'unsupported_audio_extension';
  }
  return null;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = '';
  const step = 0x8000;
  for (let i = 0; i < bytes.length; i += step) {
    binary += String.fromCharCode(...bytes.subarray(i, i + step));
  }
  return btoa(binary);
}

function playPreviewAudio(preview: PreviewAudio) {
  if (preview.skipped || preview.volume <= 0) return;
  const vol = Math.max(0, Math.min(1, preview.volume / 100));
  if (preview.dataBase64 && preview.mime && typeof Audio !== 'undefined') {
    try {
      const audio = new Audio(`data:${preview.mime};base64,${preview.dataBase64}`);
      audio.volume = vol;
      void audio.play().catch(() => {});
    } catch {
      // Ignore playback failures in headless test environments.
    }
    return;
  }
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = 'sine';
    osc.frequency.value = 880;
    gain.gain.value = vol * 0.2;
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.14);
    osc.onended = () => {
      void ctx.close().catch(() => {});
    };
  } catch {
    // Ignore when WebAudio is unavailable.
  }
}

const COPY: Record<
  ResolvedUi,
  {
    title: string;
    subtitle: string;
    global: string;
    workspace: string;
    source: string;
    systemDefault: string;
    volume: string;
    mute: string;
    preview: string;
    previewMuted: string;
    previewPlayed: string;
    importAudio: string;
    importOk: string;
    importErr: string;
    saveErr: string;
    mail: string;
    application: string;
    priorityHint: string;
    open: string;
    hide: string;
  }
> = {
  zhHans: {
    title: '提示音设置',
    subtitle: '支持全局、工作空间与来源三级配置；优先级：单来源 > 工作空间 > 全局。',
    global: '全局默认',
    workspace: '当前工作空间',
    source: '单来源覆盖',
    systemDefault: '系统默认音',
    volume: '音量',
    mute: '静音',
    preview: '试听',
    previewMuted: '当前来源已静音，未播放试听。',
    previewPlayed: '已触发试听（{sound} · 音量 {volume}%）。',
    importAudio: '导入音频（.wav / .mp3，≤5MB）',
    importOk: '音频已通过校验并保存到本机目录，可在列表中选择。',
    importErr: '音频校验未通过：{code}',
    saveErr: '提示音设置保存失败，请重试。',
    mail: '邮箱',
    application: '应用状态',
    priorityHint: '网页自身声音由站点和 WebView2 管理，导入音频与标题不会写入日志。',
    open: '管理提示音',
    hide: '收起',
  },
  zhHant: {
    title: '提示音設定',
    subtitle: '支援全域、工作空間與來源三級設定；優先順序：單一來源 > 工作空間 > 全域。',
    global: '全域預設',
    workspace: '目前工作空間',
    source: '單一來源覆寫',
    systemDefault: '系統預設音',
    volume: '音量',
    mute: '靜音',
    preview: '試聽',
    previewMuted: '目前來源已靜音，未播放試聽。',
    previewPlayed: '已觸發試聽（{sound} · 音量 {volume}%）。',
    importAudio: '匯入音訊（.wav / .mp3，≤5MB）',
    importOk: '音訊已通過驗證並儲存至本機目錄，可在清單中選擇。',
    importErr: '音訊驗證未通過：{code}',
    saveErr: '提示音設定儲存失敗，請重試。',
    mail: '郵箱',
    application: '應用程式狀態',
    priorityHint: '網頁自身聲音由網站與 WebView2 管理，匯入音訊與標題不會寫入日誌。',
    open: '管理提示音',
    hide: '收合',
  },
  en: {
    title: 'Sound settings',
    subtitle: 'Three-tier rules: per-source overrides workspace, which overrides global default.',
    global: 'Global default',
    workspace: 'Current workspace',
    source: 'Per-source override',
    systemDefault: 'System default',
    volume: 'Volume',
    mute: 'Mute',
    preview: 'Preview',
    previewMuted: 'This source is muted; preview skipped.',
    previewPlayed: 'Preview played ({sound} · volume {volume}%).',
    importAudio: 'Import audio (.wav / .mp3, ≤5MB)',
    importOk: 'Audio validated and saved locally. Select it from the list.',
    importErr: 'Audio validation failed: {code}',
    saveErr: 'Could not save sound settings. Try again.',
    mail: 'Mail',
    application: 'App status',
    priorityHint:
      'Web page sounds are managed by each site. Audio names and alert titles are never logged.',
    open: 'Manage sounds',
    hide: 'Collapse',
  },
};

export interface SoundSettingsProps {
  ui: ResolvedUi;
  workspaceId: string;
  bridge?: AppBridge;
  disabled?: boolean;
  collapsible?: boolean;
  initial?: SoundSettingsData;
  onChange?: (next: SoundSettingsData) => void;
  onPreview?: (source: Source, rule: SoundRule) => void;
}

export function SoundSettings({
  ui,
  workspaceId,
  bridge,
  disabled = false,
  collapsible = Boolean(bridge),
  initial,
  onChange,
  onPreview,
}: SoundSettingsProps) {
  const c = COPY[ui];
  const [expanded, setExpanded] = useState(!collapsible);
  const [settings, setSettings] = useState<SoundSettingsData>(
    initial ?? { global: { ...DEFAULT_RULE }, workspace: {}, sources: {} },
  );
  const [imported, setImported] = useState<string[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const version = useRef(0);

  useEffect(() => {
    if (!bridge || !expanded) return;
    const rev = ++version.current;
    void bridge
      .notifications(workspaceId, { kind: 'status' })
      .then((res) => {
        if (rev !== version.current || res.workspace !== workspaceId) return;
        if (res.soundSettings) setSettings(res.soundSettings);
        if (res.importedSounds) setImported(res.importedSounds);
      })
      .catch(() => {
        // Keep defaults if storage hasn't been initialized yet.
      });
    return () => {
      version.current += 1;
    };
  }, [bridge, workspaceId, expanded]);

  const options = ['system', ...imported];

  function sourceLabel(src: Source): string {
    if (src === 'mail') return c.mail;
    if (src === 'application') return c.application;
    return SITE_NAMES[src as SiteId];
  }

  async function persist(next: SoundSettingsData) {
    setSettings(next);
    onChange?.(next);
    if (!bridge) return;
    const rev = ++version.current;
    setBusy(true);
    try {
      const res = await bridge.notifications(workspaceId, {
        kind: 'saveSoundSettings',
        settings: next,
      });
      if (rev !== version.current || res.workspace !== workspaceId) return;
      if (res.soundSettings) setSettings(res.soundSettings);
      if (res.importedSounds) setImported(res.importedSounds);
    } catch {
      if (rev === version.current) setStatus(c.saveErr);
    } finally {
      if (rev === version.current) setBusy(false);
    }
  }

  function updateGlobal(patch: Partial<SoundRule>) {
    const next: SoundSettingsData = { ...settings, global: { ...settings.global, ...patch } };
    void persist(next);
  }

  function updateWorkspace(patch: Partial<SoundRule>) {
    const base = settings.workspace[workspaceId] ?? { ...settings.global };
    const next: SoundSettingsData = {
      ...settings,
      workspace: { ...settings.workspace, [workspaceId]: { ...base, ...patch } },
    };
    void persist(next);
  }

  function updateSource(src: Source, patch: Partial<SoundRule>) {
    const base = settings.sources[src] ?? resolveSoundRule(settings, workspaceId, src);
    const next: SoundSettingsData = {
      ...settings,
      sources: { ...settings.sources, [src]: { ...base, ...patch } },
    };
    void persist(next);
  }

  async function handlePreview(src: Source) {
    const rule = resolveSoundRule(settings, workspaceId, src);
    if (rule.muted || rule.volume <= 0) {
      setStatus(c.previewMuted);
      return;
    }
    onPreview?.(src, rule);
    if (bridge) {
      const rev = ++version.current;
      try {
        const res = await bridge.notifications(workspaceId, { kind: 'previewSound', source: src });
        if (rev !== version.current || res.workspace !== workspaceId) return;
        const preview = res.preview;
        if (preview?.skipped) {
          setStatus(c.previewMuted);
          return;
        }
        if (preview) {
          playPreviewAudio(preview);
        }
      } catch {
        if (rev === version.current) setStatus(c.saveErr);
        return;
      }
    }
    setStatus(
      c.previewPlayed
        .replace(
          '{sound}',
          rule.soundId === 'system' || !rule.soundId ? c.systemDefault : rule.soundId,
        )
        .replace('{volume}', String(rule.volume)),
    );
  }

  async function handleImport(file: File | undefined) {
    if (!file) return;
    const err = validateAudioFileName(file.name, file.size);
    if (err) {
      setStatus(c.importErr.replace('{code}', err));
      return;
    }
    if (!bridge) {
      setImported((prev) => (prev.includes(file.name) ? prev : [...prev, file.name]));
      setStatus(c.importOk);
      return;
    }
    const rev = ++version.current;
    setBusy(true);
    try {
      const buffer = await file.arrayBuffer();
      const bytesBase64 = bytesToBase64(new Uint8Array(buffer));
      const res = await bridge.notifications(workspaceId, {
        kind: 'importAudio',
        fileName: file.name,
        bytesBase64,
      });
      if (rev !== version.current || res.workspace !== workspaceId) return;
      if (res.importedSounds) setImported(res.importedSounds);
      setStatus(c.importOk);
    } catch (e) {
      if (rev === version.current) {
        const code = e instanceof Error ? e.message : 'invalid_audio_format';
        setStatus(c.importErr.replace('{code}', code));
      }
    } finally {
      if (rev === version.current) setBusy(false);
    }
  }

  const wsRule = settings.workspace[workspaceId] ?? settings.global;

  return (
    <section className="settings-card sound-settings" aria-label={c.title}>
      <div className="settings-card-head">
        <div>
          <h2>{c.title}</h2>
          <p>{c.subtitle}</p>
        </div>
        {collapsible && (
          <button
            type="button"
            className="alerts-toggle"
            disabled={disabled}
            aria-expanded={expanded}
            onClick={() => setExpanded((prev) => !prev)}
          >
            {expanded ? c.hide : c.open}
          </button>
        )}
      </div>

      {expanded && (
      <>
      <fieldset disabled={disabled || busy} className="sound-fieldset">
        <div className="sound-row">
          <strong>{c.global}</strong>
          <select
            aria-label={`${c.global} sound`}
            value={settings.global.soundId ?? 'system'}
            onChange={(e) => updateGlobal({ soundId: e.target.value })}
          >
            {options.map((id) => (
              <option key={id} value={id}>
                {id === 'system' ? c.systemDefault : id}
              </option>
            ))}
          </select>
          <input
            type="range"
            min={0}
            max={100}
            aria-label={`${c.global} ${c.volume}`}
            value={settings.global.volume}
            onChange={(e) => updateGlobal({ volume: Number(e.target.value) })}
          />
          <label>
            <input
              type="checkbox"
              aria-label={`${c.global} ${c.mute}`}
              checked={settings.global.muted}
              onChange={(e) => updateGlobal({ muted: e.target.checked })}
            />
            {c.mute}
          </label>
        </div>

        <div className="sound-row">
          <strong>{c.workspace}</strong>
          <select
            aria-label={`${c.workspace} sound`}
            value={wsRule.soundId ?? 'system'}
            onChange={(e) => updateWorkspace({ soundId: e.target.value })}
          >
            {options.map((id) => (
              <option key={id} value={id}>
                {id === 'system' ? c.systemDefault : id}
              </option>
            ))}
          </select>
          <input
            type="range"
            min={0}
            max={100}
            aria-label={`${c.workspace} ${c.volume}`}
            value={wsRule.volume}
            onChange={(e) => updateWorkspace({ volume: Number(e.target.value) })}
          />
          <label>
            <input
              type="checkbox"
              aria-label={`${c.workspace} ${c.mute}`}
              checked={wsRule.muted}
              onChange={(e) => updateWorkspace({ muted: e.target.checked })}
            />
            {c.mute}
          </label>
        </div>

        <div className="sound-sources">
          {SOURCES.map((src) => {
            const rule = resolveSoundRule(settings, workspaceId, src);
            const label = sourceLabel(src);
            return (
              <div key={src} className="sound-row">
                <strong>{label}</strong>
                <select
                  aria-label={`${label} sound`}
                  value={rule.soundId ?? 'system'}
                  onChange={(e) => updateSource(src, { soundId: e.target.value })}
                >
                  {options.map((id) => (
                    <option key={id} value={id}>
                      {id === 'system' ? c.systemDefault : id}
                    </option>
                  ))}
                </select>
                <label>
                  <input
                    type="checkbox"
                    aria-label={`${label} ${c.mute}`}
                    checked={rule.muted}
                    onChange={(e) => updateSource(src, { muted: e.target.checked })}
                  />
                  {c.mute}
                </label>
                <button type="button" onClick={() => void handlePreview(src)}>
                  {`${c.preview} ${label}`}
                </button>
              </div>
            );
          })}
        </div>

        <label className="sound-import">
          {c.importAudio}
          <input
            type="file"
            accept=".wav,.mp3"
            onChange={(e) => {
              void handleImport(e.target.files?.[0]);
              e.target.value = '';
            }}
          />
        </label>
      </fieldset>

      <p>{c.priorityHint}</p>
      {status && <p role="status">{status}</p>}
      </>
      )}
    </section>
  );
}
