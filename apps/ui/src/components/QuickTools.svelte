<script lang="ts">
  import { onMount } from 'svelte';
  import {
    listInstalledApps,
    launchWineTool,
    killPrefixProcesses,
    openPrefixTerminal,
    getAppLog,
    openLogInEditor,
    clearAppLog,
    type InstalledAppInfo
  } from '$lib/tauri-bridge';
  import {
    Wrench,
    Sliders,
    Database,
    Activity,
    Terminal,
    FileText,
    SquarePower,
    ChevronDown,
    X,
    Copy,
    Check,
    ExternalLink,
    RefreshCw
  } from 'lucide-svelte';

  let { runtimeInstalled = false }: { runtimeInstalled?: boolean } = $props();

  let apps = $state<InstalledAppInfo[]>([]);
  let selectedBundle = $state('__shared__');
  let isToolRunning = $state(false);
  let toolStatusMsg = $state('');
  let toolIsError = $state(false);

  // Diagnostic Log Modal state
  let isLogModalOpen = $state(false);
  let logContent = $state('');
  let isLogLoading = $state(false);
  let isLogCopied = $state(false);

  const selectedLabel = $derived(
    selectedBundle === '__shared__'
      ? 'Default (Shared)'
      : apps.find((a) => a.bundle_path === selectedBundle)?.name || 'Selected App'
  );

  async function refreshApps() {
    try {
      const loaded = await listInstalledApps();
      apps = loaded;
      if (selectedBundle !== '__shared__' && !loaded.some((a) => a.bundle_path === selectedBundle)) {
        selectedBundle = loaded.length > 0 ? loaded[0].bundle_path : '__shared__';
      } else if (selectedBundle === '__shared__' && loaded.length > 0) {
        selectedBundle = loaded[0].bundle_path;
      }
    } catch {
      // Keep Shared Runtime fallback
    }
  }

  onMount(() => {
    refreshApps();
  });

  function setStatus(msg: string, isErr = false) {
    toolStatusMsg = msg;
    toolIsError = isErr;
    if (!isErr) {
      setTimeout(() => {
        if (toolStatusMsg === msg) toolStatusMsg = '';
      }, 3500);
    }
  }

  async function handleWineTool(tool: 'winecfg' | 'regedit' | 'taskmgr') {
    isToolRunning = true;
    setStatus(`Launching ${tool}...`);
    try {
      await launchWineTool(selectedBundle, tool);
      setStatus(`${tool} opened`);
    } catch (err: unknown) {
      setStatus(err instanceof Error ? err.message : String(err), true);
    } finally {
      isToolRunning = false;
    }
  }

  async function handleTerminal() {
    isToolRunning = true;
    setStatus('Opening Terminal...');
    try {
      await openPrefixTerminal(selectedBundle);
      setStatus('Terminal opened');
    } catch (err: unknown) {
      setStatus(err instanceof Error ? err.message : String(err), true);
    } finally {
      isToolRunning = false;
    }
  }

  async function handleKill() {
    isToolRunning = true;
    setStatus('Stopping prefix...');
    try {
      const msg = await killPrefixProcesses(selectedBundle);
      setStatus(msg || 'Processes stopped');
    } catch (err: unknown) {
      setStatus(err instanceof Error ? err.message : String(err), true);
    } finally {
      isToolRunning = false;
    }
  }

  async function handleOpenLogs() {
    isLogModalOpen = true;
    isLogLoading = true;
    isLogCopied = false;
    try {
      logContent = await getAppLog(selectedBundle);
    } catch (err: unknown) {
      logContent = `Failed to load log: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      isLogLoading = false;
    }
  }

  async function handleCopyLog() {
    if (!logContent) return;
    try {
      await navigator.clipboard.writeText(logContent);
      isLogCopied = true;
      setTimeout(() => {
        isLogCopied = false;
      }, 2000);
    } catch {
      // Clipboard unavailable
    }
  }

  async function handleOpenInEditor() {
    try {
      await openLogInEditor(selectedBundle);
    } catch (err: unknown) {
      logContent += `\nError opening in editor: ${err instanceof Error ? err.message : String(err)}`;
    }
  }

  async function handleClearLog() {
    try {
      await clearAppLog(selectedBundle);
      logContent = '=== Diagnostic log cleared ===';
    } catch (err: unknown) {
      logContent += `\nError clearing log: ${err instanceof Error ? err.message : String(err)}`;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isLogModalOpen) {
      isLogModalOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<section aria-label="Quick Tools" class="w-full text-zinc-300">
  <div class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
    <div class="px-4 py-2 border-b border-white/[0.06] flex items-center justify-between gap-3">
      <div class="flex items-center gap-2 min-w-0">
        <Wrench class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
        <h3 class="text-xs font-semibold text-zinc-200 shrink-0">Quick tools</h3>
        {#if toolStatusMsg}
          <span class="text-[11px] font-mono truncate {toolIsError ? 'text-rose-300' : 'text-emerald-300'}">
            {toolStatusMsg}
          </span>
        {/if}
      </div>

      <div class="relative shrink-0">
        <select
          bind:value={selectedBundle}
          aria-label="Target app or shared space"
          class="h-7 pl-2.5 pr-7 rounded-lg bg-[#111113] border border-white/[0.1] text-[11px] font-medium text-zinc-200 appearance-none cursor-pointer focus:border-white/[0.25]"
        >
          {#each apps as app}
            <option value={app.bundle_path} class="bg-zinc-900 text-zinc-100">{app.name}</option>
          {/each}
          <option value="__shared__" class="bg-zinc-900 text-zinc-100">Default (Shared)</option>
        </select>
        <ChevronDown class="w-3 h-3 text-zinc-400 pointer-events-none absolute right-2 top-1/2 -translate-y-1/2" aria-hidden="true" />
      </div>
    </div>

    <div class="px-4 py-2.5 flex flex-wrap items-center gap-2 text-xs">
      <button
        type="button"
        title="Open Wine Settings (display, audio, Windows version)"
        disabled={isToolRunning || !runtimeInstalled}
        onclick={() => handleWineTool('winecfg')}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-200 text-[11px] font-medium whitespace-nowrap transition-colors disabled:opacity-40"
      >
        <Sliders class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
        <span>Config</span>
      </button>

      <button
        type="button"
        title="Open Windows Registry Editor"
        disabled={isToolRunning || !runtimeInstalled}
        onclick={() => handleWineTool('regedit')}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-200 text-[11px] font-medium whitespace-nowrap transition-colors disabled:opacity-40"
      >
        <Database class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
        <span>Registry</span>
      </button>

      <button
        type="button"
        title="Open Windows Task Manager"
        disabled={isToolRunning || !runtimeInstalled}
        onclick={() => handleWineTool('taskmgr')}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-200 text-[11px] font-medium whitespace-nowrap transition-colors disabled:opacity-40"
      >
        <Activity class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
        <span>Task Manager</span>
      </button>

      <button
        type="button"
        title="Open Terminal inside this app environment"
        disabled={isToolRunning || !runtimeInstalled}
        onclick={handleTerminal}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-200 text-[11px] font-medium whitespace-nowrap transition-colors disabled:opacity-40"
      >
        <Terminal class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
        <span>Terminal</span>
      </button>

      <button
        type="button"
        title="View recent run logs"
        onclick={handleOpenLogs}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-200 text-[11px] font-medium whitespace-nowrap transition-colors"
      >
        <FileText class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
        <span>Logs</span>
      </button>

      <button
        type="button"
        title="Stop all running background Windows processes"
        disabled={isToolRunning}
        onclick={handleKill}
        class="flex-1 min-w-fit flex items-center justify-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/25 text-rose-300 text-[11px] font-medium whitespace-nowrap transition-colors disabled:opacity-40"
      >
        <SquarePower class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
        <span>Force Stop</span>
      </button>
    </div>
  </div>
</section>

{#if isLogModalOpen}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md"
    onclick={(e) => { if (e.target === e.currentTarget) isLogModalOpen = false; }}
    role="presentation"
  >
    <div
      class="w-full max-w-2xl max-h-[85vh] glass-panel rounded-2xl p-6 shadow-2xl border border-zinc-800 flex flex-col"
      role="dialog"
      aria-labelledby="quicktools-log-title"
      aria-modal="true"
    >
      <div class="flex items-center justify-between pb-3.5 border-b border-zinc-800 shrink-0">
        <div class="flex items-center gap-3">
          <div class="w-9 h-9 rounded-xl bg-zinc-800 border border-zinc-700 flex items-center justify-center text-zinc-200 shrink-0">
            <FileText class="w-4 h-4" aria-hidden="true" />
          </div>
          <div>
            <h3 id="quicktools-log-title" class="text-sm font-semibold text-zinc-100">
              Diagnostic Logs: {selectedLabel}
            </h3>
            <p class="text-xs text-zinc-400 font-mono">last_run.log</p>
          </div>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={handleCopyLog}
            disabled={isLogLoading || !logContent}
            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-xs font-medium border border-zinc-700 transition-colors disabled:opacity-50"
          >
            {#if isLogCopied}
              <Check class="w-3.5 h-3.5 text-emerald-400" aria-hidden="true" />
              <span class="text-emerald-400 font-medium">Copied</span>
            {:else}
              <Copy class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>Copy</span>
            {/if}
          </button>

          <button
            type="button"
            onclick={handleOpenInEditor}
            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-xs font-medium border border-zinc-700 transition-colors"
          >
            <ExternalLink class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
            <span>Editor</span>
          </button>

          <button
            type="button"
            onclick={() => (isLogModalOpen = false)}
            aria-label="Close logs"
            class="p-1.5 text-zinc-400 hover:text-zinc-200 rounded-lg hover:bg-zinc-800 transition-colors"
          >
            <X class="w-4 h-4" aria-hidden="true" />
          </button>
        </div>
      </div>

      <div class="flex-1 min-h-0 overflow-y-auto my-4 p-4 rounded-xl bg-zinc-950/90 border border-zinc-800 text-zinc-300 font-mono text-[11px] leading-relaxed whitespace-pre-wrap select-text overscroll-contain">
        {#if isLogLoading}
          <div class="flex items-center justify-center p-8 text-zinc-400 gap-2">
            <RefreshCw class="w-4 h-4 animate-spin" aria-hidden="true" />
            <span>Reading diagnostic log...</span>
          </div>
        {:else}
          {logContent}
        {/if}
      </div>

      <div class="shrink-0 pt-3 border-t border-zinc-800 flex items-center justify-between">
        <button
          type="button"
          onclick={handleClearLog}
          disabled={isLogLoading || !logContent}
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-rose-300 hover:text-rose-200 bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/20 text-xs font-medium transition-colors disabled:opacity-50"
        >
          <span>Clear Log</span>
        </button>

        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={handleOpenLogs}
            disabled={isLogLoading}
            class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-zinc-200 text-xs font-medium border border-zinc-700 transition-colors"
          >
            <RefreshCw class="w-3.5 h-3.5 {isLogLoading ? 'animate-spin' : ''}" aria-hidden="true" />
            <span>Refresh</span>
          </button>

          <button
            type="button"
            onclick={() => (isLogModalOpen = false)}
            class="px-5 py-1.5 rounded-lg bg-zinc-100 hover:bg-white text-zinc-950 font-semibold text-xs transition-colors"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
