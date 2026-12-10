<script lang="ts">
  import type { ComponentType } from "svelte";

  // The banner over every section: the image of the builder across the whole top of
  // the window, under its buttons, as on the cover. It moves the window.
  export let title: string;
  export let icon: ComponentType;
</script>

<div
  class="shrink-0 px-7 pt-6 pb-5 border-b border-border"
  style="background: linear-gradient(rgba(20, 20, 22, 0.62), rgba(20, 20, 22, 0.9)),
    url('/assets/hero/iso-builder-background.jpg'); background-size: cover; background-position: center;"
  data-tauri-drag-region
>
  <div class="flex items-center gap-3.5" data-tauri-drag-region>
    <div class="w-[40px] h-[40px] rounded-lg grid place-items-center bg-white/15 text-white shrink-0">
      <svelte:component this={icon} size={21} />
    </div>
    <h2 class="text-[1.35rem] font-bold text-white" data-tauri-drag-region>{title}</h2>
  </div>
</div>
