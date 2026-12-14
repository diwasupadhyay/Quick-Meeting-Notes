<script lang="ts">
  let { name }: { name: "settings" | "back" | "close" } = $props();

  const paths = {
    settings: "M2 5h5m4 0h3M2 11h3m4 0h5M9 3v4M7 9v4",
    back: "M10 3 5 8l5 5",
    close: "M4 4l8 8M12 4l-8 8",
  };
</script>

<svg viewBox="0 0 16 16" width="15" height="15" fill="none" aria-hidden="true">
  <path d={paths[name]} stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
</svg>
