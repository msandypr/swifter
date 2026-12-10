<script lang="ts">
  import {
    removeAllRuntimes,
    openSharedDriveC,
    openPrefixesDir,
    type RuntimeStatus
  } from '$lib/tauri-bridge';
  import {
    CheckCircle2,
    Cpu,
    Download,
    FolderArchive,
    HardDrive,
    Layers,
    Monitor,
    Package,
    RefreshCw,
    Trash2,
    Type,
    Wine,
    Wrench,
    XCircle
  } from 'lucide-svelte';

  let {
    runtimeStatus,
    onInstallRequest,
    onInstallEnginesRequest,
    onInstallVcRedistRequest,
    onSyncFontsRequest,
    onRemoveRequest,
    onRefresh
  }: {
    runtimeStatus: RuntimeStatus | null;
    onInstallRequest: () => void;
    onInstallEnginesRequest?: () => void;
    onInstallVcRedistRequest?: () => void;
    onSyncFontsRequest?: () => void;
    onRemoveRequest: () => void;
    onRefresh: () => void;
  } = $props();

  let isRefreshing = $state(false);
  let isConfirmRemoveAllOpen = $state(false);
  let isRemovingAll = $state(false);
  let removeAllMsg = $state('');

  const engineItems = $derived([
    {
      name: 'DXVK',
      detail: 'DirectX 9-11 via Vulkan',
      ready: Boolean(runtimeStatus?.has_dxvk),
      icon: Layers
    },
    {
      name: 'Apple D3DMetal',
      detail: 'DirectX 11/12 (GPTK)',
      ready: Boolean(runtimeStatus?.has_d3dmetal),
      icon: Cpu
    },
    {
      name: 'WineMetalGL',
      detail: 'OpenGL 1.0-4.6 via Metal',
      ready: Boolean(runtimeStatus?.has_winemetalgl),
      icon: Monitor
    }
  ]);

  async function handleRefreshClick() {
    isRefreshing = true;
    await onRefresh();
    setTimeout(() => {
      isRefreshing = false;
    }, 400);
  }

  async function handleConfirmRemoveAll() {
    isRemovingAll = true;
    removeAllMsg = '';
    try {
      await removeAllRuntimes();
      isConfirmRemoveAllOpen = false;
      removeAllMsg = 'All runtimes and shared caches removed.';
      await onRefresh();
    } catch (err: unknown) {
      removeAllMsg = err instanceof Error ? err.message : String(err);
    } finally {
      isRemovingAll = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isConfirmRemoveAllOpen && !isRemovingAll) {
      isConfirmRemoveAllOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="w-full flex flex-col space-y-4 pb-6 text-zinc-300">
  <!-- Compact Action Row -->
  <div class="flex items-center justify-between gap-3">
    <p class="text-xs text-zinc-400">
      Manage Wine runtime, graphics engines, and shared storage.
    </p>

    <button
      type="button"
      onclick={handleRefreshClick}
      disabled={isRefreshing}
      class="inline-flex items-center gap-1.5 min-h-[32px] px-2.5 py-1 rounded-lg border border-white/[0.08] bg-[#161618] hover:bg-white/[0.07] text-xs font-medium text-zinc-200 transition-colors disabled:opacity-50"
    >
      <RefreshCw class="w-3 h-3 {isRefreshing ? 'animate-spin' : ''}" aria-hidden="true" />
      <span>Refresh</span>
    </button>
  </div>

  {#if removeAllMsg}
    <div class="p-3 rounded-xl bg-[#18181b] border border-white/[0.09] text-xs text-zinc-200">
      {removeAllMsg}
    </div>
  {/if}

  <div class="space-y-4">
    <!-- Wine Runtime -->
    <section class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
      <div class="px-4 py-2.5 border-b border-white/[0.06] flex items-center justify-between gap-2">
        <h3 class="inline-flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Wine class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Wine Runtime</span>
        </h3>
        {#if runtimeStatus?.is_installed}
          <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-emerald-500/10 text-emerald-300 border border-emerald-500/20">
            <CheckCircle2 class="w-3 h-3" aria-hidden="true" />
            <span>Installed</span>
          </span>
        {:else}
          <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-rose-500/10 text-rose-300 border border-rose-500/20">
            <XCircle class="w-3 h-3" aria-hidden="true" />
            <span>Not Installed</span>
          </span>
        {/if}
      </div>

      <div class="p-4">
        {#if runtimeStatus?.is_installed}
          <div class="flex items-center justify-between gap-3">
            <div class="min-w-0 space-y-0.5">
              <div class="text-xs font-medium text-zinc-100">
                {runtimeStatus.runtime_name || 'Wine Runtime'}
              </div>
              <div class="truncate text-[11px] text-zinc-400 font-mono" title={runtimeStatus.runtime_path || ''}>
                {runtimeStatus.runtime_path || '-'}
              </div>
            </div>
            {#if runtimeStatus.runtime_path?.includes('/Swifter/runtimes/wine')}
              <button
                type="button"
                onclick={onRemoveRequest}
                class="inline-flex items-center gap-1.5 min-h-[34px] px-2.5 py-1.5 rounded-lg text-xs font-medium text-rose-300 hover:text-rose-200 hover:bg-rose-500/10 border border-rose-500/25 transition-colors shrink-0"
              >
                <Trash2 class="w-3.5 h-3.5" aria-hidden="true" />
                <span>Remove</span>
              </button>
            {/if}
          </div>
        {:else}
          <div class="space-y-2.5">
            <p class="text-xs text-zinc-400">
              Wine is required to run Windows executables and games on macOS.
            </p>
            <div class="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onclick={onInstallRequest}
                class="inline-flex items-center gap-1.5 min-h-[34px] px-3 py-1.5 rounded-lg bg-zinc-100 hover:bg-white text-zinc-950 font-semibold text-xs transition-colors"
              >
                <Download class="w-3.5 h-3.5" aria-hidden="true" />
                <span>Install Runtime (~182 MB)</span>
              </button>
              <span class="text-xs text-zinc-400">or</span>
              <code class="px-2 py-1 rounded-md bg-[#111113] border border-white/[0.08] text-[11px] text-zinc-300 font-mono select-all">
                brew install --cask wine-stable
              </code>
            </div>
          </div>
        {/if}
      </div>
    </section>

    <!-- Graphics Engines -->
    <section class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
      <div class="px-4 py-2.5 border-b border-white/[0.06] flex items-center justify-between gap-2">
        <h3 class="inline-flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Layers class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Graphics Engines</span>
        </h3>
        {#if runtimeStatus?.is_installed && (!runtimeStatus?.has_dxvk || !runtimeStatus?.has_winemetalgl)}
          <button
            type="button"
            onclick={onInstallEnginesRequest || onInstallRequest}
            class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-[11px] font-medium border border-white/[0.09] transition-colors"
          >
            <Download class="w-3 h-3 text-zinc-400" aria-hidden="true" />
            <span>Install Engines</span>
          </button>
        {/if}
      </div>

      <div class="divide-y divide-white/[0.06] text-xs">
        {#each engineItems as engine}
          {@const EngineIcon = engine.icon}
          <div class="flex items-center justify-between px-4 py-3 gap-3">
            <div class="flex items-center gap-2.5 min-w-0">
              <EngineIcon class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
              <div class="min-w-0">
                <span class="text-zinc-100 font-medium">{engine.name}</span>
                <span class="text-zinc-400 text-[11px] font-mono ml-1.5">{engine.detail}</span>
              </div>
            </div>
            {#if engine.ready}
              <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 shrink-0">
                <CheckCircle2 class="w-3 h-3" aria-hidden="true" />
                <span>Ready</span>
              </span>
            {:else}
              <span class="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-medium bg-white/[0.04] text-zinc-400 border border-white/[0.08] shrink-0">
                Not Installed
              </span>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <!-- Windows Dependencies -->
    <section class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
      <div class="px-4 py-2.5 border-b border-white/[0.06]">
        <h3 class="inline-flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Package class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Windows Dependencies</span>
        </h3>
      </div>

      <div class="divide-y divide-white/[0.06] text-xs">
        <div class="flex items-center justify-between px-4 py-3 gap-3">
          <div class="flex items-center gap-2.5 min-w-0">
            <Package class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
            <div class="min-w-0">
              <span class="text-zinc-100 font-medium">MS Visual C++ 2015-2022</span>
              <span class="text-zinc-400 text-[11px] font-mono ml-1.5">vcruntime140</span>
            </div>
          </div>
          {#if runtimeStatus?.has_vcredist}
            <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 shrink-0">
              <CheckCircle2 class="w-3 h-3" aria-hidden="true" />
              <span>Installed</span>
            </span>
          {:else}
            <button
              type="button"
              onclick={onInstallVcRedistRequest}
              disabled={!runtimeStatus?.is_installed}
              class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] disabled:opacity-40 text-zinc-200 text-[11px] font-medium border border-white/[0.09] transition-colors shrink-0"
            >
              <Download class="w-3 h-3 text-zinc-400" aria-hidden="true" />
              <span>Install VC++ (~24 MB)</span>
            </button>
          {/if}
        </div>

        <div class="flex items-center justify-between px-4 py-3 gap-3">
          <div class="flex items-center gap-2.5 min-w-0">
            <Type class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
            <div class="min-w-0">
              <span class="text-zinc-100 font-medium">Windows Core Fonts</span>
              <span class="text-zinc-400 text-[11px] font-mono ml-1.5">Arial, Tahoma, Verdana</span>
            </div>
          </div>
          {#if runtimeStatus?.has_core_fonts}
            <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 shrink-0">
              <CheckCircle2 class="w-3 h-3" aria-hidden="true" />
              <span>Synced</span>
            </span>
          {:else}
            <button
              type="button"
              onclick={onSyncFontsRequest}
              class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-[11px] font-medium border border-white/[0.09] transition-colors shrink-0"
            >
              <RefreshCw class="w-3 h-3 text-zinc-400" aria-hidden="true" />
              <span>Sync Fonts</span>
            </button>
          {/if}
        </div>
      </div>
    </section>

    <!-- Storage & Maintenance -->
    <section class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
      <div class="px-4 py-2.5 border-b border-white/[0.06]">
        <h3 class="inline-flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Wrench class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Storage &amp; Maintenance</span>
        </h3>
      </div>

      <div class="divide-y divide-white/[0.06] text-xs">
        <div class="flex items-center justify-between px-4 py-3 gap-3">
          <div class="min-w-0 space-y-0.5">
            <span class="text-zinc-100 font-medium block">Shared Virtual Drive C:</span>
            <p class="text-[11px] text-zinc-400 truncate">Program Files, system32, and shared Windows runtime files</p>
          </div>
          <button
            type="button"
            onclick={openSharedDriveC}
            class="inline-flex items-center gap-1.5 min-h-[34px] px-2.5 py-1.5 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-xs font-medium border border-white/[0.09] transition-colors whitespace-nowrap shrink-0"
          >
            <HardDrive class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
            <span>Open Drive C:</span>
          </button>
        </div>

        <div class="flex items-center justify-between px-4 py-3 gap-3">
          <div class="min-w-0 space-y-0.5">
            <span class="text-zinc-100 font-medium block">AppData &amp; Micro-Prefixes</span>
            <p class="text-[11px] text-zinc-400 truncate">Isolated application data, user saves, and registry hives</p>
          </div>
          <button
            type="button"
            onclick={openPrefixesDir}
            class="inline-flex items-center gap-1.5 min-h-[34px] px-2.5 py-1.5 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-xs font-medium border border-white/[0.09] transition-colors whitespace-nowrap shrink-0"
          >
            <FolderArchive class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
            <span>Open Prefixes</span>
          </button>
        </div>

        <div class="flex items-center justify-between px-4 py-3 gap-3">
          <div class="min-w-0 space-y-0.5">
            <div class="text-zinc-100 font-medium">Clean Runtimes &amp; Cache</div>
            <p class="text-[11px] text-zinc-400 truncate">Remove downloaded runtimes and shared caches to free disk space</p>
          </div>
          <button
            type="button"
            onclick={() => (isConfirmRemoveAllOpen = true)}
            class="inline-flex items-center gap-1.5 min-h-[34px] px-2.5 py-1.5 rounded-lg text-xs font-medium text-rose-300 hover:text-rose-200 bg-rose-500/10 hover:bg-rose-500/15 border border-rose-500/25 transition-colors shrink-0"
          >
            <Trash2 class="w-3.5 h-3.5" aria-hidden="true" />
            <span>Remove All</span>
          </button>
        </div>
      </div>
    </section>
  </div>

  <!-- Confirm Remove All Runtimes Modal -->
  {#if isConfirmRemoveAllOpen}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75"
      onclick={(e) => {
        if (e.target === e.currentTarget && !isRemovingAll) isConfirmRemoveAllOpen = false;
      }}
      role="presentation"
    >
      <div
        class="w-full max-w-sm rounded-2xl bg-[#18181b] p-5 shadow-2xl border border-white/[0.1] space-y-4"
        role="dialog"
        aria-labelledby="remove-all-modal-title"
        aria-modal="true"
      >
        <div class="flex items-start gap-3">
          <div class="w-9 h-9 rounded-xl bg-[#111113] border border-rose-500/30 flex items-center justify-center text-rose-400 shrink-0">
            <Trash2 class="w-4 h-4" aria-hidden="true" />
          </div>
          <div>
            <h3 id="remove-all-modal-title" class="text-sm font-semibold text-zinc-100">
              Remove All Runtimes?
            </h3>
            <p class="text-xs text-zinc-400 mt-0.5 leading-relaxed">
              This uninstalls Wine and shared caches (~200 MB+). Packaged games will need runtimes reinstalled.
            </p>
          </div>
        </div>

        <div class="flex items-center gap-2 pt-1">
          <button
            type="button"
            onclick={handleConfirmRemoveAll}
            disabled={isRemovingAll}
            class="flex-1 min-h-[36px] py-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold transition-colors disabled:opacity-50"
          >
            {isRemovingAll ? 'Deleting...' : 'Yes, Delete All'}
          </button>
          <button
            type="button"
            onclick={() => (isConfirmRemoveAllOpen = false)}
            disabled={isRemovingAll}
            class="min-h-[36px] px-4 py-2 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-xs font-medium border border-white/[0.09] transition-colors"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>
