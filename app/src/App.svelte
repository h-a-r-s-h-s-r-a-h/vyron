<script lang="ts">
  import AppShell from '$features/shell/AppShell.svelte';
  import VaultGate from '$features/vault/VaultGate.svelte';
</script>

<VaultGate>
  <AppShell />
</VaultGate>
