import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import type {
  Workspace,
  WorkspaceAction,
  WorkspaceId,
  WorkspaceIndex,
  WorkspaceState,
} from './model';
import { SITE_NAMES } from './model';
import type { MessageKey, Notice, Translate } from './i18n';
import {
  ArrowLeftIcon,
  CheckIcon,
  CloseIcon,
  RefreshIcon,
  WorkspaceIcon,
} from './icons';

export interface WorkspacePageProps {
  t: Translate;
  index?: WorkspaceIndex;
  loading: boolean;
  busy: boolean;
  closing: boolean;
  loadFailed: boolean;
  notice: Notice;
  onAction: (action: WorkspaceAction) => Promise<WorkspaceState>;
  onNotice: (notice: Notice) => void;
  onModalChange: (open: boolean) => void;
  onClose: () => void;
  onRetryLoad: () => void;
}

type Dialog =
  | { kind: 'create' }
  | { kind: 'rename'; id: WorkspaceId; original: string }
  | { kind: 'switch'; id: WorkspaceId; name: string; created: boolean };

function validateName(value: string): MessageKey | undefined {
  if (!value.trim()) return 'workspace.nameRequired';
  if ([...value].length > 64) return 'workspace.nameTooLong';
  if (/\p{Cc}/u.test(value)) return 'workspace.nameInvalid';
  return undefined;
}

export function WorkspacePage({
  t,
  index,
  loading,
  busy,
  closing,
  loadFailed,
  notice,
  onAction,
  onNotice,
  onModalChange,
  onClose,
  onRetryLoad,
}: WorkspacePageProps) {
  const [dialog, setDialog] = useState<Dialog>();
  const dialogTriggerRef = useRef<HTMLElement | null>(null);
  const dialogWasOpenRef = useRef(false);

  useLayoutEffect(() => {
    const isOpen = Boolean(dialog);
    !isOpen && dialogWasOpenRef.current && dialogTriggerRef.current?.isConnected && dialogTriggerRef.current.focus();
    dialogWasOpenRef.current = isOpen;
  }, [dialog]);
  const [name, setName] = useState('');
  const [fieldError, setFieldError] = useState<MessageKey>();
  const [actionError, setActionError] = useState<MessageKey>();

  useEffect(
    () => () => {
      onModalChange(false);
    },
    [onModalChange],
  );

  function updateDialog(next: Dialog | undefined) {
    !dialog && next && (dialogTriggerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null);
    setDialog(next);
    onModalChange(Boolean(next));
  }

  useLayoutEffect(() => {
    if (!dialog) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.isComposing && !busy) {
        event.preventDefault();
        cancelDialog();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [dialog, busy]);

  const controlsDisabled = loading || busy || closing || loadFailed || Boolean(dialog);
  const statusTone = busy ? 'idle' : notice.tone;
  const statusText = busy
    ? t('settings.saving')
    : notice.key
      ? t(notice.key, notice.vars)
      : t('workspace.statusIdle');

  function openCreate() {
    setName('');
    setFieldError(undefined);
    setActionError(undefined);
    updateDialog({ kind: 'create' });
  }

  function openRename(space: Workspace) {
    setName(space.name);
    setFieldError(undefined);
    setActionError(undefined);
    updateDialog({ kind: 'rename', id: space.id, original: space.name });
  }

  function requestSwitch(space: Pick<Workspace, 'id' | 'name'>, created = false) {
    setActionError(undefined);
    setFieldError(undefined);
    onNotice({ tone: 'idle' });
    updateDialog({ kind: 'switch', id: space.id, name: space.name, created });
  }

  function cancelDialog() {
    if (busy) return;
    const cancelled = dialog;
    updateDialog(undefined);
    setName('');
    setFieldError(undefined);
    setActionError(undefined);
    if (cancelled?.kind === 'switch' && cancelled.created) {
      onNotice({
        tone: 'success',
        key: 'workspace.createdNotSwitched',
        vars: { name: cancelled.name },
      });
    }
  }

  async function submitName(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!dialog || busy || dialog.kind === 'switch' || !index) return;
    const invalid = validateName(name);
    if (invalid) {
      setFieldError(invalid);
      return;
    }
    setFieldError(undefined);
    setActionError(undefined);
    const trimmed = name.trim();
    const currentDialog = dialog;
    if (currentDialog.kind === 'create') {
      const known = new Set(index.spaces.map((space) => space.id));
      try {
        const result = await onAction({ kind: 'create', name: trimmed });
        const created = result.index.spaces.find((space) => !known.has(space.id));
        if (!created) {
          setActionError('workspace.createFailed');
          return;
        }
        onNotice({
          tone: 'success',
          key: 'workspace.createdNotSwitched',
          vars: { name: created.name },
        });
        setActionError(undefined);
        updateDialog({ kind: 'switch', id: created.id, name: created.name, created: true });
      } catch {
        setActionError('workspace.createFailed');
      }
      return;
    }
    try {
      await onAction({ kind: 'rename', id: currentDialog.id, name: trimmed });
      updateDialog(undefined);
      setName('');
      setActionError(undefined);
      onNotice({ tone: 'success', key: 'workspace.renamed', vars: { name: trimmed } });
    } catch {
      setActionError('workspace.renameFailed');
    }
  }

  async function confirmSwitch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!dialog || dialog.kind !== 'switch' || busy || !index) return;
    const currentDialog = dialog;
    setActionError(undefined);
    try {
      await onAction({
        kind: 'switch',
        id: currentDialog.id,
        from: index.active,
        confirmed: true,
      });
      updateDialog(undefined);
      setName('');
      onNotice({
        tone: 'success',
        key: currentDialog.created ? 'workspace.createdSwitched' : 'workspace.switched',
        vars: { name: currentDialog.name },
      });
    } catch {
      setActionError('workspace.switchFailed');
    }
  }

  async function archive(space: Workspace) {
    if (busy || space.id === 'default' || (index && space.id === index.active)) return;
    onNotice({ tone: 'idle' });
    try {
      await onAction({ kind: 'archive', id: space.id });
      onNotice({ tone: 'success', key: 'workspace.archived', vars: { name: space.name } });
    } catch {
      onNotice({ tone: 'error', key: 'workspace.archiveFailed' });
    }
  }

  async function restore(space: Workspace) {
    if (busy) return;
    onNotice({ tone: 'idle' });
    try {
      await onAction({ kind: 'restore', id: space.id });
      onNotice({ tone: 'success', key: 'workspace.restored', vars: { name: space.name } });
    } catch {
      onNotice({ tone: 'error', key: 'workspace.restoreFailed' });
    }
  }

  const current = index?.spaces.find((space) => space.id === index.active);
  const others = index?.spaces.filter((space) => !space.archived && space.id !== index.active) ?? [];
  const archived = index?.spaces.filter((space) => space.archived) ?? [];

  return (
    <main className="settings-page workspace-page" aria-labelledby="workspace-title">
      <div className="settings-container">
        <header className="settings-header">
          <div className="settings-heading">
            <span className="settings-eyebrow">{t('workspace.eyebrow')}</span>
            <h1 id="workspace-title">{t('workspace.title')}</h1>
            <p>{t('workspace.description')}</p>
          </div>
          <button
            type="button"
            className="settings-back"
            onClick={onClose}
            disabled={busy || closing || Boolean(dialog)}
          >
            <ArrowLeftIcon />
            {closing ? t('workspace.backClosing') : t('workspace.back')}
          </button>
        </header>

        {loading ? (
          <section className="settings-card workspace-state-card" role="status" aria-live="polite">
            <span className="spinner" aria-hidden="true" />
            <p>{t('workspace.loading')}</p>
          </section>
        ) : loadFailed || !index || !current ? (
          <section className="settings-card workspace-state-card" role="alert">
            <p>{t('workspace.loadFailed')}</p>
            <button type="button" className="settings-retry" onClick={onRetryLoad}>
              <RefreshIcon size={14} />
              {t('workspace.retry')}
            </button>
          </section>
        ) : (
          <>
            <section className="settings-card workspace-current-card" aria-labelledby="current-workspace-heading">
              <div className="settings-card-head workspace-section-head">
                <div>
                  <h2 id="current-workspace-heading">{t('workspace.currentHeading')}</h2>
                </div>
                <button
                  type="button"
                  className="dialog-button primary workspace-new-button"
                  disabled={controlsDisabled}
                  onClick={openCreate}
                >
                  <span aria-hidden="true">＋</span>
                  {t('workspace.new')}
                </button>
              </div>
              <div className="workspace-current">
                <span className="workspace-avatar" aria-hidden="true">
                  <WorkspaceIcon size={23} />
                </span>
                <div className="workspace-current-copy">
                  <div className="workspace-chip-row">
                    <span className="current-chip">{t('workspace.activeChip')}</span>
                    {current.id === 'default' && <span className="neutral-chip">{t('workspace.defaultChip')}</span>}
                  </div>
                  <h3 className="workspace-current-name">{current.name}</h3>
                  <p className="workspace-meta">
                    {t('workspace.lastSite', { site: SITE_NAMES[current.lastSite] })}
                  </p>
                </div>
                <div className="workspace-row-actions">
                  <button
                    type="button"
                    className="row-button"
                    aria-label={t('workspace.renameNamed', { name: current.name })}
                    disabled={controlsDisabled}
                    onClick={() => openRename(current)}
                  >
                    {t('workspace.rename')}
                  </button>
                  <button
                    type="button"
                    className="row-button"
                    aria-label={t('workspace.archiveNamed', { name: current.name })}
                    title={current.id === 'default' ? t('workspace.defaultNote') : t('workspace.activeNote')}
                    disabled
                  >
                    {t('workspace.archive')}
                  </button>
                </div>
              </div>
              <p className="workspace-note">
                {current.id === 'default' ? t('workspace.defaultNote') : t('workspace.activeNote')}
              </p>
            </section>

            <section className="settings-card workspace-list-card" aria-labelledby="other-workspaces-heading">
              <div className="settings-card-head">
                <div>
                  <h2 id="other-workspaces-heading">{t('workspace.otherHeading')}</h2>
                </div>
              </div>
              {others.length === 0 ? (
                <p className="workspace-empty">{t('workspace.noOthers')}</p>
              ) : (
                <ul className="workspace-list">
                  {others.map((space) => (
                    <li className="workspace-row" key={space.id}>
                      <div className="workspace-row-main">
                        <span className="workspace-avatar small" aria-hidden="true">
                          <WorkspaceIcon size={18} />
                        </span>
                        <div className="workspace-row-copy">
                          <strong className="workspace-row-name">{space.name}</strong>
                          <span className="workspace-meta">
                            {t('workspace.lastSite', { site: SITE_NAMES[space.lastSite] })}
                            {space.id === 'default' && ` · ${t('workspace.defaultChip')}`}
                          </span>
                        </div>
                      </div>
                      <div className="workspace-row-actions">
                        <button
                          type="button"
                          className="row-button primary-row"
                          aria-label={t('workspace.switchTo', { name: space.name })}
                          disabled={controlsDisabled}
                          onClick={() => requestSwitch(space)}
                        >
                          {t('workspace.switch')}
                        </button>
                        <button
                          type="button"
                          className="row-button"
                          aria-label={t('workspace.renameNamed', { name: space.name })}
                          disabled={controlsDisabled}
                          onClick={() => openRename(space)}
                        >
                          {t('workspace.rename')}
                        </button>
                        <button
                          type="button"
                          className="row-button"
                          aria-label={t('workspace.archiveNamed', { name: space.name })}
                          title={space.id === 'default' ? t('workspace.defaultNote') : undefined}
                          disabled={controlsDisabled || space.id === 'default'}
                          onClick={() => void archive(space)}
                        >
                          {t('workspace.archive')}
                        </button>
                      </div>
                      {space.id === 'default' && <p className="workspace-row-note">{t('workspace.defaultNote')}</p>}
                    </li>
                  ))}
                </ul>
              )}
            </section>

            <section className="settings-card workspace-list-card archived-card" aria-labelledby="archived-workspaces-heading">
              <div className="settings-card-head">
                <div>
                  <h2 id="archived-workspaces-heading">{t('workspace.archivedHeading')}</h2>
                  <p>{t('workspace.archivedNote')}</p>
                </div>
              </div>
              {archived.length === 0 ? (
                <p className="workspace-empty">{t('workspace.emptyArchived')}</p>
              ) : (
                <ul className="workspace-list">
                  {archived.map((space) => (
                    <li className="workspace-row" key={space.id}>
                      <div className="workspace-row-main">
                        <span className="workspace-avatar small" aria-hidden="true">
                          <WorkspaceIcon size={18} />
                        </span>
                        <div className="workspace-row-copy">
                          <strong className="workspace-row-name">{space.name}</strong>
                          <span className="workspace-chip-row">
                            <span className="neutral-chip">{t('workspace.archivedChip')}</span>
                            <span className="workspace-meta">
                              {t('workspace.lastSite', { site: SITE_NAMES[space.lastSite] })}
                            </span>
                          </span>
                        </div>
                      </div>
                      <div className="workspace-row-actions">
                        <button
                          type="button"
                          className="row-button primary-row"
                          aria-label={t('workspace.restoreNamed', { name: space.name })}
                          disabled={controlsDisabled}
                          onClick={() => void restore(space)}
                        >
                          {t('workspace.restore')}
                        </button>
                        <button
                          type="button"
                          className="row-button"
                          aria-label={t('workspace.renameNamed', { name: space.name })}
                          disabled={controlsDisabled}
                          onClick={() => openRename(space)}
                        >
                          {t('workspace.rename')}
                        </button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </>
        )}

        <footer className="settings-footer">
          <div
            className={`settings-status tone-${statusTone}`}
            role={statusTone === 'error' ? 'alert' : 'status'}
            aria-live={statusTone === 'error' ? 'assertive' : 'polite'}
            aria-atomic="true"
          >
            {statusTone === 'success' && <CheckIcon size={15} />}
            {busy && <span className="spinner" aria-hidden="true" />}
            <span>{statusText}</span>
          </div>
          {loadFailed && (
            <button type="button" className="settings-retry" onClick={onRetryLoad}>
              <RefreshIcon size={14} />
              {t('workspace.retry')}
            </button>
          )}
        </footer>
      </div>

      {dialog && (
        <div
          className="dialog-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget && !busy) cancelDialog();
          }}
        >
          <form
            className="confirm-dialog workspace-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="workspace-dialog-title"
            aria-describedby={dialog.kind === 'switch' ? 'workspace-switch-description' : undefined}
            onSubmit={dialog.kind === 'switch' ? confirmSwitch : submitName}
          >
            <div className="dialog-heading">
              <div>
                <span className="settings-eyebrow">{t('workspace.title')}</span>
                <h2 id="workspace-dialog-title">
                  {dialog.kind === 'create'
                    ? t('workspace.newTitle')
                    : dialog.kind === 'rename'
                      ? t('workspace.renameTitle')
                      : t('workspace.switchTitle', { name: dialog.name })}
                </h2>
              </div>
              <button
                type="button"
                className="dialog-close"
                aria-label={t('common.close')}
                disabled={busy}
                onClick={cancelDialog}
              >
                <CloseIcon />
              </button>
            </div>

            {dialog.kind === 'switch' ? (
              <>
                <p className="dialog-body" id="workspace-switch-description">{t('workspace.switchWarning')}</p>
                {actionError && (
                  <p className="dialog-alert" role="alert">
                    {t(actionError)}
                  </p>
                )}
                <div className="dialog-actions">
                  <button
                    type="button"
                    className="dialog-button secondary"
                    disabled={busy}
                    autoFocus
                    onClick={cancelDialog}
                  >
                    {t('common.cancel')}
                  </button>
                  <button
                    type="submit"
                    className="dialog-button primary"
                    disabled={busy}
                  >
                    {busy && <span className="spinner" aria-hidden="true" />}
                    {t('workspace.switchConfirm')}
                  </button>
                </div>
              </>
            ) : (
              <>
                <p className="dialog-body">
                  {dialog.kind === 'create'
                    ? t('workspace.newDescription')
                    : t('workspace.renameDescription')}
                </p>
                <label className="field-label" htmlFor="workspace-name">
                  {t('workspace.nameLabel')}
                </label>
                <div className="field-input-row">
                  <input
                    id="workspace-name"
                    className="field-input"
                    type="text"
                    value={name}
                    placeholder={t('workspace.namePlaceholder')}
                    autoFocus
                    autoComplete="off"
                    spellCheck={false}
                    maxLength={256}
                    disabled={busy}
                    aria-invalid={Boolean(fieldError || actionError)}
                    aria-describedby={fieldError ? 'workspace-name-error' : undefined}
                    onChange={(event) => {
                      setName(event.target.value);
                      setFieldError(undefined);
                      setActionError(undefined);
                    }}
                  />
                  <span className="field-counter" aria-hidden="true">
                    {t('workspace.nameCounter', { count: [...name].length })}
                  </span>
                </div>
                {fieldError && (
                  <p id="workspace-name-error" className="field-error" role="alert">
                    {t(fieldError)}
                  </p>
                )}
                {actionError && (
                  <p className="dialog-alert" role="alert">
                    {t(actionError)}
                  </p>
                )}
                <div className="dialog-actions">
                  <button
                    type="button"
                    className="dialog-button quiet"
                    disabled={busy}
                    onClick={cancelDialog}
                  >
                    {t('common.cancel')}
                  </button>
                  <button
                    type="submit"
                    className="dialog-button primary"
                    disabled={busy}
                  >
                    {busy && <span className="spinner" aria-hidden="true" />}
                    {t(dialog.kind === 'create' ? 'workspace.createAction' : 'workspace.saveName')}
                  </button>
                </div>
              </>
            )}
          </form>
        </div>
      )}
    </main>
  );
}
