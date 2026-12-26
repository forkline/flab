<script lang="ts">
const { path, size = 18 }: { path: string; size?: number } = $props()
</script>

<svg
  aria-hidden="true"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={path} />
</svg>

<style>
  svg {
    flex: none;
  }
</style>
