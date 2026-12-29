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
    accent-color: var(--accent);
  }
</style>
