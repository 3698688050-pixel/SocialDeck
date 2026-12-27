import { Fragment, Suspense, lazy, memo, useCallback, useEffect, useLayoutEffect, useMemo, useState, type CSSProperties } from 'react';
import { flushSync } from 'react-dom';
import type { AppBridge } from './bridge';
import { tauriBridge } from './bridge';
import {
  ArrowLeftIcon,
  BellIcon,
  BrandIcon,
  ChevronDownIcon,
  DisconnectedIcon,
  GearIcon,
  GmailIcon,
  MailIcon,
  RefreshIcon,
  SnippetsIcon,
  SiteIcon,
  WorkspaceIcon,
} from './icons';
import type { PromptChoice } from './SettingsPage';
import { BrowserDeck, PaneMark } from './BrowserDeck';

const SettingsPage = lazy(() =>
  import('./SettingsPage').then((module) => ({ default: module.SettingsPage })),
);
const WorkspacePage = lazy(() =>
  import('./WorkspacePage').then((module) => ({ default: module.WorkspacePage })),
);
const SnippetsPage = lazy(() =>
  import('./SnippetsPage').then((module) => ({ default: module.SnippetsPage })),
);
const NotificationCenterOverlay = lazy(() =>
  import('./NotificationCenterPage').then((module) => ({
    default: module.NotificationCenterOverlay,
  })),
);
const MailWorkspacePage = lazy(() =>
  import('./MailWorkspacePage').then((module) => ({ default: module.MailWorkspacePage })),
);
import type { RemoteMessageId } from './mail';
import type {
  DeckAction,
  Languages,
  SiteId,
  Snapshot,
  Theme,
  UiLanguage,
  WebLanguage,
  WorkspaceAction,
  WorkspaceId,
  WorkspaceIndex,
  WorkspaceState,
} from './model';
import { SITE_NAMES, SITE_ORDER } from './model';
import type { MessageKey, Notice, ResolvedUi, Translate } from './i18n';
import { localeTag, makeTranslator, resolveUiLanguage } from './i18n';

export interface AppProps {
  bridge?: AppBridge;
  /** Optional override for deterministic tests of "Follow Windows". */
  systemLocale?: string;
}

type Overlay = 'settings' | 'workspaces' | 'snippets' | 'notifications';
type LanguageAction =
  | { kind: 'languages'; languages: Languages }
  | { kind: 'override'; id: WorkspaceId; site: SiteId; value: WebLanguage | null };
type PendingPrompt =
  | { mode: 'confirmWeb'; action: LanguageAction; affected: SiteId[] }
  | { mode: 'uiApplied'; languages: Languages; affected: SiteId[] };

const IDLE_NOTICE: Notice = { tone: 'idle' };
const FALLBACK_LANGUAGES: Languages = { ui: 'zhHans', web: 'interface' };
const GMAIL_BAR_COPY = {
  zhHans: { back: '后退 · Gmail', forward: '前进 · Gmail', reload: '刷新 · Gmail', home: 'Gmail 首页', other: '其他邮箱', returnPlatform: '返回平台' },
  zhHant: { back: '上一頁 · Gmail', forward: '下一頁 · Gmail', reload: '重新整理 · Gmail', home: 'Gmail 首頁', other: '其他信箱', returnPlatform: '返回平台' },
  en: { back: 'Go back · Gmail', forward: 'Go forward · Gmail', reload: 'Reload · Gmail', home: 'Gmail home', other: 'Other mail', returnPlatform: 'Back to platforms' },
} satisfies Record<ResolvedUi, Record<'back' | 'forward' | 'reload' | 'home' | 'other' | 'returnPlatform', string>>;

const PHASE_KEYS = {
  creating: 'phase.creating',
  loading: 'phase.loading',
  partial: 'phase.partial',
  ready: 'phase.ready',
  failed: 'phase.failed',
  crashed: 'phase.crashed',
  unresponsive: 'phase.unresponsive',
  timeout: 'phase.timeout',
  storage: 'phase.storage',
  display: 'phase.display',
} as const satisfies Record<Snapshot['phase'], MessageKey>;

function siteList(sites: readonly SiteId[], ui: ResolvedUi): string {
  return sites.map((site) => SITE_NAMES[site]).join(ui === 'en' ? ', ' : '、');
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

function PhaseTag({ phase, t }: { phase: Snapshot['phase']; t: Translate }) {
  const busy = phase === 'creating' || phase === 'loading';
  const warning = !busy && phase !== 'ready';
  return (
    <span className={`phase${warning ? ' warn' : ''}`}>
      <span className={busy ? 'spinner' : 'phase-dot'} aria-hidden="true" />
      {t(PHASE_KEYS[phase])}
    </span>
  );
}

const PlatformButton = memo(function PlatformButton({ id, selected, side, ui, disabled, onRequest }: {
  id: SiteId;
  side?: 'left' | 'right';
  ui: ResolvedUi;
  selected: boolean;
  disabled: boolean;
  onRequest: (site: SiteId) => void;
}) {
  return (
    <button type="button" className={`site-button ${id}`} aria-pressed={selected}
      title={`${SITE_NAMES[id]} · Ctrl+${SITE_ORDER.indexOf(id) + 1}`}
      aria-keyshortcuts={`Control+${SITE_ORDER.indexOf(id) + 1}`}
      disabled={disabled} onClick={() => onRequest(id)}>
      {side && <PaneMark side={side} ui={ui} />}
      <SiteIcon site={id} />
      <span className="site-name">{SITE_NAMES[id]}</span>
    </button>
  );
});

interface RailProps {
  ui: ResolvedUi;
  t: Translate;
  state: Snapshot | undefined;
  error: boolean;
  railNotice: MessageKey | undefined;
  mailOpen: boolean;
  settingsOpen: boolean;
  workspaceOpen: boolean;
  snippetsOpen: boolean;
  notificationsOpen: boolean;
  busy: boolean;
  workspaceName: string;
  workspaceTitle?: string;
  onRequest: (site: SiteId, retry?: boolean) => void;
  onToggleMail: () => void;
  onOpenWorkspace: () => void;
  onToggleSettings: () => void;
  onToggleSnippets: () => void;
  onToggleNotifications: () => void;
}

function Rail({
  ui,
  t,
  state,
  error,
  railNotice,
  mailOpen,
  settingsOpen,
  workspaceOpen,
  snippetsOpen,
  notificationsOpen,
  busy,
  workspaceName,
  workspaceTitle,
  onRequest,
  onToggleMail,
  onOpenWorkspace,
  onToggleSettings,
  onToggleSnippets,
  onToggleNotifications,
}: RailProps) {
  const phase = state?.phase;
  const loading = phase === 'creating' || phase === 'loading';
  const retryable = phase !== undefined && !loading && phase !== 'ready';
  const targetName = state ? SITE_NAMES[state.target] : undefined;
  const navDisabled = error || busy;
  const workspaceDisabled = error || !state || busy;
  const panes = state?.panel === 'rail' && state.deck.split && state.deck.panes.length === 2
    ? state.deck.panes : undefined;
  const selectedIndex = mailOpen ? SITE_ORDER.length : state?.active && SITE_ORDER.indexOf(state.active);

  return (
    <aside className="rail" aria-label="SocialDeck">
      <header className="brand">
        <span className="brand-mark">
          <BrandIcon />
        </span>
        <span className="brand-name">SocialDeck</span>
      </header>

      <button
        type="button"
        className="workspace-button"
        aria-pressed={workspaceOpen}
        aria-label={t('rail.openWorkspace', { name: workspaceName })}
        title={workspaceTitle}
        disabled={workspaceDisabled}
        onClick={onOpenWorkspace}
      >
        <span className="workspace-button-top">
          <WorkspaceIcon size={16} />
          <span className="workspace-caption">{t('rail.workspaceCaption')}</span>
          <ChevronDownIcon size={11} />
        </span>
        <strong className="workspace-name">{workspaceName}</strong>
      </button>

      <nav className="platforms" aria-label={t('rail.navPlatforms')}>
        {selectedIndex != null && (
          <span aria-hidden="true" className="rail-capsule"
            style={{ '--selection-index': selectedIndex } as CSSProperties} />
        )}
        {SITE_ORDER.map((id) => (
          <PlatformButton key={id} id={id} selected={!mailOpen && state?.active === id}
            side={panes?.[0].site === id ? 'left' : panes?.[1].site === id ? 'right' : undefined}
            ui={ui} disabled={navDisabled} onRequest={onRequest} />
        ))}
        <button
          type="button"
          className="site-button mail"
          aria-pressed={mailOpen}
          title={`${state?.mail_entry_mode === 'gmail-primary' ? 'Gmail' : t('rail.mail')} · Ctrl+5`}
          aria-keyshortcuts="Control+5"
          disabled={error || !state || busy}
          onClick={onToggleMail}
        >
          {state?.mail_entry_mode === 'gmail-primary' ? <GmailIcon /> : <MailIcon />}
          <span className="site-name">{state?.mail_entry_mode === 'gmail-primary' ? 'Gmail' : t('rail.mail')}</span>
        </button>
      </nav>

      <button
        type="button"
        className="snippets-button"
        aria-pressed={snippetsOpen}
        disabled={error || !state || busy}
        onClick={onToggleSnippets}
      >
        <SnippetsIcon />
        <span>{t('rail.snippets')}</span>
      </button>

      <button
        type="button"
        className="notifications-button"
        aria-pressed={notificationsOpen}
        disabled={error || !state || busy}
        onClick={onToggleNotifications}
      >
        <BellIcon />
        <span>{t('rail.notifications')}</span>
      </button>

      <button
        type="button"
        className="settings-button"
        aria-pressed={settingsOpen}
        disabled={error || !state || busy}
        onClick={onToggleSettings}
      >
        <GearIcon />
        <span>{t('rail.settings')}</span>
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
            <strong>{t('rail.connectionFailedTitle')}</strong>
            <small>{t('rail.connectionFailedHint')}</small>
            <button type="button" className="action-button reconnect" onClick={() => window.location.reload()}>
              <RefreshIcon />
              {t('rail.reconnect')}
            </button>
          </div>
        ) : state ? (
          <>
            <strong>{targetName}</strong>
            <PhaseTag phase={state.phase} t={t} />
            {state.host && (
              <small className="host">
                <BreakableDomain value={state.host} />
              </small>
            )}
            {state.blocked && (
              <small className="notice warn">
                {t('rail.blocked', { host: '' })}<BreakableDomain value={state.blocked} />
              </small>
            )}
            {!state.saved && <small className="notice warn">{t('rail.unsavedSelection')}</small>}
            {railNotice && <small className="notice warn">{t(railNotice)}</small>}
            {retryable && (
              <button type="button" className="action-button retry" onClick={() => onRequest(state.target, true)}>
                <RefreshIcon />
                {t('rail.retry')}
              </button>
            )}
          </>
        ) : (
          <span className="starting">
            <span className="spinner" aria-hidden="true" />
            {t('rail.starting')}
          </span>
        )}
      </footer>
    </aside>
  );
}

export function App({ bridge = tauriBridge, systemLocale }: AppProps) {
  const [state, setState] = useState<Snapshot>();
  const [connectionError, setConnectionError] = useState(false);
  const [theme, setTheme] = useState<Theme>('system');
  const [savedTheme, setSavedTheme] = useState<Theme>('system');
  const [languages, setLanguages] = useState<Languages>({ ui: 'system', web: 'interface' });
  const [workspaceIndex, setWorkspaceIndex] = useState<WorkspaceIndex>();
  const [pendingSites, setPendingSites] = useState<SiteId[]>([]);
  const [overlay, setOverlay] = useState<Overlay>('settings');
  const [settingsLoading, setSettingsLoading] = useState(false);
  const [themeSaving, setThemeSaving] = useState(false);
  const [workspaceBusy, setWorkspaceBusy] = useState(false);
  const [languageBusy, setLanguageBusy] = useState(false);
  const [settingsClosing, setSettingsClosing] = useState(false);
  const [settingsLoadFailed, setSettingsLoadFailed] = useState(false);
  const [settingsNotice, setSettingsNotice] = useState<Notice>(IDLE_NOTICE);
  const [workspaceNotice, setWorkspaceNotice] = useState<Notice>(IDLE_NOTICE);
  const [loadRevision, setLoadRevision] = useState(0);
  const [languagePrompt, setLanguagePrompt] = useState<PendingPrompt>();
  const [railNotice, setRailNotice] = useState<MessageKey>();
  const [workspaceModalOpen, setWorkspaceModalOpen] = useState(false);
  const [deckBusy, setDeckBusy] = useState(false);
  const [snippetsBusy, setSnippetsBusy] = useState(false);
  const [targetMailAccountId, setTargetMailAccountId] = useState<string | null>(null);
  const [targetMailRemoteId, setTargetMailRemoteId] = useState<RemoteMessageId | null>(null);
  const [showOtherMail, setShowOtherMail] = useState(false);
  const [optimisticActive, setOptimisticActive] = useState<SiteId | null>(null);

  const ui = resolveUiLanguage(languages.ui, systemLocale);
  const t = useMemo(() => makeTranslator(ui), [ui]);
  const overlayOpen = state?.panel === 'settings';
  const mailOpen = state?.panel === 'mail';
  const settingsOpen = overlayOpen && overlay === 'settings';
  const workspaceOpen = overlayOpen && overlay === 'workspaces';
  const snippetsOpen = overlayOpen && overlay === 'snippets';
  const notificationsOpen = overlayOpen && overlay === 'notifications';

  useEffect(() => {
    if (optimisticActive && state?.active === optimisticActive) setOptimisticActive(null);
  }, [state?.active, optimisticActive]);

  const applyWorkspace = useCallback((value: WorkspaceState) => {
    setWorkspaceIndex(value.index);
    setLanguages(value.languages);
    setPendingSites(value.pending);
  }, []);

  useEffect(() => {
    let disposed = false;
    let previous: SiteId | null = null;
    let previousWorkspace: WorkspaceId | undefined;
    bridge
      .connect((next) => {
        if (disposed) return;
        // A confirmed switch should immediately match the native WebView.
        const switchedSite = previous !== null && previous !== next.active;
        const switchedWorkspace = previousWorkspace !== undefined && previousWorkspace !== next.workspace;
        previous = next.active;
        previousWorkspace = next.workspace;
        if (switchedSite || switchedWorkspace) flushSync(() => setState(next));
        else setState(next);
      })
      .then(async (preferences) => {
        if (disposed) return;
        setSavedTheme(preferences.theme);
        setTheme(preferences.theme);
        setLanguages(preferences.languages ?? FALLBACK_LANGUAGES);
        try {
          const listed = await bridge.workspace({ kind: 'list' });
          if (!disposed) applyWorkspace(listed);
        } catch {
          // The sidebar still works; opening an overlay retries loading the index.
        }
      })
      .catch(() => {
        if (!disposed) setConnectionError(true);
      });
    return () => {
      disposed = true;
    };
  }, [bridge, applyWorkspace]);

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = localeTag(ui);
    const media =
      typeof window !== 'undefined' && typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-color-scheme: light)')
        : null;
    const syncResolvedTheme = () => {
      const resolved = theme === 'system' ? (media?.matches ? 'light' : 'dark') : theme;
      document.documentElement.dataset.resolvedTheme = resolved;
    };
    syncResolvedTheme();
    media?.addEventListener?.('change', syncResolvedTheme);
    return () => {
      media?.removeEventListener?.('change', syncResolvedTheme);
    };
  }, [theme, ui]);

  useEffect(() => {
    if (!overlayOpen) {
      setSettingsLoading(false);
      setSettingsClosing(false);
      setSettingsLoadFailed(false);
      setLanguagePrompt(undefined);
      setSettingsNotice(IDLE_NOTICE);
      setWorkspaceNotice(IDLE_NOTICE);
      setWorkspaceModalOpen(false);
      setSnippetsBusy(false);
      setOverlay('settings');
      return;
    }
    let active = true;
    setSettingsLoading(true);
    setSettingsLoadFailed(false);
    setSettingsNotice(IDLE_NOTICE);
    setWorkspaceNotice(IDLE_NOTICE);
    setLanguagePrompt(undefined);
    Promise.all([bridge.getPreferences(), bridge.workspace({ kind: 'list' })])
      .then(([preferences, listed]) => {
        if (!active) return;
        setSavedTheme(preferences.theme);
        setTheme(preferences.theme);
        if (preferences.languages) setLanguages(preferences.languages);
        applyWorkspace(listed);
        setSettingsLoading(false);
      })
      .catch(() => {
        if (!active) return;
        setSettingsLoading(false);
        setSettingsLoadFailed(true);
        setSettingsNotice({ tone: 'error', key: 'settings.loadFailed' });
      });
    return () => {
      active = false;
    };
  }, [overlayOpen, bridge, loadRevision, applyWorkspace]);

  const panelBusy =
    deckBusy ||
    themeSaving ||
    languageBusy ||
    workspaceBusy ||
    snippetsBusy ||
    settingsClosing ||
    Boolean(languagePrompt) ||
    workspaceModalOpen;

  const request = useCallback((site: SiteId, retry = false) => {
    if (connectionError || panelBusy) return;
    setRailNotice(undefined);
    if (!retry) setOptimisticActive(site);
    (retry ? bridge.retrySite(site) : bridge.selectSite(site)).catch(() => {
      setOptimisticActive(null);
      setConnectionError(true);
    });
  }, [bridge, connectionError, panelBusy]);

  const toggleMail = useCallback(() => {
    if (connectionError || !state || panelBusy) return;
    setRailNotice(undefined);
    if (mailOpen) {
      setTargetMailAccountId(null);
      setTargetMailRemoteId(null);
      setShowOtherMail(false);
    }
    (mailOpen ? bridge.closeMail() : bridge.openMail()).catch(() => {
      setRailNotice(mailOpen ? 'rail.cannotClose' : 'rail.cannotOpenMail');
    });
  }, [bridge, connectionError, mailOpen, panelBusy, state]);

  const gmailPrimaryActive = mailOpen && state?.mail_entry_mode === 'gmail-primary' && !showOtherMail;

  const runDeck = useCallback(async (action: DeckAction) => {
    if (!state || overlayOpen || panelBusy || connectionError) return;
    if (mailOpen && !gmailPrimaryActive) return;
    if (gmailPrimaryActive && action.kind !== 'back' && action.kind !== 'forward' && action.kind !== 'reload' && action.kind !== 'home') {
      return;
    }
    if (!gmailPrimaryActive && !state.active && (action.kind === 'back' || action.kind === 'forward' || action.kind === 'reload' || action.kind === 'home' || action.kind === 'split')) {
      return;
    }
    setRailNotice(undefined);
    setDeckBusy(true);
    try {
      await bridge.deck(state.workspace, state.active, action);
    } catch {
      setRailNotice('rail.deckFailed');
    } finally {
      setDeckBusy(false);
    }
  }, [bridge, state, overlayOpen, mailOpen, gmailPrimaryActive, panelBusy, connectionError]);

  useLayoutEffect(() => {
    if (overlayOpen || panelBusy || !state?.active) return;
    function shortcut(event: KeyboardEvent) {
      if (event.defaultPrevented || event.isComposing || event.shiftKey || event.metaKey) return;
      if (event.target instanceof HTMLElement && event.target.closest('input, textarea, [contenteditable=true]')) return;
      if (event.ctrlKey && !event.altKey && /^[1-4]$/.test(event.key)) {
        event.preventDefault();
        if (!event.repeat) request(SITE_ORDER[Number(event.key) - 1]);
        return;
      }
      if (event.ctrlKey && !event.altKey && event.key === '5') {
        event.preventDefault();
        if (!event.repeat) toggleMail();
        return;
      }
      if (mailOpen && !gmailPrimaryActive) return;
      const kind = event.ctrlKey && !event.altKey && event.key.toLowerCase() === 'r' ? 'reload'
        : event.altKey && !event.ctrlKey ? ({ArrowLeft: 'back', ArrowRight: 'forward', Home: 'home'} as const)[event.key as 'ArrowLeft' | 'ArrowRight' | 'Home'] : undefined;
      if (kind) { event.preventDefault(); if (!event.repeat) void runDeck({kind}); }
    }
    window.addEventListener('keydown', shortcut);
    return () => window.removeEventListener('keydown', shortcut);
  }, [overlayOpen, mailOpen, gmailPrimaryActive, panelBusy, state?.active, request, toggleMail, runDeck]);

  async function openOverlay(next: Overlay) {
    if (connectionError || !state || panelBusy) return;
    setRailNotice(undefined);
    if (overlayOpen) {
      setOverlay(next);
      setSettingsNotice(IDLE_NOTICE);
      setWorkspaceNotice(IDLE_NOTICE);
      setRailNotice(undefined);
      return;
    }
    setOverlay(next);
    try {
      await bridge.openSettings();
    } catch {
      setRailNotice(
        next === 'settings'
          ? 'rail.cannotOpenSettings'
          : next === 'workspaces'
            ? 'rail.cannotOpenWorkspaces'
            : next === 'notifications'
              ? 'rail.cannotOpenNotifications'
              : 'rail.cannotOpenSnippets',
      );
    }
  }

  async function closeSettings(site?: SiteId) {
    if (panelBusy) return;
    setRailNotice(undefined);
    setSettingsClosing(true);
    setSettingsNotice(IDLE_NOTICE);
    setWorkspaceNotice(IDLE_NOTICE);
    try {
      await bridge.closeSettings();
      if (site) await bridge.selectSite(site);
      setSettingsClosing(false);
    } catch {
      setSettingsClosing(false);
      if (overlay === 'workspaces') {
        setWorkspaceNotice({ tone: 'error', key: 'rail.cannotClose' });
      } else if (overlay === 'snippets') {
        setRailNotice('rail.cannotClose');
      } else {
        setSettingsNotice({ tone: 'error', key: 'rail.cannotClose' });
      }
    }
  }

  function toggleSettings() {
    if (settingsOpen) {
      void closeSettings();
    } else {
      void openOverlay('settings');
    }
  }

  function toggleSnippets() {
    if (snippetsOpen) {
      void closeSettings();
    } else {
      void openOverlay('snippets');
    }
  }

  function toggleNotifications() {
    if (notificationsOpen) {
      void closeSettings();
    } else {
      void openOverlay('notifications');
    }
  }

  async function selectTheme(next: Theme) {
    if (settingsLoading || themeSaving || languageBusy || workspaceBusy || settingsClosing || next === theme) return;
    setTheme(next);
    setThemeSaving(true);
    setSettingsNotice(IDLE_NOTICE);
    try {
      const stored = await bridge.savePreferences({ theme: next });
      setSavedTheme(stored.theme);
      setTheme(stored.theme);
      setSettingsNotice({ tone: 'success', key: 'settings.themeSaved' });
    } catch {
      setTheme(savedTheme);
      setSettingsNotice({ tone: 'error', key: 'settings.themeSaveFailed' });
    } finally {
      setThemeSaving(false);
    }
  }

  async function changeUiLanguage(next: UiLanguage) {
    if (settingsLoading || themeSaving || languageBusy || workspaceBusy || settingsClosing || next === languages.ui) return;
    const previous = languages;
    const proposed = { ...languages, ui: next };
    setLanguages(proposed);
    setLanguageBusy(true);
    setSettingsNotice(IDLE_NOTICE);
    try {
      const result = await bridge.workspace({ kind: 'languages', languages: proposed, apply: 'nextStart' });
      applyWorkspace(result);
      if (result.affected.length > 0) {
        setLanguagePrompt({ mode: 'uiApplied', languages: result.languages, affected: result.affected });
      } else {
        setSettingsNotice({ tone: 'success', key: 'language.uiSaved' });
      }
    } catch {
      setLanguages(previous);
      setSettingsNotice({ tone: 'error', key: 'language.uiSaveFailed' });
    } finally {
      setLanguageBusy(false);
    }
  }

  async function changeWebLanguage(next: WebLanguage) {
    if (settingsLoading || themeSaving || languageBusy || workspaceBusy || settingsClosing || next === languages.web) return;
    const proposed = { ...languages, web: next };
    setLanguageBusy(true);
    setSettingsNotice(IDLE_NOTICE);
    let previewed = false;
    try {
      const preview = await bridge.workspace({ kind: 'languages', languages: proposed, apply: 'preview' });
      previewed = true;
      if (preview.affected.length > 0) {
        setLanguagePrompt({
          mode: 'confirmWeb',
          action: { kind: 'languages', languages: proposed },
          affected: preview.affected,
        });
      } else {
        const result = await bridge.workspace({ kind: 'languages', languages: proposed, apply: 'nextStart' });
        applyWorkspace(result);
        setSettingsNotice({ tone: 'success', key: 'language.webSaved' });
      }
    } catch {
      setSettingsNotice({
        tone: 'error',
        key: previewed ? 'language.webSaveFailed' : 'language.previewFailed',
      });
    } finally {
      setLanguageBusy(false);
    }
  }

  async function changeSiteLanguage(site: SiteId, value: WebLanguage | null) {
    if (settingsLoading || themeSaving || languageBusy || workspaceBusy || settingsClosing || !workspaceIndex) return;
    const activeSpace = workspaceIndex.spaces.find((space) => space.id === workspaceIndex.active);
    if (!activeSpace) return;
    const siteIndex = SITE_ORDER.indexOf(site);
    if (activeSpace.overrides[siteIndex] === value) return;
    const action: LanguageAction = { kind: 'override', id: workspaceIndex.active, site, value };
    setLanguageBusy(true);
    setSettingsNotice(IDLE_NOTICE);
    let previewed = false;
    try {
      const preview = await bridge.workspace({ ...action, apply: 'preview' });
      previewed = true;
      if (preview.affected.length > 0) {
        setLanguagePrompt({ mode: 'confirmWeb', action, affected: preview.affected });
      } else {
        const result = await bridge.workspace({ ...action, apply: 'nextStart' });
        applyWorkspace(result);
        setSettingsNotice({ tone: 'success', key: 'language.webSaved' });
      }
    } catch {
      setSettingsNotice({
        tone: 'error',
        key: previewed ? 'language.webSaveFailed' : 'language.previewFailed',
      });
    } finally {
      setLanguageBusy(false);
    }
  }

  async function resolveLanguagePrompt(choice: PromptChoice) {
    const prompt = languagePrompt;
    if (!prompt || languageBusy) return;
    if (prompt.mode === 'confirmWeb' && choice === 'cancel') {
      setLanguagePrompt(undefined);
      setSettingsNotice(IDLE_NOTICE);
      return;
    }
    if (prompt.mode === 'uiApplied' && choice !== 'reloadNow') {
      setLanguagePrompt(undefined);
      setSettingsNotice({ tone: 'success', key: 'language.uiUpdatedNextStart' });
      return;
    }
    setLanguageBusy(true);
    setSettingsNotice(IDLE_NOTICE);
    try {
      const apply = choice === 'reloadNow' ? 'reloadNow' : 'nextStart';
      let result: WorkspaceState;
      if (prompt.mode === 'uiApplied') {
        result = await bridge.workspace({
          kind: 'languages',
          languages: prompt.languages,
          apply: 'reloadNow',
        });
      } else if (prompt.action.kind === 'languages') {
        result = await bridge.workspace({ ...prompt.action, apply });
      } else {
        result = await bridge.workspace({ ...prompt.action, apply });
      }
      applyWorkspace(result);
      setLanguagePrompt(undefined);
      if (result.reloadFailed.length > 0) {
        setSettingsNotice({
          tone: 'error',
          key: 'language.reloadFailed',
          vars: { sites: siteList(result.reloadFailed, ui) },
        });
      } else {
        setSettingsNotice({
          tone: 'success',
          key: choice === 'reloadNow' ? 'language.reloaded' : 'language.nextStartSaved',
        });
      }
    } catch {
      setLanguagePrompt(undefined);
      setSettingsNotice({
        tone: 'error',
        key: prompt.mode === 'uiApplied'
          ? 'language.reloadRequestFailed'
          : 'language.webSaveFailed',
      });
    } finally {
      setLanguageBusy(false);
    }
  }

  function dismissLanguagePrompt() {
    const prompt = languagePrompt;
    if (!prompt || languageBusy) return;
    setLanguagePrompt(undefined);
    if (prompt.mode === 'confirmWeb') {
      setSettingsNotice(IDLE_NOTICE);
    } else {
      setSettingsNotice({ tone: 'success', key: 'language.uiUpdatedNextStart' });
    }
  }

  async function runWorkspaceAction(action: WorkspaceAction) {
    if (workspaceBusy || languageBusy || themeSaving || settingsClosing) {
      throw new Error('busy');
    }
    setWorkspaceBusy(true);
    setWorkspaceNotice(IDLE_NOTICE);
    try {
      const result = await bridge.workspace(action);
      applyWorkspace(result);
      return result;
    } finally {
      setWorkspaceBusy(false);
    }
  }

  const handleWorkspaceModal = useCallback((open: boolean) => {
    setWorkspaceModalOpen(open);
  }, []);
  const handleSnippetsBusy = useCallback((value: boolean) => {
    setSnippetsBusy(value);
  }, []);

  const shownWorkspaceId = state?.workspace ?? workspaceIndex?.active;
  const shownWorkspace = workspaceIndex?.spaces.find((space) => space.id === shownWorkspaceId);
  const workspaceName =
    shownWorkspace?.name ??
    (workspaceIndex ? t('rail.workspaceUnavailable') : t('rail.workspaceLoading'));
  const activeWorkspace = workspaceIndex?.spaces.find((space) => space.id === workspaceIndex.active);

  return (
    <div className="app-frame" data-glass={state?.glass_transition ?? 'off'}>
      <Rail
        ui={ui}
        t={t}
        state={state && optimisticActive ? { ...state, active: optimisticActive } : state}
        error={connectionError}
        railNotice={railNotice}
        mailOpen={mailOpen}
        settingsOpen={settingsOpen}
        workspaceOpen={workspaceOpen}
        snippetsOpen={snippetsOpen}
        notificationsOpen={notificationsOpen}
        busy={panelBusy}
        workspaceName={workspaceName}
        workspaceTitle={shownWorkspace?.name}
        onRequest={request}
        onToggleMail={toggleMail}
        onOpenWorkspace={() => void openOverlay('workspaces')}
        onToggleSettings={toggleSettings}
        onToggleSnippets={toggleSnippets}
        onToggleNotifications={toggleNotifications}
      />
      {!overlayOpen && !mailOpen && state && (
        <BrowserDeck key={state.workspace} deck={state.deck} ui={ui}
          busy={panelBusy || connectionError} onAction={runDeck} />
      )}
      {mailOpen && state && (
        state.mail_entry_mode === 'gmail-primary' && !showOtherMail ? (
          <section className="browser-deck" data-layout="single" aria-label="Gmail" aria-busy={deckBusy}>
            <div className="deck-bar" data-side="left" data-focused="true">
              <div className="deck-nav">
                <button type="button" data-deck="back" aria-label={GMAIL_BAR_COPY[ui].back} title={`${GMAIL_BAR_COPY[ui].back} (Alt+←)`}
                  disabled={panelBusy || connectionError} onClick={() => void runDeck({ kind: 'back' })}>
                  <ArrowLeftIcon />
                </button>
                <button type="button" data-deck="forward" aria-label={GMAIL_BAR_COPY[ui].forward} title={`${GMAIL_BAR_COPY[ui].forward} (Alt+→)`}
                  disabled={panelBusy || connectionError} onClick={() => void runDeck({ kind: 'forward' })}>
                  <ArrowLeftIcon />
                </button>
                <button type="button" data-deck="reload" aria-label={GMAIL_BAR_COPY[ui].reload} title={`${GMAIL_BAR_COPY[ui].reload} (Ctrl+R)`}
                  disabled={panelBusy || connectionError} onClick={() => void runDeck({ kind: 'reload' })}>
                  <RefreshIcon size={16} />
                </button>
                <button type="button" data-deck="home" aria-label={GMAIL_BAR_COPY[ui].home} title={`${GMAIL_BAR_COPY[ui].home} (Alt+Home)`}
                  disabled={panelBusy || connectionError} onClick={() => void runDeck({ kind: 'home' })}>
                  <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                    strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <path d="M3 11 12 3l9 8m-16-1v10h5v-6h4v6h5V10" />
                  </svg>
                </button>
              </div>
              <button type="button" className="deck-title" aria-pressed="true" title="Gmail · mail.google.com">
                <span className="deck-status" data-phase="ready" />
                <span className="deck-identity"><strong>Gmail</strong><bdi>mail.google.com</bdi></span>
              </button>
              <div className="deck-layout">
                <button type="button" className="deck-pill-btn" disabled={panelBusy || connectionError}
                  onClick={() => {
                    void bridge.mailWorkspace(state.workspace, { kind: 'closeEmbeddedWebmail' }).catch(() => {});
                    setShowOtherMail(true);
                  }}>
                  {GMAIL_BAR_COPY[ui].other}
                </button>
                <button type="button" className="deck-pill-btn primary" disabled={panelBusy || connectionError}
                  onClick={() => void toggleMail()}>
                  {GMAIL_BAR_COPY[ui].returnPlatform}
                </button>
              </div>
            </div>
            <div key="gmail" aria-hidden="true" className="deck-frame" data-active="true" />
          </section>
        ) : (
          <Suspense fallback={<div className="mail-loading" aria-hidden="true"><span className="spinner" /></div>}>
            <MailWorkspacePage
              key={state.workspace}
              bridge={bridge}
              workspaceId={state.workspace}
              ui={ui}
              initialAccountId={targetMailAccountId}
              initialRemoteId={targetMailRemoteId}
              onClose={() => {
                if (state.mail_entry_mode === 'gmail-primary') {
                  setShowOtherMail(false);
                  void bridge.openMail().catch(() => setRailNotice('rail.cannotOpenMail'));
                } else {
                  void toggleMail();
                }
              }}
            />
          </Suspense>
        )
      )}
      {settingsOpen && (
        <Suspense fallback={null}>
          <SettingsPage
            bridge={bridge}
            onOpenSite={(site) => void closeSettings(site)}
            onOpenNotifications={() => void openOverlay('notifications')}
            t={t}
            ui={ui}
            theme={theme}
            activeSite={state?.active ?? null}
            languages={languages}
            workspace={activeWorkspace}
            pendingSites={pendingSites}
            prompt={languagePrompt}
            loading={settingsLoading}
            saving={themeSaving || languageBusy || workspaceBusy}
            onMemoryAction={runWorkspaceAction}
            closing={settingsClosing}
            loadFailed={settingsLoadFailed}
            notice={settingsNotice}
            onSelectTheme={(next) => void selectTheme(next)}
            onSelectUiLanguage={(next) => void changeUiLanguage(next)}
            onSelectWebLanguage={(next) => void changeWebLanguage(next)}
            onSelectSiteLanguage={(site, next) => void changeSiteLanguage(site, next)}
            onResolvePrompt={(choice) => void resolveLanguagePrompt(choice)}
            onDismissPrompt={dismissLanguagePrompt}
            onClose={() => void closeSettings()}
            onRetryLoad={() => setLoadRevision((value) => value + 1)}
          />
        </Suspense>
      )}
      {workspaceOpen && (
        <Suspense fallback={null}>
          <WorkspacePage
            t={t}
            index={workspaceIndex}
            loading={settingsLoading}
            busy={workspaceBusy || languageBusy || themeSaving || Boolean(languagePrompt)}
            closing={settingsClosing}
            loadFailed={settingsLoadFailed}
            notice={workspaceNotice}
            onAction={runWorkspaceAction}
            onNotice={setWorkspaceNotice}
            onModalChange={handleWorkspaceModal}
            onClose={() => void closeSettings()}
            onRetryLoad={() => setLoadRevision((value) => value + 1)}
          />
        </Suspense>
      )}
      {snippetsOpen && state && (
        <Suspense fallback={null}>
          <SnippetsPage
            bridge={bridge}
            workspaceId={state.workspace}
            ui={ui}
            closing={settingsClosing}
            onBusyChange={handleSnippetsBusy}
            onClose={() => void closeSettings()}
          />
        </Suspense>
      )}
      {notificationsOpen && state && (
        <Suspense fallback={null}>
          <NotificationCenterOverlay
            key={state.workspace}
            bridge={bridge}
            workspaceId={state.workspace}
            workspaceName={shownWorkspace?.name}
            ui={ui}
            onOpenSite={(site) => void closeSettings(site)}
            onOpenMail={(accountId, remoteId) => {
              setTargetMailAccountId(accountId ?? null);
              setTargetMailRemoteId(remoteId ?? null);
              setShowOtherMail(true);
              void bridge.openMail().catch(() => setRailNotice('rail.cannotOpenMail'));
            }}
            onClose={() => void closeSettings()}
          />
        </Suspense>
      )}
    </div>
  );
}
