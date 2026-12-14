<script lang="ts">
  let { name }: { name: "settings" | "sync" | "check" | "folder" } = $props();

  const paths = {
    settings:
      "M2 4.5h6.5m4 0H14M2 11.5h1.5m4 0H14M10.5 2.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4M5.5 9.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
    sync: "M13 8a5 5 0 0 1-8.700 3.400M3 8a5 5 0 0 1 8.700-3.400M11.900 2v2.800H9.100M4.100 14v-2.800h2.800",
    check: "M3 8.500l3.200 3L13 5",
    folder: "M2 4.500a1 1 0 0 1 1-1h3.200l1.500 1.700H13a1 1 0 0 1 1 1v5.800a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z",
  };
</script>

<svg viewBox="0 0 16 16" width="15" height="15" fill="none" aria-hidden="true">
  <path d={paths[name]} stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
</svg>
