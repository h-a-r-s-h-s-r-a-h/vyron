<script lang="ts">
  import { Checkbox, TextField } from '$lib/design';
  import type { AlertRule } from '$lib/ipc';
  import { METRICS } from '$lib/metrics';

  interface Props {
    rules: AlertRule[];
    onchange: () => void;
  }

  let { rules = $bindable(), onchange }: Props = $props();

  const FIELDS = [
    ['warn', 'Warning %'],
    ['critical', 'Critical %'],
    ['clear', 'Well below %'],
    ['seconds', 'After seconds'],
  ] as const;

  /** Keeps the limits in order, so that changing one does not need the others changed first. */
  function change(rule: AlertRule, key: (typeof FIELDS)[number][0], value: number) {
    rule[key] = value;
    if (key === 'warn') {
      rule.critical = Math.max(rule.critical, value);
      if (rule.clear >= value) rule.clear = Math.max(0, value - 5);
    } else if (key === 'critical') rule.warn = Math.min(rule.warn, value);
  }
</script>

{#each rules as rule (rule.metric)}
  <div class="rule" role="group" aria-label="Alert for {METRICS[rule.metric]}">
    <Checkbox label={METRICS[rule.metric]} bind:checked={rule.on} {onchange} />
    {#if rule.on && rule.metric !== 'killed'}
      <div class="fields">
        {#each FIELDS as [key, label] (key)}
          <TextField
            {label}
            type="number"
            min={0}
            max={key === 'seconds' ? 3600 : 100}
            value={String(rule[key])}
            onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
              const value = event.currentTarget.valueAsNumber;
              if (Number.isInteger(value) && value >= 0) change(rule, key, value);
              onchange();
            }}
          />
        {/each}
      </div>
    {/if}
  </div>
{/each}

<style>
  .fields {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--s-2);
    padding-left: 28px;
  }
</style>
