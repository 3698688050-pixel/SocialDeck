import type { SiteId, Theme } from './model';
import { SITE_NAMES, SITE_ORDER } from './model';
import { ArrowLeftIcon, CheckIcon, RefreshIcon, SiteIcon } from './icons';

export interface SettingsNotice {
  tone: 'idle' | 'success' | 'error';
  text: string;
}

export interface SettingsPageProps {
  theme: Theme;
  activeSite: SiteId | null;
  loading: boolean;
  saving: boolean;
  closing: boolean;
  loadFailed: boolean;
  notice: SettingsNotice;
  onSelectTheme: (theme: Theme) => void;
  onClose: () => void;
  onRetryLoad: () => void;
}

const APP_VERSION = '0.1.0';

const THEME_OPTIONS: readonly {
  value: Theme;
  label: string;
  description: string;
}[] = [
  { value: 'system', label: '跟随系统', description: '随 Windows 外观自动切换' },
  { value: 'light', label: '浅色', description: '明亮、清爽的浅色界面' },
  { value: 'dark', label: '深色', description: '沉稳、低干扰的深色界面' },
];

export function SettingsPage({
  theme,
  activeSite,
  loading,
  saving,
  closing,
  loadFailed,
  notice,
  onSelectTheme,
  onClose,
  onRetryLoad,
}: SettingsPageProps) {
  const controlsDisabled = loading || saving || closing || loadFailed;
  const statusTone = loading || saving ? 'idle' : notice.tone;
  const statusText = loading
    ? '正在读取本地设置…'
    : saving
      ? '正在保存…'
      : notice.text || '更改主题后会自动保存到本机';

  return (
    <main className="settings-page" aria-labelledby="settings-title">
      <div className="settings-container">
        <header className="settings-header">
          <div className="settings-heading">
            <span className="settings-eyebrow">偏好设置</span>
            <h1 id="settings-title">设置</h1>
            <p>调整 SocialDeck 的外观，所有更改仅保存在此电脑。</p>
          </div>
          <button
            type="button"
            className="settings-back"
            onClick={onClose}
            disabled={saving || closing}
          >
            <ArrowLeftIcon />
            {closing ? '正在返回…' : '返回当前平台'}
          </button>
        </header>

        <section className="settings-card appearance-card" aria-labelledby="appearance-title">
          <div className="settings-card-head">
            <div>
              <h2 id="appearance-title">外观主题</h2>
              <p>只改变 SocialDeck 外框，平台网页保留自己的配色。</p>
            </div>
            <span className="auto-save-hint">选择后自动保存</span>
          </div>
          <fieldset className="theme-options" disabled={controlsDisabled}>
            <legend className="sr-only">选择外框主题</legend>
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
                      <strong>{option.label}</strong>
                      {selected && (
                        <span className="theme-check">
                          <CheckIcon size={13} />
                        </span>
                      )}
                    </span>
                    <small>{option.description}</small>
                  </span>
                </label>
              );
            })}
          </fieldset>
        </section>

        <div className="settings-columns">
          <section className="settings-card platform-card" aria-labelledby="platforms-title">
            <div className="settings-card-head compact">
              <div>
                <h2 id="platforms-title">平台与会话</h2>
                <p>每个平台使用自己的浏览数据目录。</p>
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
                  {site === activeSite && <span className="current-chip">当前</span>}
                  <span className="platform-detail">独立保存</span>
                </li>
              ))}
            </ul>
            <p className="settings-tip">登录、验证码与退出登录，请在各平台官方网页中完成。</p>
          </section>

          <section className="settings-card about-card" aria-labelledby="about-title">
            <div className="settings-card-head compact">
              <div>
                <h2 id="about-title">本机与版本</h2>
                <p>SocialDeck 只管理本地界面和偏好。</p>
              </div>
            </div>
            <dl className="info-list">
              <div>
                <dt>应用版本</dt>
                <dd>{APP_VERSION}</dd>
              </div>
              <div>
                <dt>偏好存储</dt>
                <dd>仅保存在此电脑</dd>
              </div>
              <div>
                <dt>平台登录</dt>
                <dd>官方网页管理</dd>
              </div>
              <div>
                <dt>账号凭据</dt>
                <dd>不读取、不导出</dd>
              </div>
            </dl>
            <p className="settings-tip">修改主题不会改动平台账号、消息或任何网页数据。</p>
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
              重新读取
            </button>
          )}
        </footer>
      </div>
    </main>
  );
}
