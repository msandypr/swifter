<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { pickFileOrFolder } from '$lib/tauri-bridge';
  import { Upload, FolderOpen } from 'lucide-svelte';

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

<div class="w-full rounded-2xl border border-white/[0.09] bg-[#18181b] p-1.5 shadow-lg shadow-black/40">
  <button
    type="button"
    onclick={handleClick}
    ondragover={handleDragOver}
    ondragleave={handleDragLeave}
    ondrop={handleDrop}
    disabled={isAnalyzing || isPicking}
    class="w-full min-h-[172px] rounded-xl border border-dashed px-6 py-5 flex flex-col items-center justify-center text-center transition-colors duration-150 disabled:opacity-60
      {isDragging
        ? 'border-zinc-300 bg-white/[0.06]'
        : 'border-white/[0.15] hover:border-white/[0.28] bg-[#121214] hover:bg-[#141417] active:bg-[#17171b]'}"
  >
    <div class="flex flex-col items-center space-y-3 max-w-lg">
      <div class="w-10 h-10 rounded-xl bg-[#1c1c20] border border-white/[0.1] flex items-center justify-center text-zinc-100">
        {#if isAnalyzing}
          <div class="w-4 h-4 border-2 border-zinc-200 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
        {:else}
          <Upload class="w-4 h-4 text-zinc-200" aria-hidden="true" />
        {/if}
      </div>

      <div class="space-y-1">
        <h2 class="text-sm font-semibold text-zinc-100 tracking-tight">
          {isAnalyzing ? 'Inspecting executable...' : 'Drop a Windows app or installer'}
        </h2>
        <p class="text-xs text-zinc-400 leading-relaxed">
          Package Windows .exe files, game folders, or installers into a Mac .app.
        </p>
      </div>

      <div class="pt-0.5 flex flex-col items-center gap-2">
        <span class="inline-flex items-center gap-2 min-h-[36px] px-4 py-1.5 rounded-lg bg-zinc-100 text-zinc-950 text-xs font-semibold">
          <FolderOpen class="w-3.5 h-3.5" aria-hidden="true" />
          <span>{isAnalyzing ? 'Analyzing...' : 'Choose from Finder'}</span>
        </span>
        <span class="font-mono text-[11px] text-zinc-400">
          .exe · Game Folder · Setup Installer
        </span>
      </div>
    </div>
  </button>
</div>
