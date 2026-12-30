/**
 * Every failure from the core arrives in one shape: { code, message, hint, detail }.
 * `message` says what went wrong, `hint` what the user can do, `detail` is technical text.
 */
export interface IpcErrorShape {
  code: string;
  message: string;
  hint?: string | undefined;
  detail?: string | undefined;
}

export class IpcError extends Error {
  readonly code: string;
  readonly hint: string | undefined;
  readonly detail: string | undefined;

  constructor(shape: IpcErrorShape) {
    super(shape.message);
    this.name = 'IpcError';
    this.code = shape.code;
    this.hint = shape.hint;
    this.detail = shape.detail;
  }
}

function isShape(value: unknown): value is IpcErrorShape {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate['code'] === 'string' && typeof candidate['message'] === 'string';
}

/** Turns whatever a failed call threw into an `IpcError`. Unknown shapes become `internal`. */
export function toIpcError(thrown: unknown): IpcError {
  if (thrown instanceof IpcError) return thrown;
  if (isShape(thrown)) return new IpcError(thrown);
  const detail = thrown instanceof Error ? thrown.message : String(thrown);
  return new IpcError({
    code: 'internal',
    message: 'Something went wrong inside VYRON.',
    hint: 'Try again. If it keeps happening, restart the app.',
    detail,
  });
}
