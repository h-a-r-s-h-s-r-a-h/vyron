<script lang="ts">
  interface Props {
    label: string;
    checked: boolean;
    disabled?: boolean;
    onchange?: () => void;
  }

  let { label, checked = $bindable(), disabled = false, onchange }: Props = $props();
</script>

<label class={{ disabled }}>
  <input type="checkbox" bind:checked {disabled} {onchange} />
  <span>{label}</span>
</label>

<style>
  label {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--hit);
  }
  .disabled {
    opacity: 0.5;
  }
  input {
    width: 16px;
    height: 16px;
    margin: 0;
    flex: none;
    appearance: none;
    border: 1px solid var(--text-2);
    border-radius: 4px;
    background: var(--bg-2);
  }
  input:checked {
    border-color: var(--accent);
    background: var(--accent)
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='none' stroke='white' stroke-width='2'%3E%3Cpath d='M3.5 8.5l3 3 6-7'/%3E%3C/svg%3E")
      center / 14px no-repeat;
  }
</style>
