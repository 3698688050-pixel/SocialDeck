import { useLayoutEffect, useRef } from 'react';
import { version as APP_VERSION } from '../package.json';
import { MemorySettings, type MemoryAction } from './MemorySettings';
import { NotificationSettings } from './NotificationSettings';
import { SoundSettings } from './SoundSettings';
import type { AppBridge } from './bridge';
import type { WorkspaceState } from './model';
import type { Languages, SiteId, Theme, UiLanguage, WebLanguage, Workspace } from './model';
import { SITE_NAMES, SITE_ORDER } from './model';
import type { MessageKey, Notice, ResolvedUi, Translate } from './i18n';
import { LANGUAGE_NAMES, webLanguageLabel } from './i18n';
import {
  ArrowLeftIcon,
  CheckIcon,
  CloseIcon,
  RefreshIcon,
  SiteIcon,
} from './icons';

export type SettingsNotice = Notice;

export type LanguagePromptMode = 'confirmWeb' | 'uiApplied';
export type PromptChoice = 'reloadNow' | 'nextStart' | 'cancel';

export interface LanguagePrompt {
  mode: LanguagePromptMode;
  affected: SiteId[];
}

export interface SettingsPageProps {
  bridge: AppBridge;
  onOpenSite: (site: SiteId) => void;
  onOpenNotifications?: () => void;
  t: Translate;
  ui: ResolvedUi;
  theme: Theme;
  activeSite: SiteId | null;
  languages: Languages;
  workspace?: Workspace;
  pendingSites: SiteId[];
  prompt?: LanguagePrompt;
  loading: boolean;
  saving: boolean;
  closing: boolean;
  loadFailed: boolean;
  notice: Notice;
  onSelectTheme: (theme: Theme) => void;
  onMemoryAction: (action: MemoryAction) => Promise<WorkspaceState>;
  onSelectUiLanguage: (language: UiLanguage) => void;
  onSelectWebLanguage: (language: WebLanguage) => void;
  onSelectSiteLanguage: (site: SiteId, language: WebLanguage | null) => void;
  onResolvePrompt: (choice: PromptChoice) => void;
  onDismissPrompt: () => void;
  onClose: () => void;
  onRetryLoad: () => void;
}

const THEME_OPTIONS: readonly {
  value: Theme;
  label: MessageKey;
  description: MessageKey;
}[] = [
  { value: 'system', label: 'settings.theme.system', description: 'settings.theme.systemDesc' },
  { value: 'light', label: 'settings.theme.light', description: 'settings.theme.lightDesc' },
  { value: 'dark', label: 'settings.theme.dark', description: 'settings.theme.darkDesc' },
];

const UI_OPTIONS: readonly UiLanguage[] = ['system', 'zhHans', 'zhHant', 'en'];
const WEB_OPTIONS: readonly WebLanguage[] = ['interface', 'zhHans', 'zhHant', 'en', 'siteDefault'];

function siteList(sites: readonly SiteId[], ui: ResolvedUi): string {
  return sites.map((site) => SITE_NAMES[site]).join(ui === 'en' ? ', ' : '、');
}

function uiOptionLabel(value: UiLanguage, t: Translate): string {
  return value === 'system' ? t('language.ui.system') : LANGUAGE_NAMES[value];
}

export function SettingsPage({
  bridge, onOpenSite, onOpenNotifications,
  t,
  ui,
  theme,
  activeSite,
  languages,
  workspace,
  pendingSites,
  prompt,
  loading,
  saving,
  closing,
  loadFailed,
  notice,
  onSelectTheme,
  onMemoryAction,
  onSelectUiLanguage,
  onSelectWebLanguage,
  onSelectSiteLanguage,
  onResolvePrompt,
  onDismissPrompt,
  onClose,
  onRetryLoad,
}: SettingsPageProps) {
  const controlsDisabled = loading || saving || closing || loadFailed || Boolean(prompt);
  const promptTriggerRef = useRef<HTMLElement | null>(null);
  const promptWasOpenRef = useRef(false);

  useLayoutEffect(() => {
    const isOpen = Boolean(prompt);
    !isOpen && promptWasOpenRef.current && promptTriggerRef.current?.isConnected && promptTriggerRef.current.focus();
    promptWasOpenRef.current = isOpen;
  }, [prompt]);
  const statusTone = loading || saving ? 'idle' : notice.tone;
  const statusText = loading
    ? t('settings.loading')
    : saving
      ? t('settings.saving')
      : notice.key
        ? t(notice.key, notice.vars)
        : t('settings.defaultHint');

  useLayoutEffect(() => {
    if (!prompt) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !saving) {
        event.preventDefault();
        onDismissPrompt();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [prompt, saving, onDismissPrompt]);

  return (
    <main
      className="settings-page"
      aria-labelledby="settings-title"
      onFocusCapture={(event) => {
        const target = event.target;
        target instanceof HTMLElement && !target.closest('[role="dialog"]') && (promptTriggerRef.current = target);
      }}
    >
      <div className="settings-container">
        <header className="settings-header">
          <div className="settings-heading">
            <span className="settings-eyebrow">{t('settings.eyebrow')}</span>
            <h1 id="settings-title">{t('settings.title')}</h1>
            <p>{t('settings.description')}</p>
          </div>
          <button
            type="button"
            className="settings-back"
            onClick={onClose}
            disabled={saving || closing || Boolean(prompt)}
          >
            <ArrowLeftIcon />
            {closing ? t('settings.backClosing') : t('settings.back')}
          </button>
        </header>

        <section className="settings-card appearance-card" aria-labelledby="appearance-title">
          <div className="settings-card-head">
            <div>
              <h2 id="appearance-title">{t('settings.appearanceTitle')}</h2>
              <p>{t('settings.appearanceDescription')}</p>
            </div>
            <span className="auto-save-hint">{t('settings.autoSave')}</span>
          </div>
          <fieldset className="theme-options" disabled={controlsDisabled}>
            <legend className="sr-only">{t('settings.themeLegend')}</legend>
            {THEME_OPTIONS.map((option) => {
              const selected = theme === option.value;
              return (
                <label
                  key={option.value}
                  className={`theme-choice${selected ? ' is-selected' : ''}`}
                >
                  <input
                    type="radio"
                    name="theme"
                    value={option.value}
                    checked={selected}
                    disabled={controlsDisabled}
                    onChange={() => onSelectTheme(option.value)}
                  />
                  <span className={`theme-thumbnail theme-${option.value}`} aria-hidden="true">
                    <span className="thumb-side">
                      <i className="thumb-logo" />
                      <i />
                      <i />
                      <i />
                      <i />
                    </span>
                    <span className="thumb-main">
                      <b />
                      <i />
                      <i className="short" />
                      <em />
                    </span>
                  </span>
                  <span className="theme-copy">
                    <span className="theme-title-row">
                      <strong>{t(option.label)}</strong>
                      {selected && (
                        <span className="theme-check">
                          <CheckIcon size={13} />
                        </span>
                      )}
                    </span>
                    <small>{t(option.description)}</small>
                  </span>
                </label>
              );
            })}
          </fieldset>
        </section>

        {workspace && <MemorySettings key={workspace.id} workspace={workspace} ui={ui}
          disabled={controlsDisabled} onAction={onMemoryAction} />}

        {workspace && <NotificationSettings key={`alerts-${workspace.id}`} workspace={workspace.id}
          bridge={bridge} ui={ui} disabled={controlsDisabled} onOpenSite={onOpenSite}
          onOpenNotifications={onOpenNotifications} />}

        {workspace && <SoundSettings key={`sound-${workspace.id}`} workspaceId={workspace.id}
          bridge={bridge} ui={ui} disabled={controlsDisabled} />}

        <section className="settings-card language-card" aria-labelledby="language-title">
          <div className="settings-card-head">
            <div>
              <h2 id="language-title">{t('language.title')}</h2>
              <p>{t('language.description')}</p>
            </div>
            <span className="auto-save-hint">{t('settings.autoSave')}</span>
          </div>

          <fieldset className="language-block" disabled={controlsDisabled}>
            <legend>{t('language.uiLegend')}</legend>
            <p className="language-help">{t('language.uiHelp')}</p>
            <div className="language-choice-grid ui-choice-grid">
              {UI_OPTIONS.map((option) => (
                <label
                  key={option}
                  className={`language-choice${languages.ui === option ? ' is-selected' : ''}`}
                >
                  <input
                    type="radio"
                    name="ui-language"
                    value={option}
                    checked={languages.ui === option}
                    disabled={controlsDisabled}
                    onChange={() => onSelectUiLanguage(option)}
                  />
                  <span>{uiOptionLabel(option, t)}</span>
                  {languages.ui === option && <CheckIcon size={13} />}
                </label>
              ))}
            </div>
          </fieldset>

          <fieldset className="language-block" disabled={controlsDisabled}>
            <legend>{t('language.webLegend')}</legend>
            <p className="language-help">{t('language.webHelp')}</p>
            <div className="language-choice-grid web-choice-grid">
              {WEB_OPTIONS.map((option) => (
                <label
                  key={option}
                  className={`language-choice${languages.web === option ? ' is-selected' : ''}`}
                >
                  <input
                    type="radio"
                    name="web-language"
                    value={option}
                    checked={languages.web === option}
                    disabled={controlsDisabled}
                    onChange={() => onSelectWebLanguage(option)}
                  />
                  <span>{webLanguageLabel(option, ui, t)}</span>
                  {languages.web === option && <CheckIcon size={13} />}
                </label>
              ))}
            </div>
          </fieldset>

          <div className="language-boundary">
            <p>
              <span className="boundary-tag">{t('language.prefTag')}</span>
              {t('language.prefMeaning')}
            </p>
            <p>
              <span className="boundary-tag">{t('language.platformTag')}</span>
              {t('language.platformMeaning')}
            </p>
          </div>

          <div className="language-exceptions">
            <div className="language-exceptions-head">
              <h3>{t('language.exceptionsTitle')}</h3>
              <p>
                {workspace
                  ? t('language.exceptionsHelp', { workspace: workspace.name })
                  : t('language.exceptionsEmpty')}
              </p>
            </div>
            {pendingSites.length > 0 && (
              <p className="language-pending" role="status">
                {t('language.pending', { sites: siteList(pendingSites, ui) })}
              </p>
            )}
            <ul className="language-site-list">
              {SITE_ORDER.map((site, index) => {
                const override = workspace?.overrides[index] ?? null;
                const stateLabel =
                  override !== null
                    ? t('language.custom')
                    : languages.web === 'siteDefault'
                      ? t('language.siteDefaultState')
                      : t('language.inherited');
                return (
                  <li className="language-site-row" key={site} data-site={site}>
                    <div className="language-site-main">
                      <span className="platform-badge">
                        <SiteIcon site={site} size={22} />
                      </span>
                      <div className="language-site-copy">
                        <strong>{SITE_NAMES[site]}</strong>
                        <span className="language-site-state">{stateLabel}</span>
                      </div>
                    </div>
                    <div className="language-site-controls">
                      <select
                        aria-label={t('language.siteSelectLabel', { site: SITE_NAMES[site] })}
                        value={override ?? ''}
                        disabled={controlsDisabled || !workspace}
                        onChange={(event) =>
                          onSelectSiteLanguage(
                            site,
                            event.target.value === '' ? null : (event.target.value as WebLanguage),
                          )
                        }
                      >
                        <option value="">
                          {t('language.inheritWith', {
                            value: webLanguageLabel(languages.web, ui, t),
                          })}
                        </option>
                        {WEB_OPTIONS.map((option) => (
                          <option key={option} value={option}>
                            {webLanguageLabel(option, ui, t)}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        className="language-restore"
                        aria-label={t('language.restoreFollowFor', { site: SITE_NAMES[site] })}
                        disabled={controlsDisabled || override === null}
                        onClick={() => onSelectSiteLanguage(site, null)}
                      >
                        <RefreshIcon size={12} />
                        {t('language.restoreFollow')}
                      </button>
                    </div>
                    <details className="language-guide">
                      <summary>{t('language.guideSummary', { site: SITE_NAMES[site] })}</summary>
                      <p>{t(`language.guide.${site}` as MessageKey)}</p>
                    </details>
                  </li>
                );
              })}
            </ul>
            <p className="settings-tip">{t('language.guideHint')}</p>
          </div>
        </section>

        <div className="settings-columns">
          <section className="settings-card platform-card" aria-labelledby="platforms-title">
            <div className="settings-card-head compact">
              <div>
                <h2 id="platforms-title">{t('settings.platformsTitle')}</h2>
                <p>{t('settings.platformsDescription')}</p>
              </div>
            </div>
            <ul className="platform-list">
              {SITE_ORDER.map((site) => (
                <li
                  key={site}
                  className={`platform-row${site === activeSite ? ' is-current' : ''}`}
                >
                  <span className="platform-badge">
                    <SiteIcon site={site} size={22} />
                  </span>
                  <span className="platform-name">{SITE_NAMES[site]}</span>
                  {site === activeSite && <span className="current-chip">{t('settings.current')}</span>}
                  <span className="platform-detail">{t('settings.independent')}</span>
                </li>
              ))}
            </ul>
            <p className="settings-tip">{t('settings.platformsTip')}</p>
          </section>

          <section className="settings-card about-card" aria-labelledby="about-title">
            <div className="settings-card-head compact">
              <div>
                <h2 id="about-title">{t('settings.aboutTitle')}</h2>
                <p>{t('settings.aboutDescription')}</p>
              </div>
            </div>
            <dl className="info-list">
              <div>
                <dt>{t('settings.version')}</dt>
                <dd>{APP_VERSION}</dd>
              </div>
              <div>
                <dt>{t('settings.preferencesStore')}</dt>
                <dd>{t('settings.preferencesLocal')}</dd>
              </div>
              <div>
                <dt>{t('settings.login')}</dt>
                <dd>{t('settings.loginOfficial')}</dd>
              </div>
              <div>
                <dt>{t('settings.credentials')}</dt>
                <dd>{t('settings.credentialsPrivate')}</dd>
              </div>
            </dl>
            <p className="settings-tip">{t('settings.aboutTip')}</p>
          </section>
        </div>

        <footer className="settings-footer">
          <div
            className={`settings-status tone-${statusTone}`}
            role={statusTone === 'error' ? 'alert' : 'status'}
            aria-live={statusTone === 'error' ? 'assertive' : 'polite'}
            aria-atomic="true"
          >
            {statusTone === 'success' && <CheckIcon size={15} />}
            {saving && <span className="spinner" aria-hidden="true" />}
            <span>{statusText}</span>
          </div>
          {loadFailed && (
            <button type="button" className="settings-retry" onClick={onRetryLoad}>
              <RefreshIcon size={14} />
              {t('settings.reload')}
            </button>
          )}
        </footer>
      </div>

      {prompt && (
        <div
          className="dialog-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget && !saving) onDismissPrompt();
          }}
        >
          <section
            className="confirm-dialog"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="language-dialog-title"
            aria-describedby="language-dialog-description"
          >
            <div className="dialog-heading">
              <div>
                <span className="settings-eyebrow">{t('language.title')}</span>
                <h2 id="language-dialog-title">
                  {prompt.mode === 'uiApplied'
                    ? t('language.dialogUiTitle')
                    : t('language.dialogWebTitle')}
                </h2>
              </div>
              <button
                type="button"
                className="dialog-close"
                aria-label={t('common.close')}
                disabled={saving}
                onClick={onDismissPrompt}
              >
                <CloseIcon />
              </button>
            </div>
            <p id="language-dialog-description">
              {prompt.mode === 'uiApplied'
                ? t('language.dialogUiBody')
                : t('language.dialogWebBody')}
            </p>
            <div className="dialog-affected">
              <span>{t('language.dialogAffected')}</span>
              <div className="dialog-site-list">
                {prompt.affected.map((site) => (
                  <span className="dialog-site-chip" key={site}>
                    <SiteIcon site={site} size={18} />
                    {SITE_NAMES[site]}
                  </span>
                ))}
              </div>
            </div>
            <p className="dialog-note">{t('language.dialogNote')}</p>
            <div className="dialog-actions">
              {prompt.mode === 'confirmWeb' && (
                <button
                  type="button"
                  className="dialog-button quiet"
                  disabled={saving}
                  onClick={() => onResolvePrompt('cancel')}
                >
                  {t('language.cancelChange')}
                </button>
              )}
              <button
                type="button"
                className="dialog-button secondary"
                disabled={saving}
                onClick={() => onResolvePrompt('nextStart')}
              >
                {t('language.applyNextStart')}
              </button>
              <button
                type="button"
                className="dialog-button primary"
                disabled={saving}
                autoFocus
                onClick={() => onResolvePrompt('reloadNow')}
              >
                <RefreshIcon size={14} />
                {t('language.reloadNow')}
              </button>
            </div>
          </section>
        </div>
      )}
    </main>
  );
}
