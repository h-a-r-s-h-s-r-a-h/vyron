import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import ConfirmDialog from './ConfirmDialog.svelte';

function open(extra: { requireText?: string } = {}) {
  const onconfirm = vi.fn();
  const oncancel = vi.fn();
  render(ConfirmDialog, {
    open: true,
    title: 'Delete container api-1 on prod-eu?',
    message: 'This cannot be undone.',
    confirmLabel: 'Delete',
    destructive: true,
    onconfirm,
    oncancel,
    ...extra,
  });
  return { onconfirm, oncancel };
}

describe('ConfirmDialog', () => {
  it('focuses the safe choice, so Enter does not delete anything', async () => {
    const { onconfirm, oncancel } = open();
    const cancel = screen.getByRole('button', { name: 'Cancel' });
    await vi.waitFor(() => expect(cancel).toHaveFocus());
    await userEvent.keyboard('{Enter}');
    expect(oncancel).toHaveBeenCalledOnce();
    expect(onconfirm).not.toHaveBeenCalled();
  });

  it('stays locked until the exact name is typed', async () => {
    const { onconfirm } = open({ requireText: 'api-1' });
    const action = screen.getByRole('button', { name: 'Delete' });
    const field = screen.getByLabelText('Confirmation text');
    expect(action).toBeDisabled();
    await userEvent.type(field, 'api-');
    expect(action).toBeDisabled();
    await userEvent.type(field, '1');
    expect(action).toBeEnabled();
    await userEvent.click(action);
    expect(onconfirm).toHaveBeenCalledOnce();
  });
});
