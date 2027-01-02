import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent } from 'react';
import type { AppBridge } from './bridge';
import type { ResolvedUi } from './i18n';
import type {
  MailAccount,
  MailBody,
  MailCapabilities,
  MailFolder,
  MailMessage,
  MailMessageAction,
  RemoteMessageId,
} from './mail';
import { MailAccountsPage } from './MailAccountsPage';
import type { Snippet, WorkspaceId } from './model';
import './mail-workspace.css';

const COPY: Record<
  ResolvedUi,
  {
    title: string;
    back: string;
    addAccount: string;
    manageAccounts: string;
    refresh: string;
    emptyTitle: string;
    emptyHint: string;
    folders: string;
    messages: string;
    noMessages: string;
    selectMessage: string;
    loading: string;
    plainView: string;
    htmlView: string;
    blockedImages: string;
    loadRemoteImages: string;
    markRead: string;
    markUnread: string;
    star: string;
    unstar: string;
    deleteMsg: string;
    confirmDelete: string;
    move: string;
    moveTo: string;
    archive: string;
    confirmMove: string;
    confirmArchive: string;
    reauthorize: string;
    reauthDone: string;
    cancel: string;
    webmailNotice: string;
    detachWebmail: string;
    reopenEmbedded: string;
    webmailMounted: string;
    noSubject: string;
    error: string;
    truncatedHint: string;
    updateCreds: string;
    credKindLabel: string;
    credPassword: string;
    credAppPassword: string;
    credAccessToken: string;
    credSecretLabel: string;
    credLoginLabel: string;
    credSave: string;
    credSaved: string;
    snippetsBtn: string;
    snippetsEmpty: string;
    snippetCopied: string;
  }
> = {
  zhHans: {
    title: '邮箱工作台',
    back: '返回平台',
    addAccount: '+ 添加邮箱',
    manageAccounts: '管理账号',
    refresh: '刷新同步',
    emptyTitle: '当前空间尚未添加邮箱',
    emptyHint: '支持常见邮箱预设、授权码、OAuth、访问令牌、本地桥接与 HTTPS 网页邮箱。',
    folders: '文件夹',
    messages: '邮件列表',
    noMessages: '此文件夹暂无本地已同步邮件',
    selectMessage: '选择左侧邮件以按需安全阅读正文（正文默认不落盘）',
    loading: '正在加载…',
    plainView: '纯文本',
    htmlView: '净化 HTML',
    blockedImages: '已默认拦截 {count} 张远程图片以防追踪',
    loadRemoteImages: '加载本封邮件远程图片',
    markRead: '标为已读',
    markUnread: '标为未读',
    star: '标星',
    unstar: '取消标星',
    deleteMsg: '删除',
    confirmDelete: '确认删除这封邮件？',
    move: '移动',
    moveTo: '移动到',
    archive: '归档',
    confirmMove: '确认将这封邮件移动到所选文件夹？',
    confirmArchive: '确认归档这封邮件？',
    reauthorize: '重新授权',
    reauthDone: 'OAuth 授权已更新。',
    cancel: '取消',
    webmailNotice: '网页模式在隔离 WebView2 中打开，不纳入统一 IMAP 列表。',
    detachWebmail: '拆出独立窗口',
    reopenEmbedded: '重新加载内嵌',
    webmailMounted: '内嵌网页邮箱视图已挂载于下方内容区。',
    noSubject: '（无主题）',
    error: '操作未完成，请稍后重试。',
    truncatedHint: '内容超过显示上限，已截断。',
    updateCreds: '更新凭据',
    credKindLabel: '凭据类型',
    credPassword: '密码',
    credAppPassword: '授权码',
    credAccessToken: '访问令牌',
    credSecretLabel: '新凭据（保存后不回显）',
    credLoginLabel: '登录用户名（留空不变）',
    credSave: '保存凭据',
    credSaved: '凭据已更新。',
    snippetsBtn: '话术',
    snippetsEmpty: '当前空间暂无话术。',
    snippetCopied: '已复制话术到剪贴板。',
  },
  zhHant: {
    title: '郵箱工作台',
    back: '返回平台',
    addAccount: '+ 新增郵箱',
    manageAccounts: '管理帳號',
    refresh: '重新同步',
    emptyTitle: '目前空間尚未新增郵箱',
    emptyHint: '支援常見郵箱預設、授權碼、OAuth、存取權杖、本機橋接與 HTTPS 網頁郵箱。',
    folders: '資料夾',
    messages: '郵件清單',
    noMessages: '此資料夾暫無本機已同步郵件',
    selectMessage: '選擇左側郵件以按需安全閱讀內文（內文預設不落盤）',
    loading: '正在載入…',
    plainView: '純文字',
    htmlView: '淨化 HTML',
    blockedImages: '已預設封鎖 {count} 張遠端圖片以防追蹤',
    loadRemoteImages: '載入此郵件遠端圖片',
    markRead: '標為已讀',
    markUnread: '標為未讀',
    star: '標星',
    unstar: '取消標星',
    deleteMsg: '刪除',
    confirmDelete: '確認刪除此郵件？',
    move: '移動',
    moveTo: '移動到',
    archive: '封存',
    confirmMove: '確認將此郵件移動到所選資料夾？',
    confirmArchive: '確認封存此郵件？',
    reauthorize: '重新授權',
    reauthDone: 'OAuth 授權已更新。',
    cancel: '取消',
    webmailNotice: '網頁模式於隔離 WebView2 中開啟，不納入統一 IMAP 清單。',
    detachWebmail: '拆出獨立視窗',
    reopenEmbedded: '重新載入內嵌',
    webmailMounted: '內嵌網頁郵箱檢視已掛載於下方內容區。',
    noSubject: '（無主旨）',
    error: '操作未完成，請稍後重試。',
    truncatedHint: '內容超過顯示上限，已截斷。',
    updateCreds: '更新憑證',
    credKindLabel: '憑證類型',
    credPassword: '密碼',
    credAppPassword: '授權碼',
    credAccessToken: '存取權杖',
    credSecretLabel: '新憑證（儲存後不回顯）',
    credLoginLabel: '登入帳號（留空不變）',
    credSave: '儲存憑證',
    credSaved: '憑證已更新。',
    snippetsBtn: '話術',
    snippetsEmpty: '目前空間暫無話術。',
    snippetCopied: '已複製話術到剪貼簿。',
  },
  en: {
    title: 'Mail workspace',
    back: 'Back to platform',
    addAccount: '+ Add mail',
    manageAccounts: 'Manage accounts',
    refresh: 'Sync folder',
    emptyTitle: 'No mail accounts in this workspace',
    emptyHint: 'Supports provider presets, app passwords, OAuth, access tokens, local bridges, and HTTPS webmail.',
    folders: 'Folders',
    messages: 'Messages',
    noMessages: 'No synced messages in this folder yet',
    selectMessage: 'Select a message to read securely on demand (bodies are not cached on disk).',
    loading: 'Loading…',
    plainView: 'Plain text',
    htmlView: 'Sanitized HTML',
    blockedImages: 'Blocked {count} remote image(s) to prevent tracking',
    loadRemoteImages: 'Load remote images for this message',
    markRead: 'Mark read',
    markUnread: 'Mark unread',
    star: 'Star',
    unstar: 'Unstar',
    deleteMsg: 'Delete',
    confirmDelete: 'Delete this message?',
    move: 'Move',
    moveTo: 'Move to',
    archive: 'Archive',
    confirmMove: 'Move this message to the selected folder?',
    confirmArchive: 'Archive this message?',
    reauthorize: 'Reauthorize',
    reauthDone: 'OAuth authorization updated.',
    cancel: 'Cancel',
    webmailNotice: 'Web mode runs in an isolated WebView2 and is not merged into the unified IMAP list.',
    detachWebmail: 'Pop out window',
    reopenEmbedded: 'Reload embedded',
    webmailMounted: 'Embedded webmail view is mounted in the content area below.',
    noSubject: '(No subject)',
    error: 'Operation failed. Please try again.',
    truncatedHint: 'Message content exceeded display limit and was truncated.',
    updateCreds: 'Update credentials',
    credKindLabel: 'Credential type',
    credPassword: 'Password',
    credAppPassword: 'App password',
    credAccessToken: 'Access token',
    credSecretLabel: 'New secret (never echoed after saving)',
    credLoginLabel: 'Login name (leave blank to keep)',
    credSave: 'Save credential',
    credSaved: 'Credentials updated.',
    snippetsBtn: 'Snippets',
    snippetsEmpty: 'No snippets in this workspace.',
    snippetCopied: 'Snippet copied to clipboard.',
  },
};

export interface MailWorkspacePageProps {
  bridge: AppBridge;
  workspaceId: WorkspaceId;
  ui: ResolvedUi;
  returning?: boolean;
  backLabel?: string;
  initialAccountId?: string | null;
  initialRemoteId?: RemoteMessageId | null;
  onClose: () => void;
}

export function MailWorkspacePage({
  bridge,
  workspaceId,
  ui,
  returning,
  backLabel,
  initialAccountId,
  initialRemoteId,
  onClose,
}: MailWorkspacePageProps) {
  const c = COPY[ui];
  const [accounts, setAccounts] = useState<MailAccount[]>([]);
  const [accountsLoaded, setAccountsLoaded] = useState(false);
  const [selectedAccountId, setSelectedAccountId] = useState<string | null>(initialAccountId ?? null);
  const [showWizard, setShowWizard] = useState(false);
  const [showCreds, setShowCreds] = useState(false);
  const [credKind, setCredKind] = useState<'password' | 'appPassword' | 'accessToken'>('appPassword');
  const [credSecret, setCredSecret] = useState('');
  const [credLogin, setCredLogin] = useState('');
  const [showSnippets, setShowSnippets] = useState(false);
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  const [folders, setFolders] = useState<MailFolder[]>([]);
  const [selectedFolder, setSelectedFolder] = useState('INBOX');
  const [messages, setMessages] = useState<MailMessage[]>([]);
  const [selectedMessage, setSelectedMessage] = useState<MailMessage | null>(null);
  const [body, setBody] = useState<MailBody | null>(null);
  const [viewMode, setViewMode] = useState<'plain' | 'html'>('plain');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [capabilities, setCapabilities] = useState<MailCapabilities | null>(null);
  const [confirmAction, setConfirmAction] = useState<{
    message: MailMessage;
    action: 'moveMessages' | 'archiveMessages' | 'deleteMessages';
    target?: string;
  } | null>(null);
  const [moveTarget, setMoveTarget] = useState('Archive');
  const bodyRev = useRef(0);
  const activeAccountRef = useRef<string | null>(selectedAccountId);
  activeAccountRef.current = selectedAccountId;
  const openedRemote = useRef<string | null>(null);

  const selectedAccount = accounts.find((a) => a.scope.accountId === selectedAccountId) ?? null;

  useEffect(() => {
    if (initialAccountId) {
      setSelectedAccountId(initialAccountId);
      setShowWizard(false);
    }
  }, [initialAccountId]);

  useEffect(() => {
    bodyRev.current += 1;
    setSelectedMessage(null);
    setBody(null);
    setViewMode('plain');
    setConfirmAction(null);
    setCredSecret('');
    setCredLogin('');
    setShowCreds(false);
    setCapabilities(null);
    setNotice(null);
    setBusy(false);
  }, [selectedAccountId]);

  const loadAccounts = useCallback(async () => {
    try {
      const state = await bridge.mailAccounts(workspaceId, { kind: 'list' });
      if (state.workspace !== workspaceId) return;
      setAccounts(state.accounts);
      setSelectedAccountId((prev) => {
        if (prev && state.accounts.some((a) => a.scope.accountId === prev)) return prev;
        if (initialAccountId && state.accounts.some((a) => a.scope.accountId === initialAccountId)) {
          return initialAccountId;
        }
        return state.accounts[0]?.scope.accountId ?? null;
      });
    } catch {
      setError(c.error);
    } finally {
      setAccountsLoaded(true);
    }
  }, [bridge, workspaceId, initialAccountId, c.error]);

  useEffect(() => {
    setError(null);
    setSelectedMessage(null);
    setBody(null);
    setFolders([]);
    setMessages([]);
    void loadAccounts();
  }, [loadAccounts]);

  const refreshStandardFolder = useCallback(
    async (accountId: string, preferredFolder: string) => {
      setBusy(true);
      setError(null);
      let folder = preferredFolder;
      try {
        try {
          const folderRes = await bridge.mailWorkspace(workspaceId, {
            kind: 'listFolders',
            accountId,
          });
          if (activeAccountRef.current !== accountId) return;
          const available = folderRes.folders?.filter((item) => item.name) ?? [];
          const selectable = available.filter((item) => item.selectable);
          if (available.length > 0) {
            setFolders(available);
            if (!selectable.some((item) => item.name === folder)) {
              folder = selectable[0]?.name ?? folder;
            }
          } else {
            setFolders([{ name: folder, delimiter: '/', specialUse: null, selectable: true }]);
          }
          if (folderRes.capabilities) setCapabilities(folderRes.capabilities);
        } catch {
          // A temporary folder-list failure should not hide already cached mail.
          if (activeAccountRef.current !== accountId) return;
          setFolders((current) =>
            current.length > 0
              ? current
              : [{ name: folder, delimiter: '/', specialUse: null, selectable: true }],
          );
        }

        setSelectedFolder(folder);
        try {
          const syncRes = await bridge.mailWorkspace(workspaceId, {
            kind: 'syncFolder',
            accountId,
            folder,
            limit: 50,
          });
          if (activeAccountRef.current !== accountId) return;
          setMessages(syncRes.messages ?? []);
          if (syncRes.capabilities) setCapabilities(syncRes.capabilities);
          return;
        } catch {
          // Fall through to the local index when the server is offline.
        }

        const cached = await bridge.mailWorkspace(workspaceId, {
          kind: 'listMessages',
          accountId,
          folder,
          limit: 50,
          offset: 0,
        });
        if (activeAccountRef.current !== accountId) return;
        setMessages(cached.messages ?? []);
        if (cached.capabilities) setCapabilities(cached.capabilities);
      } catch {
        if (activeAccountRef.current === accountId) setError(c.error);
      } finally {
        if (activeAccountRef.current === accountId) setBusy(false);
      }
    },
    [bridge, workspaceId, c.error],
  );

  useEffect(() => {
    // On remount an empty initial list says nothing about the retained WebView.
    // Wait for account resolution before deciding whether to close it.
    if (!accountsLoaded && !showWizard) return;
    if (!selectedAccount || showWizard) {
      void bridge.mailWorkspace(workspaceId, { kind: 'closeEmbeddedWebmail' }).catch(() => {});
      return;
    }
    const accountId = selectedAccount.scope.accountId;
    if (selectedAccount.connection.mode === 'web') {
      setFolders([]);
      setMessages([]);
      setSelectedMessage(null);
      setBody(null);
      void bridge
        .mailWorkspace(workspaceId, {
          kind: 'openEmbeddedWebmail',
          accountId,
          topBarPx: 88,
        })
        .catch(() => setError(c.error));
      return;
    }
    void bridge.mailWorkspace(workspaceId, { kind: 'closeEmbeddedWebmail' }).catch(() => {});
    const folder =
      initialRemoteId && selectedAccount.scope.accountId === initialAccountId
        ? initialRemoteId.folder
        : 'INBOX';
    void refreshStandardFolder(accountId, folder);
  }, [
    bridge,
    workspaceId,
    accountsLoaded,
    selectedAccount,
    showWizard,
    refreshStandardFolder,
    c.error,
    initialRemoteId,
    initialAccountId,
  ]);

  async function syncCurrent() {
    if (!selectedAccount || selectedAccount.connection.mode === 'web') return;
    await refreshStandardFolder(selectedAccount.scope.accountId, selectedFolder);
  }

  async function openMessage(msg: MailMessage, allowRemoteImages = false) {
    if (!selectedAccount || selectedAccount.connection.mode === 'web') return;
    if (msg.scope.accountId !== selectedAccount.scope.accountId) return;
    const accountId = selectedAccount.scope.accountId;
    const rev = ++bodyRev.current;
    setSelectedMessage(msg);
    setConfirmAction(null);
    setViewMode('plain');
    setBusy(true);
    setError(null);
    try {
      const res = await bridge.mailWorkspace(workspaceId, {
        kind: 'readMessage',
        accountId,
        remoteId: msg.remoteId,
        allowRemoteImages,
      });
      if (rev !== bodyRev.current || activeAccountRef.current !== accountId) return;
      setBody(res.body);
      if (res.capabilities) setCapabilities(res.capabilities);
      if (res.body && !res.body.text && res.body.sanitizedHtml) {
        setViewMode('html');
      }
    } catch {
      if (rev === bodyRev.current) setError(c.error);
    } finally {
      if (rev === bodyRev.current) setBusy(false);
    }
  }

  async function runAction(
    msg: MailMessage,
    action: MailMessageAction,
    confirmed = false,
    targetFolder?: string,
  ) {
    if (!selectedAccount || selectedAccount.connection.mode === 'web') return;
    if (msg.scope.accountId !== selectedAccount.scope.accountId) return;
    const accountId = selectedAccount.scope.accountId;
    setBusy(true);
    setError(null);
    try {
      const res = await bridge.mailWorkspace(workspaceId, {
        kind: 'applyMessageAction',
        accountId,
        remoteId: msg.remoteId,
        action,
        targetFolder: targetFolder ?? null,
        confirmed,
      });
      if (activeAccountRef.current !== accountId) return;
      const nextMessages = res.messages ?? [];
      setMessages(nextMessages);
      if (res.capabilities) setCapabilities(res.capabilities);
      setConfirmAction(null);
      if (action === 'markRead' || action === 'markUnread' || action === 'star' || action === 'unstar') {
        const nextSelected = nextMessages.find(
          (item) =>
            item.remoteId.folder === msg.remoteId.folder &&
            item.remoteId.uidValidity === msg.remoteId.uidValidity &&
            item.remoteId.uid === msg.remoteId.uid,
        );
        if (nextSelected) {
          setSelectedMessage(nextSelected);
        } else {
          setSelectedMessage((current) => {
            if (!current) return current;
            return {
              ...current,
              flags: {
                ...current.flags,
                seen: action === 'markRead' ? true : action === 'markUnread' ? false : current.flags.seen,
                flagged: action === 'star' ? true : action === 'unstar' ? false : current.flags.flagged,
              },
            };
          });
        }
      }
      if (
        action === 'deleteMessages' ||
        action === 'archiveMessages' ||
        action === 'moveMessages'
      ) {
        bodyRev.current += 1;
        setSelectedMessage(null);
        setBody(null);
        setViewMode('plain');
      }
    } catch {
      if (activeAccountRef.current === accountId) setError(c.error);
    } finally {
      if (activeAccountRef.current === accountId) setBusy(false);
    }
  }

  useEffect(() => {
    if (!initialRemoteId || !selectedAccount || selectedAccount.connection.mode === 'web') return;
    if (selectedAccount.scope.accountId !== initialAccountId) return;
    const key = `${selectedAccount.scope.accountId}:${initialRemoteId.folder}:${initialRemoteId.uidValidity}:${initialRemoteId.uid}`;
    if (openedRemote.current === key) return;
    const match = messages.find(
      (message) =>
        message.remoteId.folder === initialRemoteId.folder &&
        message.remoteId.uidValidity === initialRemoteId.uidValidity &&
        message.remoteId.uid === initialRemoteId.uid,
    );
    if (match) {
      openedRemote.current = key;
      void openMessage(match, false);
    }
  }, [messages, initialRemoteId, initialAccountId, selectedAccount]);

  async function popOutWebmail() {
    if (!selectedAccount || selectedAccount.connection.mode !== 'web') return;
    setError(null);
    try {
      await bridge.mailWorkspace(workspaceId, {
        kind: 'detachWebmail',
        accountId: selectedAccount.scope.accountId,
      });
    } catch {
      setError(c.error);
    }
  }

  function reopenEmbedded() {
    if (!selectedAccount || selectedAccount.connection.mode !== 'web') return;
    setError(null);
    void bridge
      .mailWorkspace(workspaceId, {
        kind: 'openEmbeddedWebmail',
        accountId: selectedAccount.scope.accountId,
        topBarPx: 88,
      })
      .catch(() => setError(c.error));
  }

  async function submitCredentials() {
    if (!selectedAccount || !credSecret.trim()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await bridge.mailAccounts(workspaceId, {
        kind: 'updateCredentials',
        accountId: selectedAccount.scope.accountId,
        credentialKind: credKind,
        secret: credSecret,
        login: credLogin.trim() || null,
      });
      setCredSecret('');
      setCredLogin('');
      setShowCreds(false);
      setNotice(c.credSaved);
    } catch {
      setError(c.error);
    } finally {
      setBusy(false);
    }
  }

  async function reauthorize() {
    if (!selectedAccount || selectedAccount.connection.mode !== 'standard') return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const state = await bridge.mailAccounts(workspaceId, {
        kind: 'oauthReauthorize',
        accountId: selectedAccount.scope.accountId,
      });
      if (state.workspace === workspaceId) {
        setAccounts(state.accounts);
        setNotice(c.reauthDone);
      }
    } catch {
      setError(c.error);
    } finally {
      setBusy(false);
    }
  }

  async function toggleSnippets() {
    const next = !showSnippets;
    setShowSnippets(next);
    if (next) {
      try {
        const res = await bridge.snippets(workspaceId, { kind: 'list' });
        setSnippets(res.snippets);
      } catch {
        setError(c.error);
      }
    }
  }

  async function copySnippet(text: string) {
    try {
      await bridge.copyText(text);
      setNotice(c.snippetCopied);
      setShowSnippets(false);
    } catch {
      setError(c.error);
    }
  }

  function handleHtmlClick(event: MouseEvent<HTMLDivElement>) {
    const anchor =
      event.target instanceof Element ? event.target.closest('a[data-external-link]') : null;
    if (!anchor) return;
    event.preventDefault();
    const href = anchor.getAttribute('href');
    if (!href) return;
    void bridge.openExternalLink(href).catch(() => setError(c.error));
  }

  const moveDestinations = folders.filter(
    (folder) => folder.selectable && folder.name !== selectedFolder,
  );
  const moveChoice = moveDestinations.some((folder) => folder.name === moveTarget)
    ? moveTarget
    : (moveDestinations[0]?.name ?? '');
  const archiveDestination = folders.find((folder) => {
    if (!folder.selectable) return false;
    if (folder.specialUse === 'archive' || folder.specialUse === 'all') return true;
    return folder.name.trim().toLowerCase() === 'archive';
  })?.name;

  return (
    <main className="mail-workspace" aria-label={c.title} inert={returning} aria-busy={returning}>
      <header className="mail-ws-topbar">
        <button type="button" className="mail-ws-btn" onClick={onClose}>
          {backLabel ?? c.back}
        </button>
        <div className="mail-ws-accounts" role="group" aria-label={c.title}>
          {accounts.map((acc) => {
            const active = !showWizard && acc.scope.accountId === selectedAccount?.scope.accountId;
            return (
              <button
                key={acc.scope.accountId}
                type="button"
                className="mail-ws-account-chip"
                aria-pressed={active}
                onClick={() => {
                  setShowWizard(false);
                  setSelectedAccountId(acc.scope.accountId);
                }}
              >
                <span>{acc.displayName || acc.address}</span>
              </button>
            );
          })}
        </div>
        <div className="mail-ws-actions">
          <button type="button" className="mail-ws-btn" onClick={() => void toggleSnippets()}>
            {c.snippetsBtn}
          </button>
          {selectedAccount &&
            selectedAccount.connection.mode === 'standard' &&
            selectedAccount.connection.imap.auth !== 'oauth' &&
            !showWizard && (
            <button
              type="button"
              className="mail-ws-btn"
              onClick={() => {
                if (showCreds) {
                  setCredSecret('');
                  setShowCreds(false);
                } else {
                  setShowCreds(true);
                }
                setNotice(null);
              }}
            >
              {c.updateCreds}
            </button>
          )}
          {selectedAccount &&
            selectedAccount.connection.mode === 'standard' &&
            selectedAccount.connection.imap.auth === 'oauth' &&
            !showWizard && (
              <button
                type="button"
                className="mail-ws-btn"
                disabled={busy}
                onClick={() => void reauthorize()}
              >
                {c.reauthorize}
              </button>
            )}
          {selectedAccount && selectedAccount.connection.mode !== 'web' && !showWizard && (
            <button type="button" className="mail-ws-btn" disabled={busy} onClick={() => void syncCurrent()}>
              {c.refresh}
            </button>
          )}
          <button
            type="button"
            className="mail-ws-btn primary"
            onClick={() => {
              const next = !showWizard;
              setShowWizard(next);
              if (!next) void loadAccounts();
            }}
          >
            {showWizard ? c.title : c.addAccount}
          </button>
        </div>
      </header>

      {error && (
        <div className="mail-ws-banner" role="alert">
          {error}
        </div>
      )}

      {notice && (
        <div className="mail-ws-subbar" role="status">
          <span>{notice}</span>
        </div>
      )}

      {showCreds &&
        selectedAccount &&
        selectedAccount.connection.mode === 'standard' &&
        selectedAccount.connection.imap.auth !== 'oauth' && (
        <div className="mail-ws-subbar" role="region" aria-label={c.updateCreds}>
          <label>
            {c.credLoginLabel}{' '}
            <input
              aria-label={c.credLoginLabel}
              value={credLogin}
              autoComplete="off"
              onChange={(e) => setCredLogin(e.target.value)}
            />
          </label>
          <label>
            {c.credKindLabel}{' '}
            <select
              aria-label={c.credKindLabel}
              value={credKind}
              onChange={(e) => setCredKind(e.target.value as 'password' | 'appPassword' | 'accessToken')}
            >
              <option value="appPassword">{c.credAppPassword}</option>
              <option value="password">{c.credPassword}</option>
              <option value="accessToken">{c.credAccessToken}</option>
            </select>
          </label>
          <label>
            {c.credSecretLabel}{' '}
            <input
              type="password"
              aria-label={c.credSecretLabel}
              value={credSecret}
              autoComplete="new-password"
              onChange={(e) => setCredSecret(e.target.value)}
            />
          </label>
          <div className="mail-ws-actions">
            <button
              type="button"
              className="mail-ws-btn primary"
              disabled={busy || !credSecret.trim()}
              onClick={() => void submitCredentials()}
            >
              {c.credSave}
            </button>
            <button type="button" className="mail-ws-btn" onClick={() => { setCredSecret(''); setCredLogin(''); setShowCreds(false); }}>
              {c.cancel}
            </button>
          </div>
        </div>
      )}

      {showSnippets && (
        <div className="mail-ws-subbar" role="region" aria-label={c.snippetsBtn}>
          {snippets.length === 0 ? (
            <span>{c.snippetsEmpty}</span>
          ) : (
            <div className="mail-ws-actions">
              {snippets.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className="mail-ws-btn"
                  onClick={() => void copySnippet(item.content)}
                >
                  {item.title}
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {showWizard ? (
        <section className="mail-ws-wizard">
          <MailAccountsPage
            bridge={bridge}
            workspaceId={workspaceId}
            ui={ui}
            onClose={() => {
              setShowWizard(false);
              void loadAccounts();
            }}
          />
        </section>
      ) : !selectedAccount ? (
        <section className="mail-ws-empty">
          <strong>{c.emptyTitle}</strong>
          <p>{c.emptyHint}</p>
          <button type="button" className="mail-ws-btn primary" onClick={() => setShowWizard(true)}>
            {c.addAccount}
          </button>
        </section>
      ) : selectedAccount.connection.mode === 'web' ? (
        <>
          <div className="mail-ws-subbar">
            <span>{c.webmailNotice}</span>
            <div className="mail-ws-actions">
              <button type="button" className="mail-ws-btn" onClick={reopenEmbedded}>
                {c.reopenEmbedded}
              </button>
              <button type="button" className="mail-ws-btn" onClick={() => void popOutWebmail()}>
                {c.detachWebmail}
              </button>
            </div>
          </div>
          <div className="mail-ws-webmail-placeholder">{c.webmailMounted}</div>
        </>
      ) : (
        <div className="mail-ws-body">
          <aside className="mail-ws-folders" aria-label={c.folders}>
            {folders.map((folder) => (
              <button
                key={folder.name}
                type="button"
                className="mail-ws-folder-item"
                disabled={!folder.selectable || busy}
                aria-pressed={selectedFolder === folder.name}
                onClick={() => {
                  bodyRev.current += 1;
                  setSelectedFolder(folder.name);
                  setSelectedMessage(null);
                  setBody(null);
                   void refreshStandardFolder(selectedAccount.scope.accountId, folder.name);
                }}
              >
                {folder.name}
              </button>
            ))}
          </aside>

          <section className="mail-ws-list" aria-label={c.messages}>
            {messages.length === 0 ? (
              <div className="mail-ws-empty">{busy ? c.loading : c.noMessages}</div>
            ) : (
              messages.map((msg) => {
                const key = `${msg.remoteId.folder}-${msg.remoteId.uidValidity}-${msg.remoteId.uid}`;
                const active = selectedMessage?.remoteId.uid === msg.remoteId.uid && selectedMessage?.remoteId.folder === msg.remoteId.folder;
                return (
                  <button
                    key={key}
                    type="button"
                    className="mail-ws-msg-item"
                    aria-pressed={active}
                    onClick={() => void openMessage(msg, false)}
                  >
                    <span className="mail-ws-msg-subject">{msg.subject || c.noSubject}</span>
                    <span className="mail-ws-msg-meta">
                      <span>{msg.sender || '—'}</span>
                      <span>{msg.flags.flagged ? '★' : ''}</span>
                    </span>
                  </button>
                );
              })
            )}
          </section>

          <article className="mail-ws-reader">
            {!selectedMessage ? (
              <div className="mail-ws-empty">{c.selectMessage}</div>
            ) : (
              <>
                <header className="mail-ws-reader-head">
                  <h3>{body?.subject || selectedMessage.subject || c.noSubject}</h3>
                  <div>{body?.sender || selectedMessage.sender || '—'}</div>
                  <div className="mail-ws-reader-tools">
                    <button
                      type="button"
                      className="mail-ws-btn"
                      onClick={() => setViewMode('plain')}
                    >
                      {c.plainView}
                    </button>
                    {body?.sanitizedHtml && (
                      <button
                        type="button"
                        className="mail-ws-btn"
                        onClick={() => setViewMode('html')}
                      >
                        {c.htmlView}
                      </button>
                    )}
                    {capabilities?.markRead && (
                      <button
                        type="button"
                        className="mail-ws-btn"
                        disabled={busy}
                        onClick={() =>
                          void runAction(
                            selectedMessage,
                            selectedMessage.flags.seen ? 'markUnread' : 'markRead',
                          )
                        }
                      >
                        {selectedMessage.flags.seen ? c.markUnread : c.markRead}
                      </button>
                    )}
                    {capabilities?.star && (
                      <button
                        type="button"
                        className="mail-ws-btn"
                        disabled={busy}
                        onClick={() =>
                          void runAction(
                            selectedMessage,
                            selectedMessage.flags.flagged ? 'unstar' : 'star',
                          )
                        }
                      >
                        {selectedMessage.flags.flagged ? c.unstar : c.star}
                      </button>
                    )}
                    {capabilities?.moveMessages && moveDestinations.length > 0 && (
                      <>
                        <select
                          aria-label={c.moveTo}
                          value={moveChoice}
                          onChange={(event) => setMoveTarget(event.target.value)}
                        >
                          {moveDestinations.map((folder) => (
                            <option key={folder.name} value={folder.name}>
                              {folder.name}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          className="mail-ws-btn"
                          disabled={busy || !moveChoice}
                          onClick={() =>
                            setConfirmAction({
                              message: selectedMessage,
                              action: 'moveMessages',
                              target: moveChoice,
                            })
                          }
                        >
                          {c.move}
                        </button>
                      </>
                    )}
                    {capabilities?.archiveMessages && archiveDestination && (
                      <button
                        type="button"
                        className="mail-ws-btn"
                        disabled={busy}
                        onClick={() =>
                          setConfirmAction({
                            message: selectedMessage,
                            action: 'archiveMessages',
                            target: archiveDestination,
                          })
                        }
                      >
                        {c.archive}
                      </button>
                    )}
                    {capabilities?.deleteMessages && (
                      <button
                        type="button"
                        className="mail-ws-btn"
                        disabled={busy}
                        onClick={() =>
                          setConfirmAction({ message: selectedMessage, action: 'deleteMessages' })
                        }
                      >
                        {c.deleteMsg}
                      </button>
                    )}
                  </div>
                </header>

                {confirmAction && (
                  <div
                    className="mail-ws-banner"
                    role="dialog"
                    onKeyDown={(event) => {
                      event.key === 'Escape' && !event.nativeEvent.isComposing && (event.preventDefault(), setConfirmAction(null));
                    }}
                    aria-label={
                      confirmAction.action === 'deleteMessages'
                        ? c.confirmDelete
                        : confirmAction.action === 'moveMessages'
                          ? c.confirmMove
                          : c.confirmArchive
                    }
                  >
                    <span>
                      {confirmAction.action === 'deleteMessages'
                        ? c.confirmDelete
                        : confirmAction.action === 'moveMessages'
                          ? c.confirmMove
                          : c.confirmArchive}
                    </span>{' '}
                    <button
                      type="button"
                      className="mail-ws-btn primary"
                      onClick={() =>
                        void runAction(
                          confirmAction.message,
                          confirmAction.action,
                          true,
                          confirmAction.target,
                        )
                      }
                    >
                      {confirmAction.action === 'deleteMessages'
                        ? c.deleteMsg
                        : confirmAction.action === 'moveMessages'
                          ? c.move
                          : c.archive}
                    </button>{' '}
                    <button
                      type="button"
                      className="mail-ws-btn"
                      autoFocus
                      onClick={() => setConfirmAction(null)}
                    >
                      {c.cancel}
                    </button>
                  </div>
                )}

                {body && body.blockedRemoteImages > 0 && !body.remoteImagesAllowed && (
                  <div className="mail-ws-banner">
                    <span>{c.blockedImages.replace('{count}', String(body.blockedRemoteImages))}</span>{' '}
                    <button
                      type="button"
                      className="mail-ws-btn"
                      disabled={busy}
                      onClick={() => void openMessage(selectedMessage, true)}
                    >
                      {c.loadRemoteImages}
                    </button>
                  </div>
                )}

                {body?.truncated && <div className="mail-ws-banner">{c.truncatedHint}</div>}

                {busy && !body ? (
                  <div className="mail-ws-empty">{c.loading}</div>
                ) : viewMode === 'html' && body?.sanitizedHtml ? (
                  <div
                    className="mail-ws-html"
                    dangerouslySetInnerHTML={{ __html: body.sanitizedHtml }}
                    onClick={handleHtmlClick}
                    onAuxClick={handleHtmlClick}
                  />
                ) : (
                  <pre className="mail-ws-plain">{body?.text || c.loading}</pre>
                )}
              </>
            )}
          </article>
        </div>
      )}
    </main>
  );
}
