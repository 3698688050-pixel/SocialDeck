import { useRef, useState, type CSSProperties, type PointerEvent } from 'react';
import { ArrowLeftIcon, ChevronDownIcon, RefreshIcon } from './icons';
import { makeTranslator, type ResolvedUi } from './i18n';
import { SITE_NAMES, SITE_ORDER, type DeckState, type DeckAction, type SiteId } from './model';
import './browser-deck.css';

const labels = {
  zhHans: {
    toolbar: '网页工具栏', back: '后退', forward: '前进', reload: '刷新网页', home: '平台首页',
    split: '分屏', choose: '选择第二个平台', swap: '交换左右位置', single: '只保留当前栏',
    left: '左栏', right: '右栏', focus: '聚焦', switchTo: '切换显示', retry: '重试加载',
    resize: '调整左栏宽度', guide: '拖动或按左右方向键调整，双击或按回车键平分',
  },
  zhHant: {
    toolbar: '網頁工具列', back: '上一頁', forward: '下一頁', reload: '重新整理網頁', home: '平台首頁',
    split: '分割畫面', choose: '選擇第二個平台', swap: '交換左右位置', single: '只保留目前欄位',
    left: '左欄', right: '右欄', focus: '聚焦', switchTo: '切換顯示', retry: '重試載入',
    resize: '調整左欄寬度', guide: '拖曳或按左右方向鍵調整，按兩下或按 Enter 鍵平分',
  },
  en: {
    toolbar: 'Browser controls', back: 'Go back', forward: 'Go forward', reload: 'Reload page', home: 'Site home',
    split: 'Split view', choose: 'Choose second platform', swap: 'Swap panes', single: 'Keep focused pane only',
    left: 'Left pane', right: 'Right pane', focus: 'Focus', switchTo: 'Show', retry: 'Retry loading',
    resize: 'Resize left pane', guide: 'Drag or use arrow keys to resize. Double-click or press Enter to split evenly.',
  },
} satisfies Record<ResolvedUi, Record<string, string>>;

type Props = {
  deck: DeckState;
  ui: ResolvedUi;
  busy: boolean;
  onAction: (action: DeckAction) => void;
};

// Use the shell's logical pixels. Native pages occupy the second row inside the frame strokes.
const gap = 10;
const minimum = 420;
function leftWidth(ratio: number) {
  return `clamp(${minimum}px, calc(${ratio}% - ${gap * ratio / 100}px), calc(100% - ${minimum + gap}px))`;
}

function Divider({ deck, ui, busy, onAction }: Props) {
  const text = labels[ui];
  const drag = useRef<{ id: number; start: number; offset: number } | null>(null);
  const [preview, setPreview] = useState<number | null>(null);
  const clamp = (value: number) => Math.max(1, Math.min(99, Math.round(value)));
  function commit(value: number) {
    if (!busy && value !== deck.ratio) onAction({ kind: 'ratio', value });
  }
  function cancel() {
    drag.current = null;
    setPreview(null);
  }
  function position(event: PointerEvent<HTMLDivElement>) {
    const current = drag.current;
    if (!current || current.id !== event.pointerId) return null;
    const { left, width } = event.currentTarget.parentElement!.getBoundingClientRect();
    if (width <= gap || Math.abs(event.clientX - current.start) < 2) return null;
    return clamp(100 * (event.clientX - left - current.offset) / (width - gap));
  }
  return (
    <>
      <div
        className="deck-divider" data-deck="divider" role="separator" aria-orientation="vertical"
        aria-label={text.resize} aria-description={text.guide} title={text.guide}
        aria-valuemin={1} aria-valuemax={99} aria-valuenow={preview ?? deck.ratio}
        aria-valuetext={`${preview ?? deck.ratio}%`} aria-disabled={busy} tabIndex={busy ? -1 : 0}
        onPointerDown={(event) => {
          if (busy || event.button !== 0 || drag.current) return;
          const offset = event.clientX - event.currentTarget.getBoundingClientRect().left;
          event.currentTarget.setPointerCapture(event.pointerId);
          drag.current = { id: event.pointerId, offset, start: event.clientX };
        }}
        onPointerMove={(event) => {
          if (drag.current?.id === event.pointerId) setPreview(position(event));
        }}
        onPointerUp={(event) => {
          if (drag.current?.id !== event.pointerId) return;
          const value = position(event);
          cancel();
          if (value !== null) commit(value);
        }}
        onLostPointerCapture={cancel} onPointerCancel={cancel} onDoubleClick={() => commit(50)}
        onKeyDown={(event) => {
          if (busy || event.altKey || event.ctrlKey || event.metaKey) return;
          if (event.key === 'Escape') return cancel();
          const width = event.currentTarget.parentElement!.getBoundingClientRect().width - gap;
          const min = width > 0 ? Math.min(50, minimum / width * 100) : 1;
          // Start from the visible divider even when the stored preference is clamped.
          const current = Math.max(min, Math.min(100 - min, deck.ratio));
          const step = event.shiftKey ? 5 : 1;
          const values: Record<string, number> = {
            ArrowLeft: current - step, ArrowRight: current + step, Home: 1, End: 99, Enter: 50,
          };
          if (Object.hasOwn(values, event.key)) {
            event.preventDefault();
            commit(clamp(values[event.key]));
          }
        }}
      />
      {preview !== null && (
        <span
          className="deck-preview"
          aria-hidden="true"
          style={{ '--deck-preview-left': leftWidth(preview) } as CSSProperties}
        >
          <span>{preview}%</span>
        </span>
      )}
    </>
  );
}

const controls = [
  ['back', 'Alt+ArrowLeft', <ArrowLeftIcon />],
  ['forward', 'Alt+ArrowRight', <ArrowLeftIcon />],
  ['reload', 'Control+R', <RefreshIcon size={16} />],
  ['home', 'Alt+Home', <DeckIcon name="home" />],
] as const;

function DeckIcon({ name }: { name: 'home' | 'swap' | 'single' | 'split' }) {
  return (
    <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {name === 'home' && <path d="M3 11 12 3l9 8m-16-1v10h5v-6h4v6h5V10" />}
      {name === 'swap' && <path d="M3 8h17l-4-4m5 12H4l4 4" />}
      {(name === 'single' || name === 'split') && <rect x="3" y="4" width="18" height="16" rx="2" />}
      {name === 'split' && <path d="M12 4v16" />}
    </svg>
  );
}

export function BrowserDeck({ deck, ui, busy, onAction }: Props) {
  const text = labels[ui];
  const t = makeTranslator(ui);
  const [left, right] = deck.panes;
  if (!left) return null;
  const split = deck.split && !!right;
  const divided = split && !deck.collapsed;
  const active = split && deck.focus === 'right' ? right : left;
  const navigation = (
    <div className="deck-nav">
      {controls.map(([kind, shortcut, icon]) => {
        const unavailable = (kind === 'back' && !active.canBack) || (kind === 'forward' && !active.canForward);
        const label = `${text[kind]} · ${SITE_NAMES[active.site]}`;
        const keys = shortcut.replace('Control', 'Ctrl').replace('ArrowLeft', '←').replace('ArrowRight', '→');
        return (
          <button key={kind} type="button" data-deck={kind} aria-keyshortcuts={shortcut}
            aria-label={label} title={`${label} (${keys})`} disabled={busy || unavailable}
            onClick={() => onAction({ kind })}>{icon}</button>
        );
      })}
    </div>
  );
  const layout = split ? (
    <div className="deck-layout">
      {(['swap', 'single'] as const).map((kind) => (
        <button key={kind} type="button" data-deck={kind} aria-label={text[kind]} title={text[kind]}
          disabled={busy} onClick={() => onAction({ kind })}><DeckIcon name={kind} /></button>
      ))}
    </div>
  ) : (
    <label className="deck-choose" title={text.choose}>
      <DeckIcon name="split" />{text.split}<ChevronDownIcon />
      <select data-deck="split" aria-label={text.choose} disabled={busy} value=""
        onChange={(event) => onAction({ kind: 'split', site: event.target.value as SiteId })}>
        <option disabled hidden value="">{text.choose}</option>
        {SITE_ORDER.filter((site) => site !== active.site).map((site) => (
          <option key={site} value={site}>{SITE_NAMES[site]}</option>
        ))}
      </select>
    </label>
  );

  return (
    <section
      className="browser-deck"
      data-layout={divided ? 'divided' : split ? 'split' : 'single'}
      aria-label={text.toolbar}
      aria-busy={busy}
      style={{ '--deck-left-width': leftWidth(deck.ratio) } as CSSProperties}
    >
      {deck.panes.map((pane, index) => {
        const side = index === 0 ? 'left' : 'right';
        const focused = pane === active;
        const loading = pane.phase === 'creating' || pane.phase === 'loading';
        const retryable = !loading && pane.phase !== 'ready';
        const name = SITE_NAMES[pane.site];
        const phase = t(`phase.${pane.phase}`);
        const focus = deck.collapsed && !focused ? text.switchTo : text.focus;
        const label = `${focus} · ${split ? `${text[side]} · ` : ''}${name}`;
        return (
          <div key={side} className="deck-bar" data-side={side} data-focused={focused}>
            {side === 'left' && navigation}
            <button type="button" className="deck-title" data-deck={`focus-${side}`}
              aria-label={label} aria-description={`${pane.host} · ${phase}`} aria-pressed={focused}
              title={`${label} · ${pane.host} · ${phase}`} disabled={busy}
              onClick={() => onAction({ kind: 'focus', site: pane.site })}>
              <span className="deck-status" data-phase={loading ? 'loading' : retryable ? 'warning' : 'ready'} />
              <span className="deck-identity"><strong>{name}</strong><bdi>{pane.host || phase}</bdi></span>
            </button>
            {retryable && (
              <button type="button" className="deck-retry" data-deck={`retry-${side}`} disabled={busy}
                aria-label={`${text.retry} · ${name}`} title={`${phase} · ${text.retry} · ${name}`}
                onClick={() => onAction({ kind: 'retry', site: pane.site })}>
                <RefreshIcon /><span>{text.retry}</span>
              </button>
            )}
            {(!split || side === 'right') && layout}
          </div>
        );
      })}
      <div key={divided ? left.site : active.site} aria-hidden="true" className="deck-frame" data-active={!divided || active === left} />
      {divided && <div key={right.site} aria-hidden="true" className="deck-frame deck-right" data-active={active === right} />}
      {divided && <Divider deck={deck} ui={ui} busy={busy} onAction={onAction} />}
    </section>
  );
}
