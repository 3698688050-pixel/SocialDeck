import { Fragment, memo, useCallback, useEffect, useState } from 'react';
import { flushSync } from 'react-dom';
import type { AppBridge } from './bridge';
import { tauriBridge } from './bridge';
import { BrandIcon, DisconnectedIcon, GearIcon, RefreshIcon, SiteIcon } from './icons';
import type { SettingsNotice } from './SettingsPage';
import { SettingsPage } from './SettingsPage';
import type { SiteId, Snapshot, Theme } from './model';
import { PHASE_LABELS, SITE_NAMES, SITE_ORDER } from './model';

export interface AppProps {
  bridge?: AppBridge;
}

function BreakableDomain({ value }: { value: string }) {
  const labels = value.split('.');
  return (
    <>
      {labels.map((label, index) => (
        <Fragment key={index}>
          {label}
          {index < labels.length - 1 && (
            <>
              {'.'}
              <wbr />
            </>
          )}
        </Fragment>
      ))}
    </>
  );
}

function PhaseTag({ phase }: { phase: Snapshot['phase'] }) {
  const busy = phase === 'creating' || phase === 'loading';
  const warning = !busy && phase !== 'ready';
  return (
    <span className={`phase${warning ? ' warn' : ''}`}>
      <span className={busy ? 'spinner' : 'phase-dot'} aria-hidden="true" />
      {PHASE_LABELS[phase]}
    </span>
  );
}

const PlatformButton = memo(function PlatformButton({ id, selected, disabled, onRequest }: {
  id: SiteId;
  selected: boolean;
  disabled: boolean;
  onRequest: (site: SiteId) => void;
}) {
  return (
    <button type="button" className={`site-button ${id}`} aria-pressed={selected}
      disabled={disabled} onClick={() => onRequest(id)}>
      <SiteIcon site={id} />
      <span className="site-name">{SITE_NAMES[id]}</span>
    </button>
  );
});

interface RailProps {
  state: Snapshot | undefined;
  error: boolean;
  railNotice: string | undefined;
  settingsOpen: boolean;
  busy: boolean;
  onRequest: (site: SiteId, retry?: boolean) => void;
  onToggleSettings: () => void;
}

function Rail({
  state,
  error,
  railNotice,
  settingsOpen,
  busy,
  onRequest,
  onToggleSettings,
}: RailProps) {
  const phase = state?.phase;
  const loading = phase === 'creating' || phase === 'loading';
  const retryable = phase !== undefined && !loading && phase !== 'ready';
  const targetName = state ? SITE_NAMES[state.target] : undefined;
  const navDisabled = error || busy;

  return (
    <aside className="rail" aria-label="SocialDeck">
      <header className="brand">
        <span className="brand-mark">
          <BrandIcon />
        </span>
        <span className="brand-name">SocialDeck</span>
      </header>

      <nav className="platforms" aria-label="选择平台">
        {SITE_ORDER.map((id) => (
          <PlatformButton key={id} id={id} selected={state?.active === id}
            disabled={navDisabled} onRequest={onRequest} />
        ))}
      </nav>

      <button
        type="button"
        className="settings-button"
        aria-pressed={settingsOpen}
        disabled={error || !state || busy}
        onClick={onToggleSettings}
      >
        <GearIcon />
        <span>设置</span>
      </button>

      <footer
        className={`status${error ? ' status-error' : ''}`}
        role={error ? 'alert' : 'status'}
        aria-live={error ? 'assertive' : 'polite'}
        aria-atomic="true"
        aria-busy={!state || loading ? true : undefined}
      >
        {error ? (
          <div className="connection-error">
            <DisconnectedIcon />
            <strong>侧栏连接失败</strong>
            <small>请重新连接。</small>
            <button type="button" className="action-button reconnect" onClick={() => window.location.reload()}>
              <RefreshIcon />
              重连
            </button>
          </div>
        ) : state ? (
          <>
            <strong>{targetName}</strong>
            <PhaseTag phase={state.phase} />
            {state.host && (
              <small className="host">
                <BreakableDomain value={state.host} />
              </small>
            )}
            {state.blocked && (
              <small className="notice warn">
                已拦截 · <BreakableDomain value={state.blocked} />
              </small>
            )}
            {!state.saved && <small className="notice warn">未保存选择</small>}
            {railNotice && <small className="notice warn">{railNotice}</small>}
            {retryable && (
              <button type="button" className="action-button retry" onClick={() => onRequest(state.target, true)}>
                <RefreshIcon />
                重试
              </button>
            )}
          </>
        ) : (
          <span className="starting">
            <span className="spinner" aria-hidden="true" />
            正在启动…
          </span>
        )}
      </footer>
    </aside>
  );
}

export function App({ bridge = tauriBridge }: AppProps) {
  const [state, setState] = useState<Snapshot>();
  const [connectionError, setConnectionError] = useState(false);
  const [theme, setTheme] = useState<Theme>('system');
  const [savedTheme, setSavedTheme] = useState<Theme>('system');
  const [settingsLoading, setSettingsLoading] = useState(false);
  const [settingsSaving, setSettingsSaving] = useState(false);
  const [settingsClosing, setSettingsClosing] = useState(false);
  const [settingsLoadFailed, setSettingsLoadFailed] = useState(false);
  const [settingsNotice, setSettingsNotice] = useState<SettingsNotice>({ tone: 'idle', text: '' });
  const [loadRevision, setLoadRevision] = useState(0);
  const [railNotice, setRailNotice] = useState<string>();

  const settingsOpen = state?.panel === 'settings';

  useEffect(() => {
    let disposed = false;
    let previous: SiteId | null = null;
    bridge
      .connect((next) => {
        if (disposed) return;
        // A confirmed switch should immediately match the native WebView.
        const switched = previous && next.active && previous !== next.active;
        previous = next.active;
        if (switched) flushSync(() => setState(next));
        else setState(next);
      })
      .then((preferences) => {
        if (disposed) return;
        setSavedTheme(preferences.theme);
        setTheme(preferences.theme);
      })
      .catch(() => {
        if (!disposed) setConnectionError(true);
      });
    return () => {
      disposed = true;
    };
  }, [bridge]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    if (!settingsOpen) {
      setSettingsLoading(false);
      setSettingsClosing(false);
      setSettingsLoadFailed(false);
      setSettingsNotice((old) => old.text ? { tone: 'idle', text: '' } : old);
      return;
    }
    let active = true;
    setSettingsLoading(true);
    setSettingsLoadFailed(false);
    setSettingsNotice({ tone: 'idle', text: '' });
    bridge
      .getPreferences()
      .then((preferences) => {
        if (!active) return;
        setSavedTheme(preferences.theme);
        setTheme(preferences.theme);
        setSettingsLoading(false);
      })
      .catch(() => {
        if (!active) return;
        setSettingsLoading(false);
        setSettingsLoadFailed(true);
        setSettingsNotice({ tone: 'error', text: '无法读取本地设置，请重试。' });
      });
    return () => {
      active = false;
    };
  }, [settingsOpen, bridge, loadRevision]);

  const request = useCallback((site: SiteId, retry = false) => {
    if (connectionError || settingsSaving || settingsClosing) return;
    setRailNotice(undefined);
    (retry ? bridge.retrySite(site) : bridge.selectSite(site)).catch(() => setConnectionError(true));
  }, [bridge, connectionError, settingsSaving, settingsClosing]);

  async function openSettings() {
    setRailNotice(undefined);
    try {
      await bridge.openSettings();
    } catch {
      setRailNotice('无法打开设置，请重试。');
    }
  }

  async function closeSettings() {
    if (settingsSaving || settingsClosing) return;
    setSettingsClosing(true);
    setSettingsNotice({ tone: 'idle', text: '' });
    try {
      await bridge.closeSettings();
    } catch {
      setSettingsClosing(false);
      setSettingsNotice({ tone: 'error', text: '暂时无法返回，请重试。' });
    }
  }

  function toggleSettings() {
    if (settingsOpen) {
      void closeSettings();
    } else {
      void openSettings();
    }
  }

  async function selectTheme(next: Theme) {
    if (settingsLoading || settingsSaving || settingsClosing || next === theme) return;
    setTheme(next);
    setSettingsSaving(true);
    setSettingsNotice({ tone: 'idle', text: '' });
    try {
      const stored = await bridge.savePreferences({ theme: next });
      setSavedTheme(stored.theme);
      setTheme(stored.theme);
      setSettingsNotice({ tone: 'success', text: '设置已保存' });
    } catch {
      setTheme(savedTheme);
      setSettingsNotice({ tone: 'error', text: '保存失败，已恢复原主题。请重试。' });
    } finally {
      setSettingsSaving(false);
    }
  }

  const panelBusy = settingsSaving || settingsClosing;

  return (
    <div className="app-frame">
      <Rail
        state={state}
        error={connectionError}
        railNotice={railNotice}
        settingsOpen={settingsOpen}
        busy={panelBusy}
        onRequest={request}
        onToggleSettings={toggleSettings}
      />
      {settingsOpen && (
        <SettingsPage
          theme={theme}
          activeSite={state?.active ?? null}
          loading={settingsLoading}
          saving={settingsSaving}
          closing={settingsClosing}
          loadFailed={settingsLoadFailed}
          notice={settingsNotice}
          onSelectTheme={(next) => void selectTheme(next)}
          onClose={() => void closeSettings()}
          onRetryLoad={() => setLoadRevision((value) => value + 1)}
        />
      )}
    </div>
  );
}
