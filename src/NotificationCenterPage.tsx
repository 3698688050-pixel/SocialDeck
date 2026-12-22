import { useEffect, useMemo, useRef, useState } from 'react';
import type { AppBridge } from './bridge';
import type { ResolvedUi } from './i18n';
import {
  canManageMail,
  type MailAccount,
  type MailCapabilities,
  type MailMessageAction,
  type NotificationEvent,
  type RemoteMessageId,
} from './mail';
import { SITE_NAMES, SITE_ORDER, type SiteId, type WorkspaceId } from './model';
import type { LinkState, NotificationAction, NotificationStatus, Source } from './notifications';
import './notification-center.css';

type KindFilter = 'all' | NotificationEvent['kind'];
type MuteFilter = 'all' | 'muted' | 'unmuted';
type TimeFilter = 'all' | 'today' | 'week';
type DestructiveMailAction = 'moveMessages' | 'archiveMessages' | 'deleteMessages';

const COPY: Record<
  ResolvedUi,
  {
    title: string;
    subtitle: string;
    workspaceTag: string;
    filterSource: string;
    filterAccount: string;
    filterKind: string;
    filterMute: string;
    filterTime: string;
    allSources: string;
    allAccounts: string;
    allKinds: string;
    allMute: string;
    onlyMuted: string;
    onlyUnmuted: string;
    allTime: string;
    timeToday: string;
    timeWeek: string;
    unreadOnly: string;
    mail: string;
    application: string;
    mutedBadge: string;
    eventMutedBadge: string;
    unreadBadge: string;
    readBadge: string;
    empty: string;
    openSite: string;
    openMail: string;
    markRead: string;
    markUnread: string;
    muteSource: string;
    unmuteSource: string;
    dismiss: string;
    star: string;
    move: string;
    archive: string;
    delete: string;
    syncStatus: string;
    close: string;
    loading: string;
    loadError: string;
    refresh: string;
    selectAll: string;
    clearSelect: string;
    batchDelete: string;
    batchMove: string;
    batchArchive: string;
    confirm: string;
    cancel: string;
    confirmDeletePrompt: string;
    confirmMovePrompt: string;
    confirmArchivePrompt: string;
    targetFolderLabel: string;
    resolveConflict: string;
    confirmConflictPrompt: string;
    kinds: Record<NotificationEvent['kind'], string>;
    links: Record<LinkState, string>;
  }
> = {
  zhHans: {
    title: '通知中心',
    subtitle: '集中显示当前空间的邮件提醒、网页通知和应用状态。',
    workspaceTag: '空间',
    filterSource: '来源',
    filterAccount: '账号',
    filterKind: '类型',
    filterMute: '静音',
    filterTime: '时间',
    allSources: '全部来源',
    allAccounts: '全部账号',
    allKinds: '全部类型',
    allMute: '全部状态',
    onlyMuted: '仅已静音',
    onlyUnmuted: '仅未静音',
    allTime: '全部时间',
    timeToday: '今天',
    timeWeek: '近 7 天',
    unreadOnly: '仅未读',
    mail: '邮箱',
    application: '应用状态',
    mutedBadge: '声音已静音',
    eventMutedBadge: '免打扰/事件静音',
    unreadBadge: '未读',
    readBadge: '已读',
    empty: '当前筛选条件下没有通知。',
    openSite: '打开原平台',
    openMail: '打开邮件',
    markRead: '标为已读',
    markUnread: '标为未读',
    muteSource: '静音来源',
    unmuteSource: '取消静音',
    dismiss: '关闭提醒',
    star: '标星',
    move: '移动',
    archive: '归档',
    delete: '删除',
    syncStatus: '同步状态',
    close: '关闭',
    loading: '正在加载通知…',
    loadError: '操作未完成，请稍后重试。',
    refresh: '刷新',
    selectAll: '全选',
    clearSelect: '取消全选',
    batchDelete: '批量删除',
    batchMove: '批量移动',
    batchArchive: '批量归档',
    confirm: '确认执行',
    cancel: '取消',
    confirmDeletePrompt: '确定在邮件服务器上删除已选中的 {count} 封邮件？此操作会更改远端邮件。',
    confirmMovePrompt: '确定将已选中的 {count} 封邮件移动到目标文件夹？',
    confirmArchivePrompt: '确定将已选中的 {count} 封邮件归档？',
    targetFolderLabel: '目标文件夹',
    resolveConflict: '重置冲突游标',
    confirmConflictPrompt: '确认清理该邮箱 INBOX 的旧本地同步游标与失效邮件提醒并重新同步？（不会删除服务器邮件）',
    kinds: {
      newMail: '新邮件',
      connectionChanged: '连接状态',
      syncFailed: '同步异常',
      reauthorizationRequired: '需要重授权',
      webNotification: '网页通知',
      webNotificationPermission: '网页权限',
      localTask: '本地任务',
    },
    links: {
      connecting: '连接中',
      syncing: '补拉中',
      online: '已连接',
      polling: '轮询中',
      disconnected: '已断线，正在重连',
      reauthorize: '需要重新授权',
      failed: '同步失败',
      conflict: '文件夹标识已变化，已停止同步',
    },
  },
  zhHant: {
    title: '通知中心',
    subtitle: '集中顯示目前空間的郵件提醒、網頁通知與應用程式狀態。',
    workspaceTag: '空間',
    filterSource: '來源',
    filterAccount: '帳號',
    filterKind: '類型',
    filterMute: '靜音',
    filterTime: '時間',
    allSources: '全部來源',
    allAccounts: '全部帳號',
    allKinds: '全部類型',
    allMute: '全部狀態',
    onlyMuted: '僅已靜音',
    onlyUnmuted: '僅未靜音',
    allTime: '全部時間',
    timeToday: '今天',
    timeWeek: '近 7 天',
    unreadOnly: '僅未讀',
    mail: '郵箱',
    application: '應用程式狀態',
    mutedBadge: '聲音已靜音',
    eventMutedBadge: '勿擾/事件靜音',
    unreadBadge: '未讀',
    readBadge: '已讀',
    empty: '目前篩選條件下沒有通知。',
    openSite: '開啟原平台',
    openMail: '開啟郵件',
    markRead: '標為已讀',
    markUnread: '標為未讀',
    muteSource: '靜音來源',
    unmuteSource: '取消靜音',
    dismiss: '關閉提醒',
    star: '標星',
    move: '移動',
    archive: '封存',
    delete: '刪除',
    syncStatus: '同步狀態',
    close: '關閉',
    loading: '正在載入通知…',
    loadError: '操作未完成，請稍後重試。',
    refresh: '重新整理',
    selectAll: '全選',
    clearSelect: '取消全選',
    batchDelete: '批次刪除',
    batchMove: '批次移動',
    batchArchive: '批次封存',
    confirm: '確認執行',
    cancel: '取消',
    confirmDeletePrompt: '確定在郵件伺服器上刪除已選取的 {count} 封郵件？此操作會變更遠端郵件。',
    confirmMovePrompt: '確定將已選取的 {count} 封郵件移動到目標資料夾？',
    confirmArchivePrompt: '確定將已選取的 {count} 封郵件封存？',
    targetFolderLabel: '目標資料夾',
    resolveConflict: '重設衝突游標',
    confirmConflictPrompt: '確認清理該郵箱 INBOX 的舊本機同步游標與失效郵件提醒並重新同步？（不會刪除伺服器郵件）',
    kinds: {
      newMail: '新郵件',
      connectionChanged: '連線狀態',
      syncFailed: '同步異常',
      reauthorizationRequired: '需要重新授權',
      webNotification: '網頁通知',
      webNotificationPermission: '網頁權限',
      localTask: '本機任務',
    },
    links: {
      connecting: '連線中',
      syncing: '補同步中',
      online: '已連線',
      polling: '輪詢中',
      disconnected: '已斷線，正在重新連線',
      reauthorize: '需要重新授權',
      failed: '同步失敗',
      conflict: '資料夾識別碼已變更，已停止同步',
    },
  },
  en: {
    title: 'Notification center',
    subtitle: 'Unified mail alerts, web notifications, and app status for this workspace.',
    workspaceTag: 'Workspace',
    filterSource: 'Source',
    filterAccount: 'Account',
    filterKind: 'Type',
    filterMute: 'Mute',
    filterTime: 'Time',
    allSources: 'All sources',
    allAccounts: 'All accounts',
    allKinds: 'All types',
    allMute: 'All mute states',
    onlyMuted: 'Muted only',
    onlyUnmuted: 'Unmuted only',
    allTime: 'All time',
    timeToday: 'Today',
    timeWeek: 'Last 7 days',
    unreadOnly: 'Unread only',
    mail: 'Mail',
    application: 'App status',
    mutedBadge: 'Sound muted',
    eventMutedBadge: 'Quiet/event muted',
    unreadBadge: 'Unread',
    readBadge: 'Read',
    empty: 'No notifications match the current filter.',
    openSite: 'Open site',
    openMail: 'Open mail',
    markRead: 'Mark read',
    markUnread: 'Mark unread',
    muteSource: 'Mute source',
    unmuteSource: 'Unmute source',
    dismiss: 'Dismiss',
    star: 'Star',
    move: 'Move',
    archive: 'Archive',
    delete: 'Delete',
    syncStatus: 'Sync status',
    close: 'Close',
    loading: 'Loading notifications…',
    loadError: 'Action failed. Please try again.',
    refresh: 'Refresh',
    selectAll: 'Select all',
    clearSelect: 'Clear',
    batchDelete: 'Delete selected',
    batchMove: 'Move selected',
    batchArchive: 'Archive selected',
    confirm: 'Confirm',
    cancel: 'Cancel',
    confirmDeletePrompt: 'Delete {count} selected email(s) on the mail server? This changes remote mail.',
    confirmMovePrompt: 'Move {count} selected email(s) to the target folder?',
    confirmArchivePrompt: 'Archive {count} selected email(s)?',
    targetFolderLabel: 'Target folder',
    resolveConflict: 'Reset conflict cursor',
    confirmConflictPrompt: 'Clear stale local INBOX cursor and invalidated mail alerts for this account and resync? (Remote mail is untouched.)',
    kinds: {
      newMail: 'New mail',
      connectionChanged: 'Connection',
      syncFailed: 'Sync failed',
      reauthorizationRequired: 'Reauth required',
      webNotification: 'Web alert',
      webNotificationPermission: 'Web permission',
      localTask: 'Local task',
    },
    links: {
      connecting: 'Connecting',
      syncing: 'Syncing',
      online: 'Connected',
      polling: 'Polling',
      disconnected: 'Disconnected, reconnecting',
      reauthorize: 'Reauthorization required',
      failed: 'Sync failed',
      conflict: 'Folder identity changed; sync stopped',
    },
  },
};

export interface NotificationCenterPageProps {
  ui: ResolvedUi;
  workspaceId: string;
  workspaceName?: string;
  events: NotificationEvent[];
  accounts: MailAccount[];
  capabilities: Record<string, MailCapabilities | undefined>;
  links: Record<string, LinkState>;
  mutedSources: Source[];
  onToggleRead: (eventId: string, unread: boolean) => void;
  onToggleMute?: (source: Source) => void;
  onSetSourceMuted?: (source: Source, muted: boolean) => void;
  onDismiss: (eventId: string) => void;
  onOpenSite: (site: SiteId) => void;
  onOpenMail?: (accountId?: string, remoteId?: RemoteMessageId) => void;
  onMailAction?: (
    eventId: string,
    action: 'star' | 'moveMessages' | 'archiveMessages' | 'deleteMessages',
    targetFolder?: string,
  ) => void;
  onResolveConflict?: (accountId: string, folder: string) => void;
  onRefresh?: () => void;
  onClose?: () => void;
  feedback?: string | null;
}

function eventSource(event: NotificationEvent): Source {
  if (event.origin.source === 'mail') return 'mail';
  if (event.origin.source === 'social') return event.origin.platform;
  return 'application';
}

function formatTime(ms: number, ui: ResolvedUi): string {
  if (!Number.isFinite(ms) || ms <= 0) return '';
  try {
    const locale = ui === 'en' ? 'en-US' : ui === 'zhHant' ? 'zh-TW' : 'zh-CN';
    return new Intl.DateTimeFormat(locale, {
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(new Date(ms));
  } catch {
    return new Date(ms).toISOString().slice(0, 16).replace('T', ' ');
  }
}

export function NotificationCenterPage({
  ui,
  workspaceId,
  workspaceName,
  events,
  accounts,
  capabilities,
  links,
  mutedSources,
  onToggleRead,
  onToggleMute,
  onSetSourceMuted,
  onDismiss,
  onOpenSite,
  onOpenMail,
  onMailAction,
  onResolveConflict,
  onRefresh,
  onClose,
  feedback,
}: NotificationCenterPageProps) {
  const c = COPY[ui];
  const [sourceFilter, setSourceFilter] = useState<'all' | Source>('all');
  const [accountFilter, setAccountFilter] = useState<'all' | string>('all');
  const [kindFilter, setKindFilter] = useState<KindFilter>('all');
  const [muteFilter, setMuteFilter] = useState<MuteFilter>('all');
  const [timeFilter, setTimeFilter] = useState<TimeFilter>('all');
  const [unreadOnly, setUnreadOnly] = useState(false);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [pendingMail, setPendingMail] = useState<
    null | { action: DestructiveMailAction; ids: string[] }
  >(null);
  const [targetFolder, setTargetFolder] = useState('Archive');
  const [pendingConflictAccount, setPendingConflictAccount] = useState<string | null>(null);

  // Clear selections and pending confirmations whenever the workspace changes.
  useEffect(() => {
    setSelectedIds([]);
    setPendingMail(null);
    setPendingConflictAccount(null);
  }, [workspaceId]);

  const accountMap = useMemo(
    () => new Map(accounts.map((account) => [account.scope.accountId, account])),
    [accounts],
  );

  const filtered = useMemo(() => {
    const now = Date.now();
    const startOfToday = new Date();
    startOfToday.setHours(0, 0, 0, 0);
    const todayMs = startOfToday.getTime();
    const weekMs = now - 7 * 86_400_000;

    return events.filter((event) => {
      if (event.workspaceId !== workspaceId) return false;
      const src = eventSource(event);
      if (sourceFilter !== 'all' && src !== sourceFilter) return false;
      if (accountFilter !== 'all') {
        const id =
          event.origin.source === 'mail' || event.origin.source === 'application'
            ? event.origin.accountId
            : null;
        if (id !== accountFilter) return false;
      }
      if (kindFilter !== 'all' && event.kind !== kindFilter) return false;
      const isMuted = mutedSources.includes(src) || event.state === 'muted';
      if (muteFilter === 'muted' && !isMuted) return false;
      if (muteFilter === 'unmuted' && isMuted) return false;
      if (timeFilter === 'today' && event.occurredAtMs < todayMs) return false;
      if (timeFilter === 'week' && event.occurredAtMs < weekMs) return false;
      if (unreadOnly && !event.unread) return false;
      return true;
    });
  }, [
    events,
    workspaceId,
    sourceFilter,
    accountFilter,
    kindFilter,
    muteFilter,
    timeFilter,
    unreadOnly,
    mutedSources,
  ]);

  const filteredMap = useMemo(
    () => new Map(filtered.map((event) => [event.id, event])),
    [filtered],
  );

  // Restrict every batch action strictly to currently visible items.
  const visibleSelectedIds = useMemo(
    () => selectedIds.filter((id) => filteredMap.has(id)),
    [selectedIds, filteredMap],
  );

  const allSelected =
    filtered.length > 0 && filtered.every((event) => visibleSelectedIds.includes(event.id));

  function canRunMailAction(event: NotificationEvent, action: DestructiveMailAction): boolean {
    if (event.origin.source !== 'mail') return false;
    const account = accountMap.get(event.origin.accountId);
    if (!account) return false;
    const caps = capabilities[event.origin.accountId] ?? null;
    return canManageMail(event, account, caps, action);
  }

  const anyVisibleCanMove = useMemo(
    () => filtered.some((event) => canRunMailAction(event, 'moveMessages')),
    [filtered, accountMap, capabilities],
  );
  const anyVisibleCanArchive = useMemo(
    () => filtered.some((event) => canRunMailAction(event, 'archiveMessages')),
    [filtered, accountMap, capabilities],
  );
  const anyVisibleCanDelete = useMemo(
    () => filtered.some((event) => canRunMailAction(event, 'deleteMessages')),
    [filtered, accountMap, capabilities],
  );

  const eligibleMoveIds = useMemo(
    () =>
      visibleSelectedIds.filter((id) => {
        const ev = filteredMap.get(id);
        return ev ? canRunMailAction(ev, 'moveMessages') : false;
      }),
    [visibleSelectedIds, filteredMap, accountMap, capabilities],
  );
  const eligibleArchiveIds = useMemo(
    () =>
      visibleSelectedIds.filter((id) => {
        const ev = filteredMap.get(id);
        return ev ? canRunMailAction(ev, 'archiveMessages') : false;
      }),
    [visibleSelectedIds, filteredMap, accountMap, capabilities],
  );
  const eligibleDeleteIds = useMemo(
    () =>
      visibleSelectedIds.filter((id) => {
        const ev = filteredMap.get(id);
        return ev ? canRunMailAction(ev, 'deleteMessages') : false;
      }),
    [visibleSelectedIds, filteredMap, accountMap, capabilities],
  );

  function toggleSelectAll() {
    setSelectedIds(allSelected ? [] : filtered.map((event) => event.id));
  }

  function toggleSelect(id: string) {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id],
    );
  }

  function setSourceMuted(src: Source, muted: boolean) {
    if (onSetSourceMuted) {
      onSetSourceMuted(src, muted);
    } else if (onToggleMute) {
      const currentlyMuted = mutedSources.includes(src);
      if (currentlyMuted !== muted) {
        onToggleMute(src);
      }
    }
  }

  function runBatchRead(unread: boolean) {
    for (const id of visibleSelectedIds) onToggleRead(id, unread);
  }

  function runBatchMute() {
    const seen = new Set<Source>();
    for (const id of visibleSelectedIds) {
      const event = filteredMap.get(id);
      if (!event) continue;
      const src = eventSource(event);
      if (!seen.has(src)) {
        seen.add(src);
        setSourceMuted(src, true);
      }
    }
  }

  function runBatchDismiss() {
    for (const id of visibleSelectedIds) onDismiss(id);
    setSelectedIds((prev) => prev.filter((id) => !visibleSelectedIds.includes(id)));
  }

  function openMailConfirm(action: DestructiveMailAction, ids: string[]) {
    if (ids.length === 0) return;
    if (action === 'moveMessages' && !targetFolder.trim()) {
      setTargetFolder('Archive');
    }
    setPendingMail({ action, ids });
  }

  function confirmMailAction() {
    if (!pendingMail) return;
    const folder = pendingMail.action === 'moveMessages' ? targetFolder.trim() : undefined;
    if (pendingMail.action === 'moveMessages' && !folder) return;
    for (const id of pendingMail.ids) {
      onMailAction?.(id, pendingMail.action, folder);
    }
    const done = new Set(pendingMail.ids);
    setPendingMail(null);
    setSelectedIds((prev) => prev.filter((id) => !done.has(id)));
  }

  function sourceLabel(src: Source): string {
    if (src === 'mail') return c.mail;
    if (src === 'application') return c.application;
    return SITE_NAMES[src];
  }

  const confirmPromptText = pendingMail
    ? (pendingMail.action === 'deleteMessages'
        ? c.confirmDeletePrompt
        : pendingMail.action === 'moveMessages'
          ? c.confirmMovePrompt
          : c.confirmArchivePrompt
      ).replace('{count}', String(pendingMail.ids.length))
    : '';

  return (
    <section className="nc-page" aria-label={c.title}>
      <header className="nc-header">
        <div className="nc-heading">
          <h2>
            {c.title}
            {workspaceName ? ` · ${workspaceName}` : ''}
          </h2>
          <p>{c.subtitle}</p>
        </div>
        <div className="nc-header-actions">
          {onRefresh && (
            <button type="button" onClick={onRefresh}>
              {c.refresh}
            </button>
          )}
          {onClose && (
            <button type="button" className="settings-back" onClick={onClose}>
              {c.close}
            </button>
          )}
        </div>
      </header>

      {feedback && (
        <p role="status" className="nc-feedback">
          {feedback}
        </p>
      )}

      {Object.keys(links).length > 0 && (
        <div className="nc-links" aria-label={c.syncStatus}>
          {Object.entries(links).map(([accountId, state]) => {
            const name = accountMap.get(accountId)?.displayName || accountId.slice(0, 8);
            const warn =
              state === 'disconnected' ||
              state === 'reauthorize' ||
              state === 'failed' ||
              state === 'conflict';
            return (
              <span key={accountId} className={`nc-link-chip${warn ? ' warn' : ''}`}>
                {name} · {c.links[state]}
                {state === 'conflict' && onResolveConflict && (
                  <button
                    type="button"
                    className="nc-conflict-btn"
                    onClick={() => setPendingConflictAccount(accountId)}
                  >
                    {c.resolveConflict}
                  </button>
                )}
              </span>
            );
          })}
        </div>
      )}

      {pendingConflictAccount && onResolveConflict && (
        <div
          role="dialog"
          className="nc-dialog"
          aria-label={c.resolveConflict}
          onKeyDown={(event) => {
            event.key === 'Escape' && (event.preventDefault(), setPendingConflictAccount(null));
          }}
        >
          <p>{c.confirmConflictPrompt}</p>
          <div className="nc-dialog-actions">
            <button
              type="button"
              onClick={() => {
                onResolveConflict(pendingConflictAccount, 'INBOX');
                setPendingConflictAccount(null);
              }}
            >
              {c.confirm}
            </button>
            <button type="button" autoFocus onClick={() => setPendingConflictAccount(null)}>
              {c.cancel}
            </button>
          </div>
        </div>
      )}

      <div className="nc-filters">
        <label>
          {c.filterSource}
          <select
            value={sourceFilter}
            onChange={(e) => setSourceFilter(e.target.value as 'all' | Source)}
          >
            <option value="all">{c.allSources}</option>
            <option value="mail">{c.mail}</option>
            <option value="application">{c.application}</option>
            {SITE_ORDER.map((site) => (
              <option key={site} value={site}>
                {SITE_NAMES[site]}
              </option>
            ))}
          </select>
        </label>

        <label>
          {c.filterAccount}
          <select value={accountFilter} onChange={(e) => setAccountFilter(e.target.value)}>
            <option value="all">{c.allAccounts}</option>
            {accounts.map((account) => (
              <option key={account.scope.accountId} value={account.scope.accountId}>
                {account.displayName || account.address}
              </option>
            ))}
          </select>
        </label>

        <label>
          {c.filterKind}
          <select
            aria-label={c.filterKind}
            value={kindFilter}
            onChange={(e) => setKindFilter(e.target.value as KindFilter)}
          >
            <option value="all">{c.allKinds}</option>
            {(Object.keys(c.kinds) as NotificationEvent['kind'][]).map((k) => (
              <option key={k} value={k}>
                {c.kinds[k]}
              </option>
            ))}
          </select>
        </label>

        <label>
          {c.filterMute}
          <select
            aria-label={c.filterMute}
            value={muteFilter}
            onChange={(e) => setMuteFilter(e.target.value as MuteFilter)}
          >
            <option value="all">{c.allMute}</option>
            <option value="muted">{c.onlyMuted}</option>
            <option value="unmuted">{c.onlyUnmuted}</option>
          </select>
        </label>

        <label>
          {c.filterTime}
          <select
            aria-label={c.filterTime}
            value={timeFilter}
            onChange={(e) => setTimeFilter(e.target.value as TimeFilter)}
          >
            <option value="all">{c.allTime}</option>
            <option value="today">{c.timeToday}</option>
            <option value="week">{c.timeWeek}</option>
          </select>
        </label>

        <label className="nc-checkbox">
          <input
            type="checkbox"
            checked={unreadOnly}
            onChange={(e) => setUnreadOnly(e.target.checked)}
          />
          {c.unreadOnly}
        </label>
      </div>

      {filtered.length > 0 && (
        <div className="nc-filters" aria-label="batch-actions">
          <label className="nc-checkbox">
            <input type="checkbox" checked={allSelected} onChange={toggleSelectAll} />
            {allSelected ? c.clearSelect : c.selectAll}
          </label>
          <button
            type="button"
            disabled={visibleSelectedIds.length === 0}
            onClick={() => runBatchRead(false)}
          >
            {c.markRead}
          </button>
          <button
            type="button"
            disabled={visibleSelectedIds.length === 0}
            onClick={() => runBatchRead(true)}
          >
            {c.markUnread}
          </button>
          <button
            type="button"
            disabled={visibleSelectedIds.length === 0}
            onClick={runBatchMute}
          >
            {c.muteSource}
          </button>
          <button
            type="button"
            disabled={visibleSelectedIds.length === 0}
            onClick={runBatchDismiss}
          >
            {c.dismiss}
          </button>
          {anyVisibleCanMove && (
            <button
              type="button"
              disabled={eligibleMoveIds.length === 0}
              onClick={() => openMailConfirm('moveMessages', eligibleMoveIds)}
            >
              {c.batchMove}
            </button>
          )}
          {anyVisibleCanArchive && (
            <button
              type="button"
              disabled={eligibleArchiveIds.length === 0}
              onClick={() => openMailConfirm('archiveMessages', eligibleArchiveIds)}
            >
              {c.batchArchive}
            </button>
          )}
          {anyVisibleCanDelete && (
            <button
              type="button"
              disabled={eligibleDeleteIds.length === 0}
              onClick={() => openMailConfirm('deleteMessages', eligibleDeleteIds)}
            >
              {c.batchDelete}
            </button>
          )}
        </div>
      )}

      {pendingMail && (
        <div
          role="dialog"
          className="nc-dialog"
          aria-label={c.confirm}
          onKeyDown={(event) => {
            event.key === 'Escape' && (event.preventDefault(), setPendingMail(null));
          }}
        >
          <p>{confirmPromptText}</p>
          {pendingMail.action === 'moveMessages' && (
            <label className="nc-target-folder">
              {c.targetFolderLabel}
              <input
                type="text"
                autoFocus={pendingMail.action === 'moveMessages'}
                value={targetFolder}
                onChange={(e) => setTargetFolder(e.target.value)}
                placeholder="Archive"
              />
            </label>
          )}
          <div className="nc-dialog-actions">
            <button
              type="button"
              disabled={pendingMail.action === 'moveMessages' && !targetFolder.trim()}
              onClick={confirmMailAction}
            >
              {c.confirm}
            </button>
            <button type="button" autoFocus={pendingMail.action !== 'moveMessages'} onClick={() => setPendingMail(null)}>
              {c.cancel}
            </button>
          </div>
        </div>
      )}

      {filtered.length === 0 ? (
        <p className="nc-empty">{c.empty}</p>
      ) : (
        <ul className="nc-list">
          {filtered.map((event) => {
            const src = eventSource(event);
            const mailOrigin = event.origin.source === 'mail' ? event.origin : null;
            const sourceMuted = mutedSources.includes(src);
            const eventMuted = !sourceMuted && event.state === 'muted';
            const account =
              event.origin.source === 'mail' ? accountMap.get(event.origin.accountId) : undefined;
            const caps =
              event.origin.source === 'mail'
                ? (capabilities[event.origin.accountId] ?? null)
                : null;
            const canStar = account ? canManageMail(event, account, caps, 'star') : false;
            const canMove = account ? canManageMail(event, account, caps, 'moveMessages') : false;
            const canArchive = account
              ? canManageMail(event, account, caps, 'archiveMessages')
              : false;
            const canDelete = account
              ? canManageMail(event, account, caps, 'deleteMessages')
              : false;
            const formattedTime = formatTime(event.occurredAtMs, ui);

            return (
              <li key={event.id} className={`nc-item${event.unread ? ' unread' : ''}`}>
                <div className="nc-item-meta">
                  <input
                    type="checkbox"
                    aria-label={`select-${event.id}`}
                    checked={visibleSelectedIds.includes(event.id)}
                    onChange={() => toggleSelect(event.id)}
                  />
                  <span className="nc-badge">{sourceLabel(src)}</span>
                  <span className="nc-badge">{c.kinds[event.kind]}</span>
                  <span className="nc-badge">{event.unread ? c.unreadBadge : c.readBadge}</span>
                  {sourceMuted && <span className="nc-badge muted">{c.mutedBadge}</span>}
                  {eventMuted && <span className="nc-badge muted">{c.eventMutedBadge}</span>}
                  {account && (
                    <span className="nc-account">{account.displayName || account.address}</span>
                  )}
                  {formattedTime && <time className="nc-time">{formattedTime}</time>}
                </div>
                <div className="nc-item-title">{event.title || c.kinds[event.kind]}</div>
                {event.sender && <div className="nc-item-sender">{event.sender}</div>}
                <div className="nc-item-actions">
                  <button type="button" onClick={() => onToggleRead(event.id, !event.unread)}>
                    {event.unread ? c.markRead : c.markUnread}
                  </button>
                  <button type="button" onClick={() => setSourceMuted(src, !sourceMuted)}>
                    {sourceMuted ? c.unmuteSource : c.muteSource}
                  </button>
                  <button type="button" onClick={() => onDismiss(event.id)}>
                    {c.dismiss}
                  </button>
                  {event.origin.source === 'social' && (
                    <button
                      type="button"
                      onClick={() =>
                        onOpenSite(
                          event.origin.source === 'social' ? event.origin.platform : 'whatsapp',
                        )
                      }
                    >
                      {c.openSite}
                    </button>
                  )}
                  {mailOrigin && onOpenMail && (
                    <button
                      type="button"
                      onClick={() => onOpenMail(mailOrigin.accountId, mailOrigin.remoteId)}
                    >
                      {c.openMail}
                    </button>
                  )}
                  {canStar && (
                    <button type="button" onClick={() => onMailAction?.(event.id, 'star')}>
                      {c.star}
                    </button>
                  )}
                  {canMove && (
                    <button
                      type="button"
                      onClick={() => openMailConfirm('moveMessages', [event.id])}
                    >
                      {c.move}
                    </button>
                  )}
                  {canArchive && (
                    <button
                      type="button"
                      onClick={() => openMailConfirm('archiveMessages', [event.id])}
                    >
                      {c.archive}
                    </button>
                  )}
                  {canDelete && (
                    <button
                      type="button"
                      onClick={() => openMailConfirm('deleteMessages', [event.id])}
                    >
                      {c.delete}
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

export interface NotificationCenterOverlayProps {
  bridge: AppBridge;
  workspaceId: WorkspaceId;
  workspaceName?: string;
  ui: ResolvedUi;
  onOpenSite: (site: SiteId) => void;
  onOpenMail?: (accountId?: string, remoteId?: RemoteMessageId) => void;
  onClose: () => void;
}

export function NotificationCenterOverlay({
  bridge,
  workspaceId,
  workspaceName,
  ui,
  onOpenSite,
  onOpenMail,
  onClose,
}: NotificationCenterOverlayProps) {
  const c = COPY[ui];
  const [status, setStatus] = useState<NotificationStatus | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);
  const version = useRef(0);

  async function run(action: NotificationAction) {
    const rev = ++version.current;
    try {
      const next = await bridge.notifications(workspaceId, action);
      if (rev !== version.current || next.workspace !== workspaceId) return;
      setStatus(next);
      setFeedback(null);
    } catch {
      if (rev === version.current) {
        setFeedback(c.loadError);
      }
    }
  }

  useEffect(() => {
    void run({ kind: 'listEvents' });
    const timer = window.setInterval(() => {
      void run({ kind: 'listEvents' });
    }, 5000);
    return () => {
      version.current += 1;
      window.clearInterval(timer);
    };
  }, [bridge, workspaceId]);

  return (
    <main className="settings-page nc-overlay-main" aria-label={c.title}>
      <div className="settings-container">
        <NotificationCenterPage
          key={workspaceId}
          ui={ui}
          workspaceId={workspaceId}
          workspaceName={workspaceName}
          events={status?.events ?? []}
          accounts={status?.accounts ?? []}
          capabilities={status?.capabilities ?? {}}
          links={status?.links ?? {}}
          mutedSources={status?.preferences.muted ?? []}
          feedback={feedback ?? (!status ? c.loading : null)}
          onToggleRead={(eventId, unread) =>
            void run({ kind: 'setEventsRead', eventIds: [eventId], unread })
          }
          onSetSourceMuted={(source, muted) =>
            void run({ kind: 'setSourceMuted', source, muted })
          }
          onDismiss={(eventId) => void run({ kind: 'dismissEvents', eventIds: [eventId] })}
          onOpenSite={onOpenSite}
          onOpenMail={onOpenMail}
          onRefresh={() => void run({ kind: 'listEvents' })}
          onClose={onClose}
          onMailAction={(eventId, action, targetFolder) =>
            void run({
              kind: 'mailAction',
              eventIds: [eventId],
              action: action as MailMessageAction,
              targetFolder: targetFolder ?? null,
              confirmed: action !== 'star',
            })
          }
          onResolveConflict={(accountId, folder) =>
            void run({ kind: 'resolveConflict', accountId, folder, confirmed: true })
          }
        />
        {onOpenMail && (
          <div className="nc-overlay-footer">
            <button type="button" className="mail-ws-btn" onClick={() => onOpenMail()}>
              {c.mail}
            </button>
          </div>
        )}
      </div>
    </main>
  );
}
