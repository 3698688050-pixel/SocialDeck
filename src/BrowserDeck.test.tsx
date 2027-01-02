import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { BrowserDeck } from './BrowserDeck';
import type { DeckState } from './model';

const deck: DeckState = {
  split: true, collapsed: false, focus: 'right', ratio: 50,
  panes: [
    { site: 'whatsapp', host: 'web.whatsapp.com', phase: 'ready', canBack: true, canForward: false },
    { site: 'x', host: 'x.com', phase: 'ready', canBack: false, canForward: true },
  ],
};

describe('BrowserDeck', () => {
  it('offers the other platforms in a native select and does not focus a pane on render', () => {
    const onAction = vi.fn();
    const single: DeckState = { ...deck, split: false, focus: 'left', panes: [deck.panes[0]] };
    render(<BrowserDeck deck={single} ui="zhHans" busy={false} onAction={onAction} />);
    const select = screen.getByRole('combobox', { name: '选择第二个平台' });
    expect(within(select).getAllByRole('option').map((item) => item.textContent)).toEqual(['X', 'Instagram', 'Telegram', 'Muse']);
    expect(screen.queryByRole('separator')).toBeNull();
    expect(screen.queryByRole('button', { name: 'WhatsApp' })).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.change(select, { target: { value: 'telegram' } });
    expect(onAction).toHaveBeenCalledExactlyOnceWith({ kind: 'split', site: 'telegram' });
  });

  it('uses the focused history and changes focus only on explicit activation', () => {
    const onAction = vi.fn();
    const { rerender } = render(<BrowserDeck deck={deck} ui="en" busy={false} onAction={onAction} />);
    expect(screen.getByText('web.whatsapp.com')).toBeVisible();
    expect(screen.getByText('x.com')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Go back · X' })).toBeDisabled();
    const title = screen.getByRole('button', { name: /Focus · Left pane/ });
    title.focus();
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Go forward · X' }));
    fireEvent.click(screen.getByRole('button', { name: 'Reload page · X' }));
    fireEvent.click(screen.getByRole('button', { name: 'Site home · X' }));
    fireEvent.click(title);
    rerender(<BrowserDeck deck={{ ...deck, focus: 'left' }} ui="en" busy={false} onAction={onAction} />);
    expect(title).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Go forward · WhatsApp' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Go back · WhatsApp' }));
    fireEvent.click(screen.getByRole('button', { name: 'Swap panes' }));
    fireEvent.click(screen.getByRole('button', { name: 'Keep focused pane only' }));
    expect(onAction.mock.calls.flat()).toEqual([
      { kind: 'forward' }, { kind: 'reload' }, { kind: 'home' }, { kind: 'focus', site: 'whatsapp' },
      { kind: 'back' }, { kind: 'swap' }, { kind: 'single' },
    ]);
  });

  it('keeps both titles when collapsed and retries only the affected platform', () => {
    const onAction = vi.fn();
    const collapsed: DeckState = {
      ...deck, collapsed: true, panes: [{ ...deck.panes[0], phase: 'failed' }, deck.panes[1]],
    };
    const { rerender } = render(<BrowserDeck deck={collapsed} ui="zhHant" busy={false} onAction={onAction} />);
    expect(screen.queryByRole('separator')).toBeNull();
    expect(screen.getByRole('button', { name: /聚焦 · 右欄/ })).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(screen.getByRole('button', { name: '重試載入 · WhatsApp' }));
    fireEvent.click(screen.getByRole('button', { name: '切換顯示 · 左欄 · WhatsApp' }));
    expect(onAction.mock.calls.flat()).toEqual([{ kind: 'retry', site: 'whatsapp' }, { kind: 'focus', site: 'whatsapp' }]);
    rerender(<BrowserDeck deck={collapsed} ui="zhHant" busy onAction={onAction} />);
    for (const button of screen.getAllByRole('button')) expect(button).toBeDisabled();
  });

  it('captures the pointer, previews without saving and commits once relative to the content area', () => {
    const onAction = vi.fn();
    render(<BrowserDeck deck={deck} ui="en" busy={false} onAction={onAction} />);
    const divider = screen.getByRole('separator');
    const capture = vi.fn();
    divider.setPointerCapture = capture;
    divider.parentElement!.getBoundingClientRect = () => new DOMRect(112, 0, 1210, 800);
    divider.getBoundingClientRect = () => new DOMRect(712, 0, 10, 800);
    fireEvent.pointerDown(divider, { pointerId: 4, clientX: 717, button: 0 });
    expect(capture).toHaveBeenCalledWith(4);
    fireEvent.pointerMove(divider, { pointerId: 4, clientX: 837 });
    expect(divider).toHaveAttribute('aria-valuenow', '60');
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.pointerUp(divider, { pointerId: 4, clientX: 837 });
    fireEvent.pointerDown(divider, { pointerId: 5, clientX: 717, button: 0 });
    fireEvent.pointerCancel(divider, { pointerId: 5 });
    fireEvent.pointerUp(divider, { pointerId: 5, clientX: 537 });
    expect(onAction).toHaveBeenCalledExactlyOnceWith({ kind: 'ratio', value: 60 });
  });

  it('moves from the visible minimum with the keyboard and prevents adjustment while busy', () => {
    const onAction = vi.fn();
    const narrow = { ...deck, ratio: 1 };
    const { rerender } = render(<BrowserDeck deck={narrow} ui="en" busy={false} onAction={onAction} />);
    const divider = screen.getByRole('separator');
    divider.parentElement!.getBoundingClientRect = () => new DOMRect(112, 0, 1010, 800);
    fireEvent.keyDown(divider, { key: 'ArrowRight' });
    fireEvent.keyDown(divider, { key: 'Enter' });
    fireEvent.keyDown(divider, { key: 'ArrowLeft', altKey: true });
    rerender(<BrowserDeck deck={narrow} ui="en" busy onAction={onAction} />);
    fireEvent.keyDown(divider, { key: 'ArrowRight' });
    fireEvent.doubleClick(divider);
    expect(onAction.mock.calls.flat()).toEqual([{ kind: 'ratio', value: 43 }, { kind: 'ratio', value: 50 }]);
  });
});

it('labels both sides of a collapsed pair, including the actual focused frame', () => {
  const { container, rerender } = render(
    <BrowserDeck deck={{ ...deck, collapsed: true }} ui="en" busy={false} onAction={vi.fn()} />,
  );
  expect(Array.from(container.querySelectorAll('.pane-mark'), n => n.textContent)).toEqual(['L', 'R']);
  expect(container.querySelector('.deck-frame[data-active=true]')).toHaveAttribute('data-side', 'right');
  expect(container.querySelector('.deck-preview')).toBeNull();
  rerender(<BrowserDeck deck={{ ...deck, ratio: 55 }} ui="zhHant" busy={false} onAction={vi.fn()} />);
  expect(screen.getByRole('separator')).toHaveAttribute('aria-valuetext', '左欄 55% · 右欄 45%');
  expect(container.querySelector('.deck-preview')).toHaveTextContent('55% · 45%');
  expect(container.querySelectorAll('.deck-frame')).toHaveLength(2);
});
