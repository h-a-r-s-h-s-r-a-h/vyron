<script lang="ts">
  import { connectionLabel, type ConnectionState } from '../types';

  interface Props {
    state: ConnectionState;
  }

  let { state }: Props = $props();
</script>

<!-- Colour is never the only signal: the state is also in the text, and each state has its own shape. -->
<span class={['dot', state]} role="img" aria-label={connectionLabel(state)}></span>

<style>
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: var(--r-round);
    background: var(--text-2);
  }
  .disconnected {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--text-2);
  }
  .connected {
    background: var(--ok);
  }
  .connecting,
  .reconnecting {
    background: var(--warn);
    animation: pulse 1s var(--ease) infinite alternate;
  }
  .failed {
    border-radius: 2px;
    background: var(--danger);
  }
  @keyframes pulse {
    to {
      opacity: 0.35;
    }
  }
</style>
