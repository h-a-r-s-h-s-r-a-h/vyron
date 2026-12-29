<script lang="ts">
  import markUrl from '$brand/vyron-mark.svg';

  interface Props {
    /** Height in pixels. The mark is 680 by 294 units, so the width follows. */
    height?: number;
  }

  let { height = 20 }: Props = $props();
  const RATIO = 680 / 294;
</script>

<!-- Decorative: the product name is always present as text next to it or in the window title. -->
<img src={markUrl} alt="" width={Math.round(height * RATIO)} {height} draggable="false" />
