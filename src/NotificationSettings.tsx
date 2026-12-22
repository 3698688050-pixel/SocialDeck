import { useEffect, useRef, useState } from 'react';
import type { AppBridge } from './bridge';
import type { ResolvedUi } from './i18n';
import { SITE_NAMES, SITE_ORDER, type SiteId } from './model';
import type { NotificationAction, NotificationPreferences, NotificationStatus, Permission, Source } from './notifications';
import { MailAccountsPage } from './MailAccountsPage';
import './notifications.css';

const labels = {
  title: ['通知与邮箱', '通知與郵箱', 'Notifications & mail'],
  intro: ['仅对当前空间生效。系统通知隐藏主题、发件人和消息内容。', '僅對目前空間生效。系統通知隱藏主旨、寄件者與訊息內容。', 'Only for this workspace. Windows alerts hide subjects, senders and message content.'],
  open: ['管理通知', '管理通知', 'Manage notifications'], hide: ['收起', '收合', 'Collapse'],
  toast: ['Windows 桌面通知', 'Windows 桌面通知', 'Windows notifications'],
  sync: ['同步当前空间的 IMAP 邮件头', '同步目前空間的 IMAP 郵件標頭', 'Sync IMAP headers in this workspace'],
  syncHint: ['开启后会连接已保存的标准邮箱。切换空间或退出程序时停止。', '開啟後會連線至已儲存的標準郵箱。切換空間或退出程式時停止。', 'Connects to saved IMAP accounts until you switch workspaces or exit.'],
  quiet: ['免打扰', '勿擾時段', 'Do not disturb'], from: ['开始时间', '開始時間', 'Start time'], to: ['结束时间', '結束時間', 'End time'],
  local: ['按本机时间，可跨午夜', '依本機時間，可跨午夜', 'Local time, including overnight'],
  invalid: ['开始和结束时间不能相同', '開始與結束時間不可相同', 'Choose different start and end times'],
  mute: ['静音', '靜音', 'Mute'], application: ['应用状态', '應用程式狀態', 'App status'], mail: ['新邮件', '新郵件', 'New mail'],
  policy: ['网页通知权限', '網頁通知權限', 'Web notification permission'],
  note: ['网页需要自行请求权限。更改后可能需要重新加载原站。后台推送可能缺失，静音不控制网页自身声音。', '網站須自行要求權限。變更後可能需要重新載入網站。背景推播可能遺漏，靜音不控制網站本身的聲音。', 'Sites must request permission. Reload the site after changes if needed. Background alerts may be missed. Muting does not silence site audio.'],
  visit: ['打开原平台', '開啟原平台', 'Open site'], unset: ['未授权', '未授權', 'Not authorized'], allow: ['允许', '允許', 'Allow'], deny: ['拒绝', '拒絕', 'Deny'], revoked: ['已撤销', '已撤銷', 'Revoked'], revoke: ['撤销', '撤銷', 'Revoke'],
  notLoaded: ['网页通知不可用 · 页面未打开', '網頁通知不可用 · 網頁未開啟', 'Web notifications unavailable · site closed'],
  unavailable: ['通知不可用', '通知不可用', 'Notifications unavailable'],
  waiting: ['网页通知不可用 · 尚未收到请求', '網頁通知不可用 · 尚未收到要求', 'Web notifications unavailable · no request yet'],
  requested: ['网站已请求，等待允许', '網站已要求，等待允許', 'Site requested permission'],
  granted: ['已授权 · 等待网站通知', '已授權 · 等待網站通知', 'Authorized · waiting for site'],
  denied: ['已拒绝', '已拒絕', 'Denied'], received: ['已收到网页通知', '已收到網頁通知', 'Web notification received'],
  noIdentity: ['网页通知不可用 · 缺少标识', '網頁通知不可用 · 缺少識別碼', 'Web notifications unavailable · no identifier'],
  ready: ['尚未投递', '尚未傳送', 'No delivery yet'], accepted: ['Windows 已接收通知', 'Windows 已接收通知', 'Accepted by Windows'],
  blocked: ['Windows 已阻止通知，请检查系统设置', 'Windows 已封鎖通知，請檢查系統設定', 'Blocked by Windows. Check system settings.'],
  retrying: ['投递失败，正在重试', '傳送失敗，正在重試', 'Delivery failed, retry scheduled'],
  muted: ['已静音或处于免打扰时段', '已靜音或在勿擾時段', 'Muted or in quiet hours'], simulated: ['仅模拟投递', '僅模擬傳送', 'Simulated delivery only'],
  pending: ['等待投递', '等待傳送', 'Pending delivery'],
  connecting: ['连接中', '連線中', 'Connecting'], syncing: ['补拉中', '補同步中', 'Catching up'], online: ['已连接', '已連線', 'Connected'],
  polling: ['定时轮询', '定時輪詢', 'Polling'], disconnected: ['已断线，正在重连', '已斷線，正在重新連線', 'Disconnected, reconnecting'],
  reauthorize: ['需要重新授权', '需要重新授權', 'Sign in again'], failed: ['同步失败', '同步失敗', 'Sync failed'], conflict: ['文件夹标识已变，已停止同步', '資料夾識別碼已變，已停止同步', 'Folder identity changed. Sync stopped.'],
  accounts: ['管理标准邮箱', '管理標準郵箱', 'Manage IMAP accounts'], reconnect: ['重新连接', '重新連線', 'Reconnect'],
  center: ['打开通知中心', '開啟通知中心', 'Open notification center'],
  resetConflict: ['重置冲突游标', '重設衝突游標', 'Reset conflict cursor'],
  confirmReset: ['确认重置该账号的本地同步游标？', '確認重設該帳號的本機同步游標？', 'Confirm resetting local sync cursor for this account?'],
  confirm: ['确认', '確認', 'Confirm'], cancel: ['取消', '取消', 'Cancel'],
  save: ['应用通知设置', '套用通知設定', 'Apply notification settings'], saved: ['通知设置已保存', '通知設定已儲存', 'Notification settings saved'],
  test: ['测试桌面通知', '測試桌面通知', 'Test desktop notification'],
  error: ['无法更新通知状态，请重试', '無法更新通知狀態，請重試', 'Could not update notifications. Try again.'],
  loading: ['正在读取…', '正在讀取…', 'Loading…'],
} as const;
const permissions: Permission[] = ['unset', 'allow', 'deny', 'revoked'];
const sources: Source[] = ['mail', 'application', ...SITE_ORDER];
const hhmm = (minute: number) => `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;

interface Props {
  workspace: string;
  bridge: AppBridge;
  ui: ResolvedUi;
  disabled: boolean;
  onOpenSite: (site: SiteId) => void;
  onOpenNotifications?: () => void;
}
export function NotificationSettings(props: Props) {
  const [expanded, setExpanded] = useState(false);
  const lang = { zhHans: 0, zhHant: 1, en: 2 }[props.ui];
  return <section className="settings-card alerts-card" aria-label={labels.title[lang]}>
    <div className="settings-card-head">
      <div><h2>{labels.title[lang]}</h2><p>{labels.intro[lang]}</p></div>
      <button className="alerts-toggle" type="button" disabled={props.disabled} aria-expanded={expanded}
        onClick={() => setExpanded(!expanded)}>{expanded ? labels.hide[lang] : labels.open[lang]}</button>
    </div>
    {expanded && <Editor {...props} key={props.workspace} />}
  </section>;
}
function Editor({ workspace, bridge, ui, disabled, onOpenSite, onOpenNotifications }: Props) {
  const t = (key: keyof typeof labels) => labels[key][{ zhHans: 0, zhHant: 1, en: 2 }[ui]];
  const [state, setState] = useState<NotificationStatus>();
  const [draft, setDraft] = useState<NotificationPreferences>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const [saved, setSaved] = useState(false);
  const [accounts, setAccounts] = useState(false);
  const [confirmConflict, setConfirmConflict] = useState<string | null>(null);
  const version = useRef(0);
  const pending = useRef(false);
  async function run(action: NotificationAction) {
    if (pending.current && action.kind === 'status') return;
    const revision = ++version.current;
    pending.current = true;
    if (action.kind !== 'status') { setBusy(true); setSaved(false); }
    try {
      const result = await bridge.notifications(workspace, action);
      if (revision !== version.current || workspace !== result.workspace) return;
      setState(result);
      setDraft(prev => action.kind === 'save' ? result.preferences : prev ?? result.preferences);
      if (action.kind === 'save') setSaved(true);
      setError(false);
    } catch {
      if (revision === version.current) setError(true);
    } finally {
      if (revision === version.current) { setBusy(false); pending.current = false; }
    }
  }
  useEffect(() => {
    const refresh = () => void run({ kind: 'status' });
    refresh();
    const timer = window.setInterval(refresh, 4000);
    return () => { version.current++; pending.current = false; window.clearInterval(timer); };
  }, [workspace, bridge]);
  if (!draft || !state) return <p>{t(error ? 'error' : 'loading')}</p>;
  const edit = (patch: Partial<NotificationPreferences>) => {setDraft({ ...draft, ...patch }); setSaved(false);};
  const dirty = JSON.stringify(draft) !== JSON.stringify(state.preferences);
  const invalid = draft.quiet && draft.quiet[0] === draft.quiet[1];
  return <fieldset disabled={busy || disabled} className="alerts-editor">
    <div className="alerts-switches">
      <label><input type="checkbox" checked={draft.enabled} onChange={e => edit({ enabled: e.target.checked })} />{t('toast')}</label>
      <label><input type="checkbox" checked={draft.mailSync} onChange={e => edit({ mailSync: e.target.checked })} />{t('sync')}</label>
    </div>
    <p>{t('syncHint')}</p>
    <div className="alerts-hours">
      <label><input type="checkbox" checked={!!draft.quiet} onChange={e => edit({ quiet: e.target.checked ? [1320, 420] : null })} />{t('quiet')}</label>
      {draft.quiet?.map((minute, i) => <input key={i} type="time" aria-label={t(i ? 'to' : 'from')} required value={hhmm(minute)}
        onChange={e => {
          if (!e.target.value || !draft.quiet) return;
          const [h, m] = e.target.value.split(':').map(Number);
          const quiet: [number, number] = [...draft.quiet]; quiet[i] = h * 60 + m; edit({ quiet });
        }} />)}
      <small>{t(invalid ? 'invalid' : 'local')}</small>
    </div>
    <div className="alerts-sources">
      {sources.map(source => {
        const site = source === 'mail' || source === 'application' ? undefined : source;
        const name = site ? SITE_NAMES[site] : t(source === 'mail' ? 'mail' : 'application');
        const idx = site ? SITE_ORDER.indexOf(site) : -1;
        const choice = draft.web[idx];
        const actual = state.preferences.web[idx];
        const status = actual === 'deny' ? 'denied' : actual === 'revoked' ? 'revoked' : state.web[idx];
        return <div className="alerts-row" key={source}>
          <div><strong>{name}</strong>{site && <small>{t(status)}</small>}</div>
          {site && <select aria-label={`${name} ${t('policy')}`} value={choice} onChange={e => {
            const web = [...draft.web]; web[idx] = e.target.value as Permission; edit({ web });
          }}>{permissions.map(mode => <option key={mode} value={mode}>{t(mode === 'revoked' ? 'revoke' : mode)}</option>)}</select>}
          <label><input type="checkbox" aria-label={`${t('mute')} ${name}`} checked={draft.muted.includes(source)} onChange={e =>
            edit({ muted: e.target.checked ? [...draft.muted, source] : draft.muted.filter(s => s !== source) })} />{t('mute')}</label>
          {site && <button type="button" disabled={dirty} aria-label={`${t('visit')} ${name}`} onClick={() => onOpenSite(site)}>{t('visit')}</button>}
        </div>;
      })}
    </div>
    <p>{t('note')}</p>
    <div className="alerts-actions">
      <button type="button" className="apply-alerts" disabled={!dirty || !!invalid} onClick={() => void run({ kind: 'save', preferences: draft })}>{t('save')}</button>
      <button type="button" disabled={dirty || !draft.enabled} onClick={() => void run({ kind: 'test' })}>{t('test')}</button>
      <button type="button" aria-expanded={accounts} onClick={() => setAccounts(!accounts)}>{t('accounts')}</button>
      {onOpenNotifications && <button type="button" onClick={onOpenNotifications}>{t('center')}</button>}
      {state.preferences.mailSync && <button type="button" disabled={dirty} onClick={() => void run({ kind: 'reconnect' })}>{t('reconnect')}</button>}
    </div>
    <p aria-live="polite" className="alerts-feedback">{error ? t('error') : <>{saved && `${t('saved')} · `}{t(state.delivery)} · {t('pending')} {state.pending}</>}</p>
    {Object.entries(state.links).map(([id, link]) => (
      <p key={id}>
        IMAP · {id.slice(0, 8)} · {t(link)}{' '}
        {link === 'conflict' && (
          <button type="button" onClick={() => setConfirmConflict(id)}>{t('resetConflict')}</button>
        )}
      </p>
    ))}
    {confirmConflict && (
      <div
        role="dialog"
        aria-label={t('resetConflict')}
        onKeyDown={(event) => {
          event.key === 'Escape' && (event.preventDefault(), setConfirmConflict(null));
        }}
      >
        <p>{t('confirmReset')}</p>
        <button type="button" onClick={() => { const id = confirmConflict; setConfirmConflict(null); void run({ kind: 'resolveConflict', accountId: id, folder: 'INBOX', confirmed: true }); }}>{t('confirm')}</button>
        <button type="button" autoFocus onClick={() => setConfirmConflict(null)}>{t('cancel')}</button>
      </div>
    )}
    {accounts && <MailAccountsPage workspaceId={workspace} ui={ui} bridge={bridge} onClose={() => setAccounts(false)} />}
  </fieldset>;
}
