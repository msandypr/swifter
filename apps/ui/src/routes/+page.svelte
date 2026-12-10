<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import {
    inspectTarget,
    packToApp,
    dryRunCheck,
    launchInstalledApp,
    openInFinder,
    checkRuntimeStatus,
    installSwifterRuntime,
    installGraphicsEngines,
    installVcRedist,
    syncSystemFonts,
    removeSwifterRuntime,
    type SwifterInspection,
    type RuntimeStatus,
    type RuntimeDownloadProgress
  } from '$lib/tauri-bridge';
  import Dropzone from '../components/Dropzone.svelte';
  import GameInspector from '../components/GameInspector.svelte';
  import ProgressModal from '../components/ProgressModal.svelte';
  import Shelf from '../components/Shelf.svelte';
  import SettingsView from '../components/Settings.svelte';
  import Guide from '../components/Guide.svelte';
  import QuickTools from '../components/QuickTools.svelte';
  import About from '../components/About.svelte';
  import { APP_VERSION } from '$lib/version';
  import {
    Package,
    Library,
    Info,
    X,
    AlertCircle,
    Download,
    CheckCircle2,
    Settings,
    Trash2,
    AlertTriangle,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    Terminal,
    XCircle
  } from 'lucide-svelte';

  type ActiveTab = 'packer' | 'shelf' | 'settings' | 'about';

  let activeTab = $state<ActiveTab>('packer');
  let inspection = $state<SwifterInspection | null>(null);
  let isAnalyzing = $state(false);
  let isPacking = $state(false);
  let isDryRunning = $state(false);
  let errorMessage = $state('');

  // Runtime status & progress state
  let runtimeStatus = $state<RuntimeStatus | null>(null);
  let isInstallingRuntime = $state(false);
  let isRuntimeModalOpen = $state(false);
  let runtimeInstallSuccess = $state(false);
  let runtimeInstallMsg = $state('');
  let runtimeProgress = $state<RuntimeDownloadProgress | null>(null);
  let runtimeTaskKind = $state<'wine' | 'engines' | 'vcredist'>('wine');

  // User confirmation dialog states
  let isConfirmInstallOpen = $state(false);
  let isConfirmRemoveOpen = $state(false);
  let isRemovingRuntime = $state(false);

  // Progress modal state
  let isProgressModalOpen = $state(false);
  let isProgressComplete = $state(false);
  let currentProgressStep = $state(1);
  let createdBundlePath = $state('');
  let packedAppName = $state('');
  let packError = $state('');

  // Dry-run modal state
  let isDryRunDrawerOpen = $state(false);
  let dryRunLogs = $state<string[]>([]);
  let isShowTerminalLogs = $state(false);

  let dryRunHasError = $derived(
    dryRunLogs.some(
      (l) =>
        l.toLowerCase().includes('failed to spawn') ||
        l.toLowerCase().includes('wine error') ||
        l.toLowerCase().includes('c0000135')
    )
  );

  async function refreshRuntimeStatus() {
    try {
      runtimeStatus = await checkRuntimeStatus();
    } catch {
      runtimeStatus = {
        is_installed: false,
        runtime_name: null,
        runtime_path: null,
        has_dxvk: false,
        has_d3dmetal: false,
        has_winemetalgl: false,
        has_vcredist: false,
        has_core_fonts: false,
      };
    }
  }

  const hasAllRuntimeDeps = $derived(
    Boolean(
      runtimeStatus?.has_dxvk &&
        runtimeStatus?.has_winemetalgl &&
        runtimeStatus?.has_vcredist &&
        runtimeStatus?.has_core_fonts
    )
  );

  const runtimeState = $derived<'loading' | 'missing' | 'partial' | 'ready'>(
    !runtimeStatus
      ? 'loading'
      : !runtimeStatus.is_installed
        ? 'missing'
        : hasAllRuntimeDeps
          ? 'ready'
          : 'partial'
  );

  onMount(() => {
    refreshRuntimeStatus();

    let unlisten: (() => void) | undefined;
    listen<RuntimeDownloadProgress>('runtime-download-progress', (event) => {
      runtimeProgress = event.payload;
      if (event.payload.stage === 'completed') {
        runtimeInstallSuccess = true;
        runtimeInstallMsg = event.payload.message;
        refreshRuntimeStatus();
      } else if (event.payload.stage === 'error') {
        runtimeInstallSuccess = false;
        runtimeInstallMsg = event.payload.message;
      }
    }).then((unsub) => {
      unlisten = unsub;
    });

    return () => {
      if (unlisten) unlisten();
    };
  });

  function requestInstallRuntime() {
    isConfirmInstallOpen = true;
  }

  function requestRemoveRuntime() {
    isConfirmRemoveOpen = true;
  }

  async function confirmAndStartInstall() {
    isConfirmInstallOpen = false;
    runtimeTaskKind = 'wine';
    isInstallingRuntime = true;
    isRuntimeModalOpen = true;
    runtimeInstallSuccess = false;
    runtimeInstallMsg = '';
    runtimeProgress = {
      stage: 'downloading',
      percent: 0,
      downloaded_mb: 0,
      total_mb: 182.1,
      speed_mb: 0,
      message: 'Connecting to GitHub releases...',
    };

    try {
      const msg = await installSwifterRuntime();
      runtimeInstallMsg = msg;
      runtimeInstallSuccess = true;
      await refreshRuntimeStatus();
    } catch (err: unknown) {
      runtimeInstallMsg = err instanceof Error ? err.message : String(err);
      runtimeInstallSuccess = false;
    } finally {
      isInstallingRuntime = false;
    }
  }

  async function handleInstallEngines() {
    runtimeTaskKind = 'engines';
    isInstallingRuntime = true;
    isRuntimeModalOpen = true;
    runtimeInstallSuccess = false;
    runtimeInstallMsg = '';
    runtimeProgress = {
      stage: 'downloading',
      percent: 10,
      downloaded_mb: 0,
      total_mb: 17.7,
      speed_mb: 0,
      message: 'Connecting to GitHub releases for DXVK & WineMetalGL...',
    };

    try {
      const msg = await installGraphicsEngines();
      runtimeInstallMsg = msg;
      runtimeInstallSuccess = true;
      await refreshRuntimeStatus();
    } catch (err: unknown) {
      runtimeInstallMsg = err instanceof Error ? err.message : String(err);
      runtimeInstallSuccess = false;
    } finally {
      isInstallingRuntime = false;
    }
  }

  async function handleInstallVcRedist() {
    runtimeTaskKind = 'vcredist';
    isInstallingRuntime = true;
    isRuntimeModalOpen = true;
    runtimeInstallSuccess = false;
    runtimeInstallMsg = '';
    runtimeProgress = {
      stage: 'downloading',
      percent: 10,
      downloaded_mb: 0,
      total_mb: 24.2,
      speed_mb: 0,
      message: 'Downloading Visual C++ 2015-2022 x64 Redistributable (~24 MB)...',
    };

    try {
      const msg = await installVcRedist();
      runtimeInstallMsg = msg;
      runtimeInstallSuccess = true;
      await refreshRuntimeStatus();
    } catch (err: unknown) {
      runtimeInstallMsg = err instanceof Error ? err.message : String(err);
      runtimeInstallSuccess = false;
    } finally {
      isInstallingRuntime = false;
    }
  }

  async function handleSyncFonts() {
    try {
      const msg = await syncSystemFonts();
      await refreshRuntimeStatus();
      errorMessage = '';
    } catch (err: unknown) {
      errorMessage = err instanceof Error ? err.message : String(err);
    }
  }

  async function confirmAndStartRemove() {
    isConfirmRemoveOpen = false;
    isRemovingRuntime = true;
    errorMessage = '';
    try {
      await removeSwifterRuntime();
      await refreshRuntimeStatus();
    } catch (err: unknown) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      isRemovingRuntime = false;
    }
  }

  async function handleInspectPath(path: string) {
    isAnalyzing = true;
    errorMessage = '';
    try {
      const res = await inspectTarget(path);
      inspection = res;
    } catch (err: unknown) {
      errorMessage = err instanceof Error ? err.message : String(err);
      inspection = null;
    } finally {
      isAnalyzing = false;
    }
  }

  async function handlePack(options: {
    appName: string;
    targetExe?: string;
    backend: string;
    enableMsync: boolean;
    copyFiles: boolean;
    launchArgs?: string;
    customEnv?: Record<string, string>;
    enableRetina?: boolean;
    dpi?: number;
  }) {
    if (!inspection) return;

    isPacking = true;
    errorMessage = '';
    packError = '';
    isProgressModalOpen = true;
    isProgressComplete = false;
    currentProgressStep = 1;
    packedAppName = options.appName;

    try {
      currentProgressStep = 2;
      const bundle = await packToApp({
        game_folder_path: inspection.game_folder_path,
        target_exe_name: options.targetExe || inspection.target_exe_path,
        app_name: options.appName,
        backend_choice: options.backend,
        enable_msync: options.enableMsync,
        copy_files_instead_of_symlink: options.copyFiles,
        launch_args: options.launchArgs,
        custom_env: options.customEnv,
        enable_retina: options.enableRetina,
        dpi: options.dpi,
        cached_icns_path: inspection.icon_cached_path,
      });

      currentProgressStep = 3;
      createdBundlePath = bundle;
      isProgressComplete = true;
    } catch (err: unknown) {
      packError = err instanceof Error ? err.message : String(err);
      isProgressComplete = false;
    } finally {
      isPacking = false;
    }
  }

  async function handleTestRun(
    exePath: string,
    backend: string,
    launchArgs?: string,
    customEnv?: Record<string, string>,
    appName?: string
  ) {
    isDryRunning = true;
    errorMessage = '';
    isShowTerminalLogs = false;
    try {
      const logs = await dryRunCheck(exePath, backend, launchArgs, customEnv, appName);
      dryRunLogs = logs;
      isDryRunDrawerOpen = true;
    } catch (err: unknown) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      isDryRunning = false;
    }
  }

  function handleResetPacker() {
    inspection = null;
    errorMessage = '';
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isDryRunDrawerOpen) {
      isDryRunDrawerOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="flex-1 flex h-full w-full overflow-hidden bg-[#111113] text-zinc-200">
  <!-- Native macOS Sidebar -->
  <aside class="w-56 shrink-0 bg-[#161618] border-r border-white/[0.06] flex flex-col">
    <!-- Dedicated traffic-lights drag region -->
    <div data-tauri-drag-region class="h-11 shrink-0"></div>

    <!-- Primary Navigation -->
    <nav class="flex-1 p-2.5 space-y-0.5 overflow-y-auto" aria-label="Main navigation">
      <button
        type="button"
        onclick={() => (activeTab = 'packer')}
        class="w-full min-h-[38px] flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors {activeTab === 'packer' ? 'bg-white/[0.09] text-zinc-100' : 'text-zinc-400 hover:text-zinc-200 hover:bg-white/[0.04]'}"
      >
        <Package class="w-4 h-4 shrink-0 {activeTab === 'packer' ? 'text-zinc-100' : 'text-zinc-400'}" aria-hidden="true" />
        <span>Install</span>
      </button>

      <button
        type="button"
        onclick={() => (activeTab = 'shelf')}
        class="w-full min-h-[38px] flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors {activeTab === 'shelf' ? 'bg-white/[0.09] text-zinc-100' : 'text-zinc-400 hover:text-zinc-200 hover:bg-white/[0.04]'}"
      >
        <Library class="w-4 h-4 shrink-0 {activeTab === 'shelf' ? 'text-zinc-100' : 'text-zinc-400'}" aria-hidden="true" />
        <span>Library</span>
      </button>

      <button
        type="button"
        onclick={() => (activeTab = 'settings')}
        class="w-full min-h-[38px] flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors {activeTab === 'settings' ? 'bg-white/[0.09] text-zinc-100' : 'text-zinc-400 hover:text-zinc-200 hover:bg-white/[0.04]'}"
      >
        <Settings class="w-4 h-4 shrink-0 {activeTab === 'settings' ? 'text-zinc-100' : 'text-zinc-400'}" aria-hidden="true" />
        <span>Settings</span>
      </button>

      <button
        type="button"
        onclick={() => (activeTab = 'about')}
        class="w-full min-h-[38px] flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-[13px] font-medium transition-colors {activeTab === 'about' ? 'bg-white/[0.09] text-zinc-100' : 'text-zinc-400 hover:text-zinc-200 hover:bg-white/[0.04]'}"
      >
        <Info class="w-4 h-4 shrink-0 {activeTab === 'about' ? 'text-zinc-100' : 'text-zinc-400'}" aria-hidden="true" />
        <span>About</span>
      </button>
    </nav>

    <!-- Unified Runtime Status & App Identity Card -->
    <div class="p-2.5 shrink-0">
      <button
        type="button"
        onclick={() => (activeTab = 'settings')}
        aria-label="Open runtime settings and details"
        class="w-full text-left rounded-xl p-2.5 border border-white/[0.08] hover:border-white/[0.15] bg-[#1b1b1f] hover:bg-[#222227] active:bg-[#27272d] transition-colors space-y-2.5"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2.5 min-w-0">
            <div
              class="w-7 h-7 rounded-lg flex items-center justify-center shrink-0 border
                {runtimeState === 'missing'
                  ? 'bg-rose-500/15 border-rose-500/25 text-rose-300'
                  : runtimeState === 'partial'
                    ? 'bg-amber-500/15 border-amber-400/25 text-amber-300'
                    : runtimeState === 'ready'
                      ? 'bg-emerald-500/15 border-emerald-500/25 text-emerald-300'
                      : 'bg-white/[0.06] border-white/[0.1] text-zinc-300'}"
            >
              {#if runtimeState === 'missing'}
                <XCircle class="w-3.5 h-3.5" aria-hidden="true" />
              {:else if runtimeState === 'partial'}
                <AlertTriangle class="w-3.5 h-3.5" aria-hidden="true" />
              {:else if runtimeState === 'ready'}
                <CheckCircle2 class="w-3.5 h-3.5" aria-hidden="true" />
              {:else}
                <div class="w-3.5 h-3.5 border-2 border-zinc-400 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
              {/if}
            </div>
            <span
              class="text-xs font-semibold truncate
                {runtimeState === 'missing'
                  ? 'text-rose-300'
                  : runtimeState === 'partial'
                    ? 'text-amber-300'
                    : runtimeState === 'ready'
                      ? 'text-emerald-300'
                      : 'text-zinc-300'}"
            >
              {runtimeState === 'missing'
                ? 'Wine Missing'
                : runtimeState === 'partial'
                  ? 'Setup Incomplete'
                  : runtimeState === 'ready'
                    ? 'Runtime Ready'
                    : 'Checking...'}
            </span>
          </div>
          <ChevronRight class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
        </div>

        <div class="flex items-center gap-2.5">
          <img
            src="/logo-swifter.png"
            alt="Swifter"
            width="28"
            height="28"
            class="w-7 h-7 rounded-lg object-contain shrink-0"
          />
          <div class="min-w-0">
            <div class="text-xs font-semibold text-zinc-100 leading-tight truncate">
              Swifter v{APP_VERSION}
            </div>
            <div class="text-[11px] text-zinc-400 leading-tight truncate">
              @msandypr
            </div>
          </div>
        </div>
      </button>
    </div>
  </aside>

  <!-- Right Main Workspace -->
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <!-- Single Unified Workspace Header Bar -->
    <div
      data-tauri-drag-region
      class="h-11 shrink-0 px-6 border-b border-white/[0.06] flex items-center justify-between bg-[#111113]"
    >
      <div class="flex items-center gap-2 pointer-events-none">
        <h1 class="text-[13px] font-semibold text-zinc-100">
          {activeTab === 'packer'
            ? inspection
              ? inspection.app_display_name
              : 'Install Windows App'
            : activeTab === 'shelf'
              ? 'Library'
              : activeTab === 'settings'
                ? 'Settings'
                : 'About Swifter'}
        </h1>
      </div>
    </div>

    <!-- Global Error Banner -->
    {#if errorMessage}
      <div class="mx-6 mt-3 p-2.5 rounded-lg bg-zinc-900 border border-rose-500/40 flex items-center justify-between text-rose-300 text-xs shrink-0">
        <div class="flex items-center gap-2">
          <AlertCircle class="w-4 h-4 text-rose-400 shrink-0" />
          <span>{errorMessage}</span>
        </div>
        <button
          onclick={() => (errorMessage = '')}
          aria-label="Dismiss error"
          class="p-1.5 hover:bg-zinc-800 rounded cursor-pointer"
        >
          <X class="w-3.5 h-3.5" aria-hidden="true" />
        </button>
      </div>
    {/if}

    <!-- Scrollable Workspace Body -->
    <main class="flex-1 min-h-0 overflow-y-auto px-6 py-4">
      {#if activeTab === 'packer'}
        {#if !inspection}
          <div class="w-full max-w-4xl mx-auto flex flex-col space-y-3">
            {#if runtimeState === 'missing'}
              <div class="rounded-xl px-4 py-2.5 bg-[#18181b] border border-rose-500/35 flex flex-wrap items-center justify-between gap-3">
                <div class="flex items-center gap-2.5 min-w-0">
                  <XCircle class="w-4 h-4 text-rose-300 shrink-0" aria-hidden="true" />
                  <p class="text-xs text-zinc-200">
                    Wine support isn't installed yet. Install it in Settings before opening Windows apps.
                  </p>
                </div>
                <button
                  type="button"
                  onclick={() => (activeTab = 'settings')}
                  class="min-h-[38px] px-3.5 py-1.5 rounded-lg bg-zinc-100 hover:bg-white active:bg-zinc-200 text-zinc-950 text-xs font-semibold transition-colors shrink-0"
                >
                  Open Settings
                </button>
              </div>
            {/if}

            <Dropzone onSelectPath={handleInspectPath} {isAnalyzing} />
            <Guide />
            <QuickTools runtimeInstalled={runtimeStatus?.is_installed ?? false} />
          </div>
        {:else}
          <div class="w-full max-w-4xl mx-auto">
            <GameInspector
              {inspection}
              hasD3DMetal={runtimeStatus?.has_d3dmetal ?? false}
              onPack={handlePack}
              onTestRun={handleTestRun}
              onBack={handleResetPacker}
              {isPacking}
              {isDryRunning}
            />
          </div>
        {/if}
      {:else if activeTab === 'shelf'}
        <div class="w-full max-w-4xl mx-auto">
          <Shelf onNavigatePacker={() => (activeTab = 'packer')} />
        </div>
      {:else if activeTab === 'settings'}
        <div class="w-full max-w-4xl mx-auto">
          <SettingsView
            {runtimeStatus}
            onInstallRequest={requestInstallRuntime}
            onInstallEnginesRequest={handleInstallEngines}
            onInstallVcRedistRequest={handleInstallVcRedist}
            onSyncFontsRequest={handleSyncFonts}
            onRemoveRequest={requestRemoveRuntime}
            onRefresh={refreshRuntimeStatus}
          />
        </div>
      {:else if activeTab === 'about'}
        <div class="w-full max-w-4xl mx-auto">
          <About />
        </div>
      {/if}
    </main>
  </div>

  <!-- User Agreement Confirmation Modal: Install Runtime -->
  {#if isConfirmInstallOpen}
    <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-md">
      <div class="w-full max-w-md glass-panel rounded-2xl p-6 shadow-2xl border border-zinc-800 space-y-5 animate-in fade-in zoom-in-95 duration-150">
        <div class="flex items-start gap-3.5">
          <div class="w-10 h-10 rounded-xl bg-zinc-800 border border-zinc-700 flex items-center justify-center text-zinc-200 shrink-0">
            <Download class="w-5 h-5 text-zinc-300" />
          </div>
          <div class="space-y-1">
            <h3 class="text-sm font-semibold text-zinc-100">Install Wine Translation Runtime</h3>
            <p class="text-xs text-zinc-400 leading-relaxed">
              Swifter will download and configure the official portable Wine runtime for macOS (~182 MB from GitHub releases).
            </p>
          </div>
        </div>

        <div class="p-3.5 rounded-xl bg-zinc-950/80 border border-zinc-800 text-xs space-y-2 text-zinc-300">
          <div class="flex justify-between text-[11px]">
            <span class="text-zinc-400">Download Size:</span>
            <span class="font-mono text-zinc-200">~182.1 MB</span>
          </div>
          <div class="flex justify-between text-[11px]">
            <span class="text-zinc-400">Install Location:</span>
            <span class="font-mono text-zinc-300 truncate max-w-[200px]" title="~/Library/Application Support/Swifter/runtimes/wine">~/Library/Application Support/Swifter/...</span>
          </div>
          <div class="flex justify-between text-[11px]">
            <span class="text-zinc-400">License:</span>
            <span class="text-zinc-300">LGPL v2.1+ (Open Source)</span>
          </div>
        </div>

        <div class="flex items-center gap-2 pt-1">
          <button
            onclick={confirmAndStartInstall}
            class="flex-1 py-2.5 rounded-xl bg-zinc-100 hover:bg-white text-zinc-950 text-xs font-semibold active:scale-95 transition-all shadow-sm cursor-pointer"
          >
            Confirm & Download
          </button>
          <button
            onclick={() => (isConfirmInstallOpen = false)}
            class="px-5 py-2.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-300 text-xs font-medium transition-all cursor-pointer"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- User Agreement Confirmation Modal: Remove Runtime -->
  {#if isConfirmRemoveOpen}
    <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-md">
      <div class="w-full max-w-md glass-panel rounded-2xl p-6 shadow-2xl border border-zinc-800 space-y-5 animate-in fade-in zoom-in-95 duration-150">
        <div class="flex items-start gap-3.5">
          <div class="w-10 h-10 rounded-xl bg-zinc-800 border border-rose-500/30 flex items-center justify-center text-rose-400 shrink-0">
            <Trash2 class="w-5 h-5" />
          </div>
          <div class="space-y-1">
            <h3 class="text-sm font-semibold text-zinc-100">Remove Swifter Wine Runtime</h3>
            <p class="text-xs text-zinc-400 leading-relaxed">
              Are you sure you want to delete the internal Wine runtime from your Mac?
            </p>
          </div>
        </div>

        <div class="p-3 rounded-xl bg-zinc-950/80 border border-zinc-800 text-xs text-zinc-400 leading-relaxed">
          Packaged games will not be able to launch unless an alternative runtime (such as Homebrew Wine or Whisky) is installed.
        </div>

        <div class="flex items-center gap-2 pt-1">
          <button
            onclick={confirmAndStartRemove}
            disabled={isRemovingRuntime}
            class="flex-1 py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold active:scale-95 transition-all shadow-sm cursor-pointer disabled:opacity-50"
          >
            {isRemovingRuntime ? 'Removing...' : 'Yes, Delete Runtime'}
          </button>
          <button
            onclick={() => (isConfirmRemoveOpen = false)}
            class="px-5 py-2.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-300 text-xs font-medium transition-all cursor-pointer"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Runtime Downloader Modal with Real-Time Progress -->
  {#if isRuntimeModalOpen}
    <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-md">
      <div class="w-full max-w-lg glass-panel rounded-2xl p-6 shadow-2xl border border-zinc-800 space-y-5 animate-in fade-in zoom-in-95 duration-200">
        <!-- Modal Header -->
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-3">
            <div class="w-10 h-10 rounded-xl bg-zinc-800 border border-zinc-700 flex items-center justify-center text-zinc-200">
              {#if isInstallingRuntime}
                <div class="w-4 h-4 border-2 border-zinc-300 border-t-transparent rounded-full animate-spin"></div>
              {:else if runtimeInstallSuccess}
                <CheckCircle2 class="w-5 h-5 text-emerald-400" />
              {:else}
                <AlertCircle class="w-5 h-5 text-rose-400" />
              {/if}
            </div>
            <div>
              <h3 class="text-sm font-semibold text-zinc-100">
                {isInstallingRuntime
                  ? (runtimeTaskKind === 'engines'
                      ? 'Installing Graphics Engines'
                      : runtimeTaskKind === 'vcredist'
                      ? 'Installing Visual C++ Redistributable'
                      : 'Installing Wine Translation Runtime')
                  : runtimeInstallSuccess
                  ? (runtimeTaskKind === 'engines'
                      ? 'Graphics Engines Ready'
                      : runtimeTaskKind === 'vcredist'
                      ? 'Visual C++ Runtime Ready'
                      : 'Wine Runtime Ready')
                  : 'Installation Notice'}
              </h3>
              <p class="text-xs text-zinc-400">
                {isInstallingRuntime
                  ? (runtimeTaskKind === 'engines'
                      ? 'Downloading and configuring DXVK & WineMetalGL (~17.7 MB).'
                      : runtimeTaskKind === 'vcredist'
                      ? 'Downloading and configuring Visual C++ 2015-2022 (~24 MB).'
                      : 'Downloading and extracting portable package (~182 MB).')
                  : runtimeInstallSuccess
                  ? 'Runtime components configured.'
                  : 'Download interrupted.'}
              </p>
            </div>
          </div>
          {#if !isInstallingRuntime}
            <button onclick={() => (isRuntimeModalOpen = false)} class="text-zinc-400 hover:text-zinc-200 p-1 rounded-lg hover:bg-zinc-800 transition-colors cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          {/if}
        </div>

        {#if isInstallingRuntime}
          <!-- Real-Time Progress Indicator -->
          <div class="space-y-3 p-4 rounded-xl bg-zinc-950/80 border border-zinc-800/80">
            <!-- Progress Bar -->
            <div class="space-y-1.5">
              <div class="flex items-center justify-between text-xs text-zinc-300">
                <span class="font-medium">
                  {runtimeProgress?.stage === 'downloading'
                    ? `Downloading package (${runtimeProgress.percent.toFixed(0)}%)`
                    : runtimeProgress?.stage === 'extracting'
                    ? 'Extracting archive...'
                    : 'Configuring permissions...'}
                </span>
                <span class="font-mono text-[11px] text-zinc-400">
                  {#if runtimeProgress && runtimeProgress.stage === 'downloading'}
                    {runtimeProgress.downloaded_mb.toFixed(1)} / {runtimeProgress.total_mb.toFixed(1)} MB
                  {:else if runtimeProgress}
                    100%
                  {/if}
                </span>
              </div>

              <!-- Bar Track -->
              <div class="w-full h-2 bg-zinc-800 rounded-full overflow-hidden">
                <div
                  class="h-full bg-zinc-200 rounded-full transition-all duration-300"
                  style="width: {runtimeProgress ? Math.max(runtimeProgress.percent, 3) : 3}%"
                ></div>
              </div>
            </div>

            <!-- Details Row: Speed & Status Message -->
            <div class="flex items-center justify-between text-[11px] text-zinc-400 pt-1">
              <span class="font-mono truncate pr-2">
                {runtimeProgress?.message || 'Initiating network connection...'}
              </span>
              {#if runtimeProgress && runtimeProgress.stage === 'downloading' && runtimeProgress.speed_mb > 0}
                <span class="font-mono text-zinc-400 shrink-0">{runtimeProgress.speed_mb.toFixed(1)} MB/s</span>
              {/if}
            </div>
          </div>

          <!-- Quick Homebrew Tip -->
          <div class="p-3 rounded-xl bg-zinc-900/60 border border-zinc-800/60 space-y-1 text-xs">
            <span class="text-zinc-400 font-medium">Alternative (Instant via Homebrew):</span>
            <div class="font-mono text-[11px] text-zinc-300 bg-zinc-950 px-2 py-1 rounded border border-zinc-800/80 select-all">
              brew install --cask wine-stable
            </div>
            <p class="text-[10px] text-zinc-400">If you run this in your terminal, Swifter will immediately detect it.</p>
          </div>
        {:else if runtimeInstallSuccess}
          <!-- Success State -->
          <div class="p-4 rounded-xl bg-zinc-900 border border-zinc-800 space-y-2 text-xs text-zinc-300">
            <div class="font-semibold text-zinc-100 flex items-center gap-1.5">
              <CheckCircle2 class="w-4 h-4 text-emerald-400" />
              Runtime Verified & Ready
            </div>
            <p class="text-[11px] text-zinc-400 leading-relaxed">
              {runtimeInstallMsg}
            </p>
          </div>
          <button
            onclick={() => (isRuntimeModalOpen = false)}
            class="w-full py-2.5 rounded-xl bg-zinc-100 hover:bg-white text-zinc-950 text-xs font-semibold active:scale-95 transition-all shadow-sm cursor-pointer"
          >
            Done
          </button>
        {:else}
          <!-- Error State -->
          <div class="p-4 rounded-xl bg-zinc-900 border border-rose-500/30 text-xs text-rose-300 space-y-2">
            <div class="font-semibold text-rose-200">Download Failed</div>
            <p class="text-[11px] text-rose-300 leading-relaxed">{runtimeInstallMsg}</p>
            <div class="pt-2 border-t border-rose-500/20 text-zinc-300 space-y-1">
              <span class="text-zinc-400">You can also install Wine in 1 line via Homebrew:</span>
              <div class="font-mono text-[11px] bg-zinc-950 px-2 py-1 rounded border border-zinc-800 select-all">
                brew install --cask wine-stable
              </div>
            </div>
          </div>
          <div class="flex items-center gap-2">
            <button
              onclick={() => {
                if (runtimeTaskKind === 'engines') return handleInstallEngines();
                if (runtimeTaskKind === 'vcredist') return handleInstallVcRedist();
                return confirmAndStartInstall();
              }}
              class="flex-1 py-2.5 rounded-xl bg-zinc-100 hover:bg-white text-zinc-950 text-xs font-semibold transition-all shadow-sm cursor-pointer"
            >
              Retry Download
            </button>
            <button
              onclick={() => (isRuntimeModalOpen = false)}
              class="px-5 py-2.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-300 text-xs font-medium transition-all cursor-pointer"
            >
              Close
            </button>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Packaging Progress Modal -->
  <ProgressModal
    isOpen={isProgressModalOpen}
    isComplete={isProgressComplete}
    error={packError}
    bundlePath={createdBundlePath}
    appName={packedAppName}
    currentStep={currentProgressStep}
    onClose={() => {
      isProgressModalOpen = false;
      if (isProgressComplete) {
        activeTab = 'shelf';
        handleResetPacker();
      }
    }}
    onLaunch={(path) => launchInstalledApp(path)}
    onReveal={(path) => openInFinder(path)}
  />

  <!-- Test Run Diagnostic Modal -->
  {#if isDryRunDrawerOpen}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75"
      onclick={(e) => {
        if (e.target === e.currentTarget) isDryRunDrawerOpen = false;
      }}
      role="presentation"
    >
      <div
        class="w-full max-w-lg rounded-2xl bg-[#18181b] shadow-2xl border border-white/[0.1] overflow-hidden"
        role="dialog"
        aria-labelledby="dryrun-modal-title"
        aria-modal="true"
      >
        <!-- Header -->
        <div class="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center shrink-0">
              {#if dryRunHasError}
                <AlertTriangle class="w-4 h-4 text-rose-400" aria-hidden="true" />
              {:else}
                <CheckCircle2 class="w-4 h-4 text-emerald-400" aria-hidden="true" />
              {/if}
            </div>
            <div class="min-w-0">
              <h3 id="dryrun-modal-title" class="text-sm font-semibold text-zinc-100">
                {dryRunHasError ? 'Test Run Failed' : 'Test Run Passed'}
              </h3>
              <p class="text-[11px] text-zinc-400">
                {dryRunHasError
                  ? 'Process exited early or failed to initialize.'
                  : 'Process launched and stayed responsive for 3 seconds.'}
              </p>
            </div>
          </div>

          <button
            type="button"
            onclick={() => (isDryRunDrawerOpen = false)}
            aria-label="Close test run report"
            class="p-1.5 text-zinc-400 hover:text-zinc-100 rounded-lg hover:bg-white/[0.06] transition-colors shrink-0"
          >
            <X class="w-4 h-4" aria-hidden="true" />
          </button>
        </div>

        <!-- Body -->
        <div class="p-5 space-y-3.5">
          <div class="p-3.5 rounded-xl bg-[#111113] border {dryRunHasError ? 'border-rose-500/35' : 'border-white/[0.08]'} space-y-1">
            <div class="text-xs font-medium {dryRunHasError ? 'text-rose-200' : 'text-zinc-100'}">
              {dryRunHasError
                ? 'Startup error or missing Windows dependency detected.'
                : 'Executable initialized under the selected Wine backend.'}
            </div>
            <p class="text-[11px] text-zinc-400 leading-relaxed">
              {dryRunHasError
                ? 'If this is an installer, run Setup Wizard first, or switch between DXVK and Vanilla Wine.'
                : 'You can inspect Wine output below or proceed with Pack App.'}
            </p>
          </div>

          <div class="space-y-2">
            <button
              type="button"
              aria-expanded={isShowTerminalLogs}
              onclick={() => (isShowTerminalLogs = !isShowTerminalLogs)}
              class="inline-flex items-center gap-1.5 text-xs font-medium text-zinc-300 hover:text-zinc-100 transition-colors"
            >
              <Terminal class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>{isShowTerminalLogs ? 'Hide output logs' : 'Show output logs'}</span>
              {#if isShowTerminalLogs}
                <ChevronUp class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              {:else}
                <ChevronDown class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              {/if}
            </button>

            {#if isShowTerminalLogs}
              <div class="max-h-48 overflow-y-auto font-mono text-[11px] leading-relaxed p-3 rounded-xl bg-[#111113] border border-white/[0.08] space-y-0.5 select-text overscroll-contain">
                {#each dryRunLogs as line}
                  <div class={line.includes('err:') || line.includes('Error:') ? 'text-rose-300' : line.includes('warn:') || line.includes('[WARNING]') ? 'text-amber-300' : 'text-zinc-300'}>
                    {line}
                  </div>
                {/each}
              </div>
            {/if}
          </div>

          <div class="flex justify-end pt-1">
            <button
              type="button"
              onclick={() => (isDryRunDrawerOpen = false)}
              class="min-h-[36px] px-4 py-2 rounded-lg bg-zinc-100 hover:bg-white text-zinc-950 text-xs font-semibold transition-colors"
            >
              Close
            </button>
          </div>
        </div>
      </div>
    </div>
  {/if}
</div>
