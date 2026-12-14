<script lang="ts">
  let { name }: { name: "settings" | "back" | "close" } = $props();

  const paths = {
    settings:
      "M2 4.5h6.5m4 0H14M2 11.5h1.5m4 0H14M10.5 2.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4M5.5 9.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
    back: "M10 3 5 8l5 5",
    close: "M4 4l8 8M12 4l-8 8",
  };
</script>

<svg viewBox="0 0 16 16" width="15" height="15" fill="none" aria-hidden="true">
  <path d={paths[name]} stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
</svg>
