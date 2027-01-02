import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import type { AppBridge } from './bridge';
import type { Snippet, SnippetAction, SnippetState, WorkspaceId } from './model';
import type { ResolvedUi } from './i18n';
import { ArrowLeftIcon, CheckIcon, CloseIcon, RefreshIcon, WorkspaceIcon } from './icons';
import './snippets.css';

const zhHans = {
  eyebrow: '本地话术',
  title: '常用话术',
  description: '本地保存常用回复，按空间隔离。复制后由你自行粘贴到对话中，不自动发送。',
  back: '返回当前平台',
  backClosing: '正在返回…',
  workspaceLabel: '当前空间',
  workspaceNote: '这里的话术只属于此空间，其他空间看不到。',
  searchLabel: '搜索话术',
  searchPlaceholder: '搜索标题或内容…',
  clearSearch: '清除搜索',
  new: '新增话术',
  loading: '正在读取话术…',
  loadFailed: '无法读取话术，未作更改。请重试或检查本地文件。',
  retry: '重新读取',
  emptyTitle: '这个空间还没有话术。',
  emptyHint: '新增一条常用回复，之后可以随时搜索和复制。',
  noResults: '没有匹配的话术。',
  noResultsHint: '试试其他关键词，或清除搜索。',
  copy: '复制',
  copied: '已复制',
  copyLabel: '复制话术「{title}」',
  edit: '编辑',
  editLabel: '编辑话术「{title}」',
  delete: '删除',
  deleteLabel: '删除话术「{title}」',
  copiedNotice: '已复制「{title}」。请自行粘贴到对话中。',
  copyFailed: '复制失败，未复制任何内容。请重试。',
  created: '已新增「{title}」。',
  updated: '已保存「{title}」。',
  deleted: '已删除「{title}」。',
  deleteFailed: '删除失败，话术仍保留。请重试。',
  newTitle: '新增话术',
  editTitle: '编辑话术',
  newDescription: '保存在当前空间，不会上传到云端。',
  editDescription: '修改只影响当前空间中的这条话术。',
  titleLabel: '标题',
  contentLabel: '内容',
  titlePlaceholder: '例如：报价回复、到货通知',
  contentPlaceholder: '输入要复制的回复内容…',
  titleCounter: '{count}/120',
  contentCounter: '{count}/20000',
  titleRequired: '请输入话术标题。',
  titleTooLong: '标题不能超过 120 个字符。',
  titleControl: '标题不能包含换行或控制字符。',
  contentRequired: '请输入话术内容。',
  contentTooLong: '内容不能超过 20000 个字符。',
  save: '保存',
  create: '创建',
  cancel: '取消',
  close: '关闭',
  saveFailed: '保存失败，未作更改。请重试。',
  limitReached: '话术数量已达上限（10000 条）。请删除不需要的话术后再新增。',
  saving: '正在保存…',
  deleteTitle: '删除这条话术？',
  deleteBody: '「{title}」将从当前空间「{workspace}」中删除，无法恢复。其他空间不受影响。',
  deleteConfirm: '确认删除',
  count: '共 {total} 条，当前显示 {visible} 条',
  hint: '只写入你点击复制的文字，不读取聊天页面，不监听系统剪贴板。复制后请自行粘贴到对话中。',
} as const;
type Key = keyof typeof zhHans;

const zhHant: Record<Key, string> = {
  eyebrow: '本機話術',
  title: '常用話術',
  description: '本機儲存常用回覆，依空間隔離。複製後由你自行貼到對話中，不會自動傳送。',
  back: '返回目前平台',
  backClosing: '正在返回…',
  workspaceLabel: '目前空間',
  workspaceNote: '這裡的話術只屬於此空間，其他空間看不到。',
  searchLabel: '搜尋話術',
  searchPlaceholder: '搜尋標題或內容…',
  clearSearch: '清除搜尋',
  new: '新增話術',
  loading: '正在讀取話術…',
  loadFailed: '無法讀取話術，未作變更。請重試或檢查本機檔案。',
  retry: '重新讀取',
  emptyTitle: '這個空間還沒有話術。',
  emptyHint: '新增一條常用回覆，之後可以隨時搜尋和複製。',
  noResults: '沒有符合的話術。',
  noResultsHint: '試試其他關鍵字，或清除搜尋。',
  copy: '複製',
  copied: '已複製',
  copyLabel: '複製話術「{title}」',
  edit: '編輯',
  editLabel: '編輯話術「{title}」',
  delete: '刪除',
  deleteLabel: '刪除話術「{title}」',
  copiedNotice: '已複製「{title}」。請自行貼到對話中。',
  copyFailed: '複製失敗，未複製任何內容。請重試。',
  created: '已新增「{title}」。',
  updated: '已儲存「{title}」。',
  deleted: '已刪除「{title}」。',
  deleteFailed: '刪除失敗，話術仍保留。請重試。',
  newTitle: '新增話術',
  editTitle: '編輯話術',
  newDescription: '儲存在目前空間，不會上傳到雲端。',
  editDescription: '修改只影響目前空間中的這條話術。',
  titleLabel: '標題',
  contentLabel: '內容',
  titlePlaceholder: '例如：報價回覆、到貨通知',
  contentPlaceholder: '輸入要複製的回覆內容…',
  titleCounter: '{count}/120',
  contentCounter: '{count}/20000',
  titleRequired: '請輸入話術標題。',
  titleTooLong: '標題不能超過 120 個字元。',
  titleControl: '標題不能包含換行或控制字元。',
  contentRequired: '請輸入話術內容。',
  contentTooLong: '內容不能超過 20000 個字元。',
  save: '儲存',
  create: '建立',
  cancel: '取消',
  close: '關閉',
  saveFailed: '儲存失敗，未作變更。請重試。',
  limitReached: '話術數量已達上限（10000 條）。請刪除不需要的話術後再新增。',
  saving: '正在儲存…',
  deleteTitle: '刪除這條話術？',
  deleteBody: '「{title}」將從目前空間「{workspace}」中刪除，無法復原。其他空間不受影響。',
  deleteConfirm: '確認刪除',
  count: '共 {total} 條，目前顯示 {visible} 條',
  hint: '只寫入你點擊複製的文字，不讀取聊天頁面，不監聽系統剪貼簿。複製後請自行貼到對話中。',
};

const en: Record<Key, string> = {
  eyebrow: 'Local snippets',
  title: 'Saved replies',
  description: 'Keep common replies locally, separated by workspace. Copying leaves pasting and sending to you.',
  back: 'Back to active platform',
  backClosing: 'Returning…',
  workspaceLabel: 'Current workspace',
  workspaceNote: 'These snippets belong only to this workspace and are hidden in other workspaces.',
  searchLabel: 'Search snippets',
  searchPlaceholder: 'Search titles or content…',
  clearSearch: 'Clear search',
  new: 'New snippet',
  loading: 'Loading snippets…',
  loadFailed: 'Could not load snippets. Nothing changed. Try again or check the local file.',
  retry: 'Reload',
  emptyTitle: 'No snippets in this workspace yet.',
  emptyHint: 'Add a saved reply to search and copy whenever you need it.',
  noResults: 'No matching snippets.',
  noResultsHint: 'Try another keyword or clear the search.',
  copy: 'Copy',
  copied: 'Copied',
  copyLabel: 'Copy snippet “{title}”',
  edit: 'Edit',
  editLabel: 'Edit snippet “{title}”',
  delete: 'Delete',
  deleteLabel: 'Delete snippet “{title}”',
  copiedNotice: 'Copied “{title}”. Paste it into the conversation yourself.',
  copyFailed: 'Could not copy. Nothing was copied. Try again.',
  created: 'Added “{title}”.',
  updated: 'Saved “{title}”.',
  deleted: 'Deleted “{title}”.',
  deleteFailed: 'Could not delete the snippet. It was kept. Try again.',
  newTitle: 'New snippet',
  editTitle: 'Edit snippet',
  newDescription: 'Stored in the current workspace. Nothing is uploaded.',
  editDescription: 'Changes only affect this snippet in the current workspace.',
  titleLabel: 'Title',
  contentLabel: 'Content',
  titlePlaceholder: 'For example: Quote reply, Arrival notice',
  contentPlaceholder: 'Write the reply text to copy…',
  titleCounter: '{count}/120',
  contentCounter: '{count}/20000',
  titleRequired: 'Enter a snippet title.',
  titleTooLong: 'The title cannot exceed 120 characters.',
  titleControl: 'The title cannot contain line breaks or control characters.',
  contentRequired: 'Enter snippet content.',
  contentTooLong: 'Content cannot exceed 20,000 characters.',
  save: 'Save',
  create: 'Create',
  cancel: 'Cancel',
  close: 'Close',
  saveFailed: 'Could not save. Nothing changed. Try again.',
  limitReached: 'You have reached the 10,000-snippet limit. Delete a snippet before adding another.',
  saving: 'Saving…',
  deleteTitle: 'Delete this snippet?',
  deleteBody: '“{title}” will be removed from the current workspace “{workspace}” and cannot be recovered. Other workspaces are unaffected.',
  deleteConfirm: 'Delete snippet',
  count: '{visible} shown of {total} snippets',
  hint: 'Only the text you copy is written to the clipboard. Chat pages are never read and the clipboard is never monitored. Paste the text into the conversation yourself.',
};

const messages: Record<ResolvedUi, Record<Key, string>> = { zhHans, zhHant, en };

function translate(ui: ResolvedUi, key: Key, vars: Record<string, string | number> = {}): string {
  return messages[ui][key].replace(/\{(\w+)\}/g, (match, name: string) =>
    name in vars ? String(vars[name]) : match,
  );
}

type Notice = { tone: 'idle' | 'success' | 'error'; key?: Key; vars?: Record<string, string | number> };
type Dialog = { kind: 'create' } | { kind: 'edit'; snippet: Snippet } | { kind: 'delete'; snippet: Snippet };

interface SnippetsPageProps {
  bridge: AppBridge;
  workspaceId: WorkspaceId;
  ui: ResolvedUi;
  closing: boolean;
  onBusyChange: (busy: boolean) => void;
  onClose: () => void;
}

function matchesSearch(title: string, content: string, needle: string) {
  return title.toLocaleLowerCase().includes(needle) || content.toLocaleLowerCase().includes(needle);
}

function validateEditor(title: string, content: string): Key | undefined {
  const trimmed = title.trim();
  if (!trimmed) return 'titleRequired';
  if ([...trimmed].length > 120) return 'titleTooLong';
  if (/\p{Cc}/u.test(trimmed)) return 'titleControl';
  if (!content.trim()) return 'contentRequired';
  if ([...content].length > 20_000) return 'contentTooLong';
  return undefined;
}

export function SnippetsPage({ bridge, workspaceId, ui, closing, onBusyChange, onClose }: SnippetsPageProps) {
  const tr = (key: Key, vars: Record<string, string | number> = {}) => translate(ui, key, vars);
  const [state, setState] = useState<SnippetState>();
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState(false);
  const [reloadRevision, setReloadRevision] = useState(0);
  const [busy, setBusy] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [notice, setNotice] = useState<Notice>({ tone: 'idle' });
  const [copiedId, setCopiedId] = useState<string>();
  const [dialog, setDialog] = useState<Dialog>();
  const dialogTriggerRef = useRef<HTMLElement | null>(null);
  const dialogWasOpenRef = useRef(false);

  useLayoutEffect(() => {
    const isOpen = Boolean(dialog);
    !isOpen && dialogWasOpenRef.current && dialogTriggerRef.current?.isConnected && dialogTriggerRef.current.focus();
    dialogWasOpenRef.current = isOpen;
  }, [dialog]);
  const [title, setTitle] = useState('');
  const [content, setContent] = useState('');
  const [fieldError, setFieldError] = useState<Key>();
  const [dialogError, setDialogError] = useState<Key>();

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setLoadError(false);
    setState(undefined);
    bridge
      .snippets(workspaceId, { kind: 'list' })
      .then((next) => {
        if (!alive) return;
        setState(next);
        setLoading(false);
      })
      .catch(() => {
        if (!alive) return;
        setLoading(false);
        setLoadError(true);
      });
    return () => {
      alive = false;
    };
  }, [bridge, workspaceId, reloadRevision]);

  useEffect(() => {
    setQuery('');
    setNotice({ tone: 'idle' });
    setCopiedId(undefined);
    setDialog(undefined);
    setFieldError(undefined);
    setDialogError(undefined);
  }, [workspaceId]);

  useLayoutEffect(() => {
    onBusyChange(busy || Boolean(dialog));
  }, [busy, dialog, onBusyChange]);

  useLayoutEffect(() => () => onBusyChange(false), [onBusyChange]);

  function closeDialog() {
    if (busy) return;
    setDialog(undefined);
    setFieldError(undefined);
    setDialogError(undefined);
  }

  useLayoutEffect(() => {
    if (!dialog) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.isComposing && !busy) {
        event.preventDefault();
        closeDialog();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [dialog, busy]);

  function openCreate() {
    if (busy || loading || loadError) return;
    dialogTriggerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setTitle('');
    setContent('');
    setFieldError(undefined);
    setDialogError(undefined);
    setDialog({ kind: 'create' });
  }

  function openEdit(snippet: Snippet) {
    if (busy) return;
    dialogTriggerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setTitle(snippet.title);
    setContent(snippet.content);
    setFieldError(undefined);
    setDialogError(undefined);
    setDialog({ kind: 'edit', snippet });
  }

  function openDelete(snippet: Snippet) {
    if (busy) return;
    dialogTriggerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setFieldError(undefined);
    setDialogError(undefined);
    setDialog({ kind: 'delete', snippet });
  }

  async function submitEditor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!dialog || dialog.kind === 'delete' || busy) return;
    const invalid = validateEditor(title, content);
    if (invalid) {
      setFieldError(invalid);
      return;
    }
    setFieldError(undefined);
    setDialogError(undefined);
    const currentDialog = dialog;
    const normalizedTitle = title.trim();
    const action: SnippetAction =
      currentDialog.kind === 'create'
        ? { kind: 'create', title: normalizedTitle, content }
        : { kind: 'update', id: currentDialog.snippet.id, title: normalizedTitle, content };
    setBusy(true);
    try {
      const next = await bridge.snippets(workspaceId, action);
      if (!matchesSearch(normalizedTitle, content, query.trim().toLocaleLowerCase())) setQuery('');
      setState(next);
      setDialog(undefined);
      setCopiedId(undefined);
      setNotice({
        tone: 'success',
        key: currentDialog.kind === 'create' ? 'created' : 'updated',
        vars: { title: normalizedTitle },
      });
    } catch (error) {
      setDialogError(error === 'snippet_limit' ? 'limitReached' : 'saveFailed');
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!dialog || dialog.kind !== 'delete' || busy) return;
    const currentDialog = dialog;
    setDialogError(undefined);
    setBusy(true);
    try {
      const next = await bridge.snippets(workspaceId, { kind: 'delete', id: currentDialog.snippet.id });
      setState(next);
      setDialog(undefined);
      if (copiedId === currentDialog.snippet.id) setCopiedId(undefined);
      setNotice({ tone: 'success', key: 'deleted', vars: { title: currentDialog.snippet.title } });
    } catch {
      setDialogError('deleteFailed');
    } finally {
      setBusy(false);
    }
  }

  async function copySnippet(snippet: Snippet) {
    if (busy) return;
    setBusy(true);
    setNotice({ tone: 'idle' });
    setCopiedId(undefined);
    try {
      await bridge.copyText(snippet.content);
      setCopiedId(snippet.id);
      setNotice({ tone: 'success', key: 'copiedNotice', vars: { title: snippet.title } });
    } catch {
      setNotice({ tone: 'error', key: 'copyFailed' });
    } finally {
      setBusy(false);
    }
  }

  const snippets = state?.snippets ?? [];
  const filtered = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    if (!needle) return snippets;
    return snippets.filter(({ title, content }) => matchesSearch(title, content, needle));
  }, [snippets, query]);

  const workspaceName = state?.workspaceName ?? '…';

  return (
    <main className="settings-page snippets-page" aria-labelledby="snippets-title">
      <div className="settings-container">
        <header className="settings-header">
          <div className="settings-heading">
            <span className="settings-eyebrow">{tr('eyebrow')}</span>
            <h1 id="snippets-title">{tr('title')}</h1>
            <p>{tr('description')}</p>
          </div>
          <button
            type="button"
            className="settings-back"
            onClick={onClose}
            disabled={busy || closing || Boolean(dialog)}
          >
            <ArrowLeftIcon />
            {closing ? tr('backClosing') : tr('back')}
          </button>
        </header>

        <div className="snippets-context" aria-label={tr('workspaceLabel')}>
          <span className="snippets-context-icon" aria-hidden="true">
            <WorkspaceIcon size={19} />
          </span>
          <div className="snippets-context-copy">
            <span className="snippets-context-label">{tr('workspaceLabel')}</span>
            <strong className="snippets-workspace-name" data-snippets-workspace>
              {workspaceName}
            </strong>
            <span className="snippets-context-note">{tr('workspaceNote')}</span>
          </div>
        </div>

        <section className="settings-card snippets-card" aria-labelledby="snippet-list-heading">
          <div className="snippets-toolbar">
            <div className="snippets-search" role="search">
              <label className="sr-only" htmlFor="snippet-search">
                {tr('searchLabel')}
              </label>
              <input
                ref={searchRef}
                id="snippet-search"
                data-snippets="search"
                type="search"
                value={query}
                placeholder={tr('searchPlaceholder')}
                aria-label={tr('searchLabel')}
                disabled={loading || loadError || busy || closing}
                onChange={(event) => setQuery(event.target.value)}
                onKeyDown={(event) => {
                  event.key === 'Escape' && !event.nativeEvent.isComposing && query && !dialog && (event.preventDefault(), setQuery(''));
                }}
              />
              {query && (
                <button
                  type="button"
                  className="snippets-clear"
                  data-snippets="clear"
                  aria-label={tr('clearSearch')}
                  disabled={busy || closing}
                  onClick={() => { setQuery(''); searchRef.current?.focus(); }}
                >
                  <CloseIcon size={14} />
                </button>
              )}
            </div>
            <button
              type="button"
              className="dialog-button primary snippets-new"
              data-snippets="new"
              disabled={busy || loading || loadError || closing}
              onClick={openCreate}
            >
              <span aria-hidden="true">＋</span>
              {tr('new')}
            </button>
          </div>

          <div className="snippets-meta-row">
            <h2 id="snippet-list-heading" className="sr-only">
              {tr('title')}
            </h2>
            {state && (
              <span className="snippets-count">
                {tr('count', { total: snippets.length, visible: filtered.length })}
              </span>
            )}
          </div>

          {notice.key && notice.tone !== 'idle' && (
            <div
              className={`snippets-feedback tone-${notice.tone}`}
              role={notice.tone === 'error' ? 'alert' : 'status'}
              aria-live={notice.tone === 'error' ? 'assertive' : 'polite'}
            >
              {notice.tone === 'success' && <CheckIcon size={14} />}
              <span>{tr(notice.key, notice.vars)}</span>
            </div>
          )}

          {loading ? (
            <div className="snippets-state" role="status">
              <span className="spinner" aria-hidden="true" />
              <p>{tr('loading')}</p>
            </div>
          ) : loadError ? (
            <div className="snippets-state" role="alert">
              <p>{tr('loadFailed')}</p>
              <button
                type="button"
                className="settings-retry"
                onClick={() => setReloadRevision((value) => value + 1)}
              >
                <RefreshIcon size={14} />
                {tr('retry')}
              </button>
            </div>
          ) : !state || snippets.length === 0 ? (
            <div className="snippets-empty">
              <h3>{tr('emptyTitle')}</h3>
              <p>{tr('emptyHint')}</p>
              <button type="button" className="dialog-button primary" disabled={busy || closing} onClick={openCreate}>
                {tr('new')}
              </button>
            </div>
          ) : filtered.length === 0 ? (
            <div className="snippets-empty">
              <h3>{tr('noResults')}</h3>
              <p>{tr('noResultsHint')}</p>
              <button type="button" className="dialog-button secondary" disabled={busy || closing} onClick={() => setQuery('')}>
                {tr('clearSearch')}
              </button>
            </div>
          ) : (
            <ul className="snippets-list">
              {filtered.map((snippet) => (
                <li className="snippet-item" key={snippet.id} data-snippet-id={snippet.id}>
                  <div className="snippet-head">
                    <h3 className="snippet-title">{snippet.title}</h3>
                    <div className="snippet-actions">
                      <button
                        type="button"
                        className={`dialog-button snippet-copy-button${copiedId === snippet.id ? ' is-copied' : ''}`}
                        data-snippets="copy"
                        aria-label={tr('copyLabel', { title: snippet.title })}
                        disabled={busy || closing}
                        onClick={() => void copySnippet(snippet)}
                      >
                        {copiedId === snippet.id && <CheckIcon size={13} />}
                        <span>{copiedId === snippet.id ? tr('copied') : tr('copy')}</span>
                      </button>
                      <button
                        type="button"
                        className="snippet-action"
                        data-snippets="edit"
                        aria-label={tr('editLabel', { title: snippet.title })}
                        disabled={busy || closing}
                        onClick={() => openEdit(snippet)}
                      >
                        {tr('edit')}
                      </button>
                      <button
                        type="button"
                        className="snippet-action snippet-delete-trigger"
                        data-snippets="delete"
                        aria-label={tr('deleteLabel', { title: snippet.title })}
                        disabled={busy || closing}
                        onClick={() => openDelete(snippet)}
                      >
                        {tr('delete')}
                      </button>
                    </div>
                  </div>
                  <p className="snippet-content">{snippet.content}</p>
                </li>
              ))}
            </ul>
          )}
        </section>

        <footer className="settings-footer">
          <div className="settings-status snippets-status">
            {busy && <span className="spinner" aria-hidden="true" />}
            <span>{busy ? tr('saving') : tr('hint')}</span>
          </div>
        </footer>
      </div>

      {dialog && dialog.kind !== 'delete' && (
        <div
          className="dialog-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget && !busy) closeDialog();
          }}
        >
          <form
            className="confirm-dialog snippet-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="snippet-dialog-title"
            data-snippets-dialog="editor"
            onSubmit={submitEditor}
          >
            <div className="dialog-heading">
              <div>
                <span className="settings-eyebrow">{tr('eyebrow')}</span>
                <h2 id="snippet-dialog-title">
                  {dialog.kind === 'create' ? tr('newTitle') : tr('editTitle')}
                </h2>
              </div>
              <button
                type="button"
                className="dialog-close"
                aria-label={tr('close')}
                disabled={busy}
                onClick={closeDialog}
              >
                <CloseIcon />
              </button>
            </div>
            <p className="dialog-body">
              {dialog.kind === 'create' ? tr('newDescription') : tr('editDescription')}
            </p>

            <div className="snippet-field">
              <label htmlFor="snippet-title">{tr('titleLabel')}</label>
              <div className="snippet-input-row">
                <input
                  id="snippet-title"
                  className="snippet-input"
                  type="text"
                  value={title}
                  placeholder={tr('titlePlaceholder')}
                  autoFocus
                  autoComplete="off"
                  spellCheck={false}
                  maxLength={256}
                  disabled={busy}
                  aria-invalid={fieldError === 'titleRequired' || fieldError === 'titleTooLong' || fieldError === 'titleControl' || Boolean(dialogError)}
                  aria-describedby={fieldError === 'titleRequired' || fieldError === 'titleTooLong' || fieldError === 'titleControl' ? 'snippet-title-error' : undefined}
                  onChange={(event) => {
                    setTitle(event.target.value);
                    setFieldError(undefined);
                    setDialogError(undefined);
                  }}
                />
                <span className="snippet-counter">{tr('titleCounter', { count: [...title.trim()].length })}</span>
              </div>
              {fieldError && (fieldError === 'titleRequired' || fieldError === 'titleTooLong' || fieldError === 'titleControl') && (
                <p id="snippet-title-error" className="field-error" role="alert">
                  {tr(fieldError)}
                </p>
              )}
            </div>

            <div className="snippet-field">
              <label htmlFor="snippet-content">{tr('contentLabel')}</label>
              <div className="snippet-textarea-row">
                <textarea
                  id="snippet-content"
                  className="snippet-textarea"
                  value={content}
                  placeholder={tr('contentPlaceholder')}
                  rows={8}
                  disabled={busy}
                  aria-invalid={fieldError === 'contentRequired' || fieldError === 'contentTooLong' || Boolean(dialogError)}
                  aria-describedby={fieldError === 'contentRequired' || fieldError === 'contentTooLong' ? 'snippet-content-error' : undefined}
                  onChange={(event) => {
                    setContent(event.target.value);
                    setFieldError(undefined);
                    setDialogError(undefined);
                  }}
                />
                <span className="snippet-counter snippet-content-counter">{tr('contentCounter', { count: [...content].length })}</span>
              </div>
              {fieldError && (fieldError === 'contentRequired' || fieldError === 'contentTooLong') && (
                <p id="snippet-content-error" className="field-error" role="alert">
                  {tr(fieldError)}
                </p>
              )}
            </div>

            {dialogError && (
              <p className="dialog-alert" role="alert">
                {tr(dialogError)}
              </p>
            )}
            <div className="dialog-actions">
              <button type="button" className="dialog-button quiet" disabled={busy} onClick={closeDialog}>
                {tr('cancel')}
              </button>
              <button type="submit" className="dialog-button primary" disabled={busy}>
                {busy && <span className="spinner" aria-hidden="true" />}
                {tr(dialog.kind === 'create' ? 'create' : 'save')}
              </button>
            </div>
          </form>
        </div>
      )}

      {dialog?.kind === 'delete' && (
        <div
          className="dialog-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget && !busy) closeDialog();
          }}
        >
          <form
            className="confirm-dialog snippet-delete-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="snippet-delete-title"
            aria-describedby="snippet-delete-description"
            data-snippets-dialog="delete"
            onSubmit={confirmDelete}
          >
            <div className="dialog-heading">
              <div>
                <span className="settings-eyebrow">{tr('eyebrow')}</span>
                <h2 id="snippet-delete-title">{tr('deleteTitle')}</h2>
              </div>
              <button type="button" className="dialog-close" aria-label={tr('close')} disabled={busy} onClick={closeDialog}>
                <CloseIcon />
              </button>
            </div>
            <p className="dialog-body" id="snippet-delete-description">
              {tr('deleteBody', { title: dialog.snippet.title, workspace: workspaceName })}
            </p>
            {dialogError && (
              <p className="dialog-alert" role="alert">
                {tr(dialogError)}
              </p>
            )}
            <div className="dialog-actions">
              <button type="button" className="dialog-button secondary" disabled={busy} autoFocus onClick={closeDialog}>
                {tr('cancel')}
              </button>
              <button type="submit" className="dialog-button danger" disabled={busy}>
                {busy && <span className="spinner" aria-hidden="true" />}
                {tr('deleteConfirm')}
              </button>
            </div>
          </form>
        </div>
      )}
    </main>
  );
}
