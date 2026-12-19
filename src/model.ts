export type SiteId = 'whatsapp' | 'x' | 'instagram' | 'telegram';

export type Phase =
  | 'creating'
  | 'loading'
  | 'partial'
  | 'ready'
  | 'failed'
  | 'crashed'
  | 'unresponsive'
  | 'timeout'
  | 'storage'
  | 'display';

export type Panel = 'rail' | 'settings';
export type Theme = 'system' | 'light' | 'dark';

export interface Snapshot {
  active: SiteId | null;
  target: SiteId;
  phase: Phase;
  host: string;
  blocked: string | null;
  saved: boolean;
  panel: Panel;
}

export interface Preferences {
  theme: Theme;
}

export const SITE_ORDER: readonly SiteId[] = ['whatsapp', 'x', 'instagram', 'telegram'];

export const SITE_NAMES: Record<SiteId, string> = {
  whatsapp: 'WhatsApp',
  x: 'X',
  instagram: 'Instagram',
  telegram: 'Telegram',
};

export const PHASE_LABELS: Record<Phase, string> = {
  creating: '正在创建',
  loading: '加载中',
  partial: '资源加载较慢',
  ready: '已加载',
  failed: '加载失败',
  crashed: '页面已停止',
  unresponsive: '页面无响应',
  timeout: '加载超时',
  storage: '目录不可用',
  display: '显示失败',
};
