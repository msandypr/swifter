<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { pickFileOrFolder } from '$lib/tauri-bridge';
  import { FolderUp, FolderOpen } from 'lucide-svelte';

  let { onSelectPath, isAnalyzing = false }: {
    onSelectPath: (path: string) => void;
    isAnalyzing?: boolean;
  } = $props();

  let isDragging = $state(false);
  let isPicking = $state(false);

  onMount(() => {
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'enter' || event.payload.type === 'over') {
          isDragging = true;
        } else if (event.payload.type === 'drop') {
          isDragging = false;
          const paths = event.payload.paths;
          if (paths && paths.length > 0) {
            onSelectPath(paths[0]);
          }
        } else if (event.payload.type === 'leave') {
          isDragging = false;
        }
      })
      .then((unsub) => {
        unlisten = unsub;
      })
      .catch((err) => {
        console.warn('Native drag-drop listener failed to register:', err);
      });

    return () => {
      if (unlisten) unlisten();
    };
  });

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    isDragging = true;
  }

  function handleDragLeave(e: DragEvent) {
    e.preventDefault();
    isDragging = false;
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    isDragging = false;

    const files = e.dataTransfer?.files;
    if (files && files.length > 0) {
      const file = files[0] as unknown as { path?: string; name: string };
      if (file.path) {
        onSelectPath(file.path);
      }
    }
  }

  async function handleClick() {
    if (isAnalyzing || isPicking) return;
    isPicking = true;
    try {
      const selected = await pickFileOrFolder();
      if (selected) {
        onSelectPath(selected);
      }
    } catch (err) {
      console.warn('Failed to open file picker:', err);
    } finally {
      isPicking = false;
    }
  }
</script>

<button
  type="button"
  onclick={handleClick}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={handleDrop}
  disabled={isAnalyzing || isPicking}
  class="group w-full min-h-[204px] rounded-2xl border border-dashed px-6 py-5 flex flex-col items-center justify-center text-center transition-colors duration-150 disabled:opacity-60
    {isDragging
      ? 'border-zinc-200 bg-white/[0.06]'
      : 'border-white/[0.14] hover:border-white/[0.28] bg-[#161619] hover:bg-[#19191d] active:bg-[#1c1c21]'}"
>
  <div class="flex flex-col items-center gap-3.5 max-w-md">
    <div
      class="w-11 h-11 rounded-2xl border flex items-center justify-center transition-colors
        {isDragging
          ? 'bg-zinc-100 border-zinc-100 text-zinc-950'
          : 'bg-[#202025] border-white/[0.09] text-zinc-100 group-hover:border-white/[0.16]'}"
    >
      {#if isAnalyzing}
        <div class="w-4 h-4 border-2 border-zinc-200 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
      {:else}
        <FolderUp class="w-5 h-5" aria-hidden="true" />
      {/if}
    </div>

    <div class="space-y-1">
      <h2 class="text-[15px] font-semibold text-zinc-100 tracking-tight">
        {#if isAnalyzing}
          Checking your file...
        {:else if isDragging}
          Drop to open
        {:else}
          Drop a Windows app or game here
        {/if}
      </h2>
      <p class="text-xs text-zinc-400 leading-relaxed">
        Drag a file or folder here, or choose one from your Mac.
      </p>
    </div>

    <div class="flex flex-col items-center gap-2.5">
      <span class="inline-flex items-center gap-2 min-h-[38px] px-5 py-2 rounded-xl bg-zinc-100 group-hover:bg-white text-zinc-950 text-xs font-semibold shadow-sm transition-colors">
        <FolderOpen class="w-3.5 h-3.5" aria-hidden="true" />
        <span>{isAnalyzing ? 'Opening...' : 'Choose File or Folder'}</span>
      </span>

      <div class="flex flex-wrap items-center justify-center gap-1.5 text-[11px] text-zinc-300">
        <span class="px-2.5 py-0.5 rounded-full bg-white/[0.04] border border-white/[0.06]">App (.exe)</span>
        <span class="px-2.5 py-0.5 rounded-full bg-white/[0.04] border border-white/[0.06]">Setup Installer</span>
        <span class="px-2.5 py-0.5 rounded-full bg-white/[0.04] border border-white/[0.06]">Game Folder</span>
      </div>
    </div>
  </div>
</button>
