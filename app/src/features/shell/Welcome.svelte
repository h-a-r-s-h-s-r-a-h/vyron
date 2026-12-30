<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';

  import logoUrl from '$brand/vyron-logo-small.png';
  import { Button } from '$lib/design';
  import { servers } from '$lib/stores/servers.svelte';
</script>

<!-- First run: the owner's logo, one sentence, one action. -->
<div class="welcome">
  <img class="logo" src={logoUrl} alt="VYRON" width="384" height="256" draggable="false" />
  <h1>Add your first server to get started.</h1>
  <p>
    VYRON connects over SSH. Nothing is installed on the server, and everything you save stays on
    this computer.
  </p>
  <Button variant="brand" size="lg" onclick={() => servers.add()}>
    <Plus size={16} /> Add server
  </Button>
  <Button variant="ghost" onclick={() => (servers.importing = true)}>
    Import from your SSH configuration
  </Button>
</div>

<style>
  .welcome {
    display: grid;
    justify-items: center;
    align-content: safe center;
    gap: var(--s-3);
    height: 100%;
    min-height: 0;
    padding: var(--s-6);
    overflow: auto;
    text-align: center;
  }
  .logo {
    width: min(384px, 60vw);
    height: auto;
    /* The picture has its own dark background; fade its edges into the app background. */
    mask-image: radial-gradient(ellipse 50% 50% at center, black 62%, transparent 100%);
  }
  /* Short main area (small window with the dock open): the action matters more than the picture. */
  @container main (max-height: 420px) {
    .logo {
      display: none;
    }
  }
  h1 {
    font-size: var(--fs-20);
  }
  p {
    max-width: 56ch;
    margin-bottom: var(--s-3);
    color: var(--text-1);
    font-size: var(--fs-14);
  }
</style>
