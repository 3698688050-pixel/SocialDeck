import { useState } from 'react';
import { SITE_NAMES, type Workspace, type WorkspaceAction, type WorkspaceState } from './model';
import type { ResolvedUi } from './i18n';

export type MemoryAction = Extract<WorkspaceAction, { kind: 'releaseBackground' | 'autoRelease' }>;
const labels = {
  zhHans: {
    title: '内存管理', auto: '自动释放闲置 2 分钟的后台站点', now: '立即释放后台站点',
    info: '仅影响本空间。保留当前栏和分屏另一栏，跳过加载中、下载中或正在播放声音的站点。',
    warning: '释放会关闭后台网页，停止接收实时消息，可能中断上传或丢失未保存的草稿。请先保存。下次点击站点会用原浏览目录重新加载。',
    confirm: '确认释放', enable: '确认开启', cancel: '取消', disabled: '已关闭自动释放', enabled: '已开启自动释放',
    released: '已释放', kept: '本次保留', empty: '没有可释放的后台站点', error: '操作失败，请重新打开设置后再试。',
  },
  zhHant: {
    title: '記憶體管理', auto: '自動釋放閒置 2 分鐘的背景網站', now: '立即釋放背景網站',
    info: '只影響此空間。保留目前欄及分割畫面另一欄，略過載入中、下載中或播放聲音的網站。',
    warning: '釋放會關閉背景網頁，停止接收即時訊息，可能中斷上傳或遺失尚未儲存的草稿。請先儲存。下次點選網站會使用原瀏覽目錄重新載入。',
    confirm: '確認釋放', enable: '確認開啟', cancel: '取消', disabled: '已關閉自動釋放', enabled: '已開啟自動釋放',
    released: '已釋放', kept: '本次保留', empty: '沒有可釋放的背景網站', error: '操作失敗，請重新開啟設定後再試。',
  },
  en: {
    title: 'Memory management', auto: 'Close background sites after 2 minutes of inactivity', now: 'Close background sites now',
    info: 'Applies to this workspace. Both panes stay open. Sites loading, downloading or playing audio are skipped.',
    warning: 'Closing background pages stops live messages and may interrupt uploads or discard drafts. Save your work first. Reopening a site reloads it with the same browser profile.',
    confirm: 'Close sites', enable: 'Enable', cancel: 'Cancel', disabled: 'Automatic closing is off', enabled: 'Automatic closing is on',
    released: 'Closed', kept: 'Kept open', empty: 'No background sites to close', error: 'Action failed. Reopen settings and try again.',
  },
};

export function MemorySettings({workspace, ui, disabled, onAction}: {
  workspace: Workspace; ui: ResolvedUi; disabled: boolean;
  onAction: (action: MemoryAction) => Promise<WorkspaceState>;
}) {
  const text = labels[ui];
  const [pending, setPending] = useState<MemoryAction>();
  const [status, setStatus] = useState<string>();
  const id = workspace.id;
  async function submit(action: MemoryAction) {
    setPending(undefined);
    setStatus(undefined);
    try {
      const result = await onAction(action);
      if (action.kind === 'autoRelease') {
        setStatus(action.enabled ? text.enabled : text.disabled);
      } else {
        const names = (sites: WorkspaceState['released']) => sites?.map(site => SITE_NAMES[site]).join(' / ');
        const released = names(result.released);
        const retained = names(result.retained);
        setStatus([released && `${text.released} · ${released}`, retained && `${text.kept} · ${retained}`].filter(Boolean).join('　') || text.empty);
      }
    } catch { setStatus(text.error); }
  }
  return <section className="settings-card memory-settings" aria-labelledby="memory-title">
    <div className="settings-card-head"><div>
      <h2 id="memory-title">{text.title} · <bdi>{workspace.name}</bdi></h2>
      <p>{text.info}</p>
    </div></div>
    <div className="memory-actions">
      <label><input type="checkbox" checked={!!workspace.autoRelease} disabled={disabled || !!pending}
        onChange={e => e.target.checked ? setPending({kind: 'autoRelease', id, enabled: true})
          : void submit({kind: 'autoRelease', id, enabled: false})} />{text.auto}</label>
      <button type="button" className="dialog-button secondary" data-memory="release" disabled={disabled || !!pending}
        onClick={() => setPending({kind: 'releaseBackground', id})}>{text.now}</button>
    </div>
    {pending ? <div className="memory-confirm" onKeyDown={event => { if (event.key === 'Escape') setPending(undefined); }}>
      <p role="alert">{text.warning}</p>
      <div className="dialog-actions">
        <button type="button" autoFocus className="dialog-button secondary" disabled={disabled} onClick={() => setPending(undefined)}>{text.cancel}</button>
        <button type="button" className="dialog-button primary" data-memory="confirm" disabled={disabled} onClick={() => void submit(pending)}>
          {pending.kind === 'autoRelease' ? text.enable : text.confirm}
        </button>
      </div>
    </div> : status && <p role="status">{status}</p>}
  </section>;
}
