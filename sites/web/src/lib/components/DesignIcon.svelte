<script lang="ts">
  let { name, size = 20 }: { name: string; size?: number } = $props();
</script>
<span class="design-icon" style:width={`${size}px`} style:height={`${size}px`} aria-hidden="true">
  <img src={`/design/search/${name}.svg`} alt="" />
</span>
<style>
  .design-icon { display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }
  img { flex-shrink: 0; max-width: 100%; max-height: 100%; }
</style>
