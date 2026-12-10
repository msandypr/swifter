<script lang="ts">
  import { AlertCircle, CheckCircle2, FolderOpen, Package, Rocket, X } from 'lucide-svelte';

  let {
    isOpen = false,
    isComplete = false,
    error = '',
    bundlePath = '',
    appName = '',
    currentStep = 1,
    onClose,
    onLaunch,
    onReveal
  }: {
    isOpen: boolean;
    isComplete: boolean;
    error?: string;
    bundlePath?: string;
    appName?: string;
    currentStep?: number;
    onClose: () => void;
    onLaunch?: (path: string) => void;
    onReveal?: (path: string) => void;
  } = $props();

  const stages: Record<number, { title: string; desc: string }> = {
    1: {
      title: 'Preparing assets',
      desc: 'Inspecting binaries and application icon...'
    },
    2: {
      title: 'Building macOS bundle',
      desc: 'Configuring graphics backend, micro-prefix, Info.plist, and launcher...'
    },
    3: {
      title: 'Package ready',
      desc: 'Bundle saved to Applications.'
    }
  };

  let progressPercent = $derived(isComplete ? 100 : currentStep <= 1 ? 25 : 65);
  let activeStage = $derived(stages[currentStep] || stages[1]);

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isOpen && (isComplete || Boolean(error))) {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if isOpen}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75"
    onclick={(e) => {
      if (e.target === e.currentTarget && (isComplete || Boolean(error))) onClose();
    }}
    role="presentation"
  >
    <div
      class="w-full max-w-md rounded-2xl bg-[#18181b] shadow-2xl border border-white/[0.1] overflow-hidden"
      role="dialog"
      aria-labelledby="pack-modal-title"
      aria-modal="true"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-9 h-9 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center shrink-0">
            {#if error}
              <AlertCircle class="w-4 h-4 text-rose-400" aria-hidden="true" />
            {:else if isComplete}
              <CheckCircle2 class="w-4 h-4 text-emerald-400" aria-hidden="true" />
            {:else}
              <Package class="w-4 h-4 text-zinc-200" aria-hidden="true" />
            {/if}
          </div>
          <div class="min-w-0">
            <h3 id="pack-modal-title" class="text-sm font-semibold text-zinc-100 truncate">
              {#if error}
                Packaging Failed
              {:else if isComplete}
                {appName || 'App'} Ready
              {:else}
                Packing {appName || 'App'}
              {/if}
            </h3>
            <p class="text-[11px] text-zinc-400">
              {#if error}
                Unable to create the .app bundle.
              {:else if isComplete}
                Ready to launch from Applications.
              {:else}
                Creating native macOS bundle...
              {/if}
            </p>
          </div>
        </div>

        {#if isComplete || error}
          <button
            type="button"
            onclick={onClose}
            aria-label="Close"
            class="p-1.5 text-zinc-400 hover:text-zinc-100 rounded-lg hover:bg-white/[0.06] transition-colors shrink-0"
          >
            <X class="w-4 h-4" aria-hidden="true" />
          </button>
        {/if}
      </div>

      <!-- Body -->
      <div class="p-5 space-y-4">
        {#if !isComplete && !error}
          <div class="space-y-2.5 p-3.5 rounded-xl bg-[#111113] border border-white/[0.08]">
            <div class="flex items-center justify-between gap-2 text-xs text-zinc-200">
              <span class="font-medium truncate">{activeStage.title}</span>
              <span class="font-mono text-[11px] text-zinc-400 shrink-0">
                {Math.min(currentStep, 3)} / 3
              </span>
            </div>

            <div class="w-full h-1.5 bg-white/[0.08] rounded-full overflow-hidden">
              <div
                class="h-full bg-zinc-100 rounded-full transition-all duration-300"
                style="width: {progressPercent}%"
              ></div>
            </div>

            <p class="text-[11px] font-mono text-zinc-400 truncate">
              {activeStage.desc}
            </p>
          </div>
        {:else if isComplete && !error}
          <div class="p-3.5 rounded-xl bg-[#111113] border border-white/[0.08] space-y-1.5">
            <div class="flex items-center gap-1.5 text-xs font-medium text-emerald-300">
              <CheckCircle2 class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
              <span>Bundle saved</span>
            </div>
            <div class="font-mono text-[11px] text-zinc-300 break-all select-all">
              {bundlePath}
            </div>
          </div>

          <div class="flex items-center gap-2">
            {#if onLaunch}
              <button
                type="button"
                onclick={() => onLaunch(bundlePath)}
                class="flex-1 inline-flex items-center justify-center gap-1.5 min-h-[36px] px-4 py-2 rounded-lg bg-zinc-100 hover:bg-white text-xs font-semibold text-zinc-950 transition-colors"
              >
                <Rocket class="w-3.5 h-3.5" aria-hidden="true" />
                <span>Launch</span>
              </button>
            {/if}

            {#if onReveal}
              <button
                type="button"
                onclick={() => onReveal(bundlePath)}
                class="inline-flex items-center justify-center gap-1.5 min-h-[36px] px-3.5 py-2 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-xs font-medium text-zinc-200 border border-white/[0.09] transition-colors"
              >
                <FolderOpen class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>Finder</span>
              </button>
            {/if}

            <button
              type="button"
              onclick={onClose}
              class="min-h-[36px] px-3.5 py-2 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] border border-white/[0.09] text-xs font-medium text-zinc-300 hover:text-zinc-100 transition-colors"
            >
              Done
            </button>
          </div>
        {:else if error}
          <div class="p-3.5 rounded-xl bg-[#111113] border border-rose-500/35 space-y-1.5">
            <div class="text-xs font-medium text-rose-300">Build error</div>
            <div class="font-mono text-[11px] text-zinc-300 break-all select-all">
              {error}
            </div>
          </div>

          <div class="flex justify-end">
            <button
              type="button"
              onclick={onClose}
              class="min-h-[36px] px-4 py-2 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] border border-white/[0.09] text-zinc-200 text-xs font-medium transition-colors"
            >
              Close
            </button>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
