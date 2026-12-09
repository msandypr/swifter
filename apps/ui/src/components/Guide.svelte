<script lang="ts">
  import { BookOpen, FolderInput, SlidersHorizontal, PackageCheck } from 'lucide-svelte';

  const steps = [
    {
      icon: FolderInput,
      title: '1. Choose a file or folder',
      desc: 'Pick a Windows .exe, setup installer, or game folder.'
    },
    {
      icon: SlidersHorizontal,
      title: '2. Automatic setup',
      desc: 'Swifter picks the best graphics and screen settings.'
    },
    {
      icon: PackageCheck,
      title: '3. Open on your Mac',
      desc: 'Saves a ready-to-launch app straight to Applications.'
    }
  ];
</script>

<section aria-label="How Swifter works" class="w-full text-zinc-300">
  <div class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
    <div class="px-4 py-2 border-b border-white/[0.06] flex items-center gap-2">
      <BookOpen class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
      <h3 class="text-xs font-semibold text-zinc-200">How it works</h3>
    </div>

    <ol class="grid grid-cols-1 sm:grid-cols-3 divide-y sm:divide-y-0 sm:divide-x divide-white/[0.07]">
      {#each steps as step}
        {@const StepIcon = step.icon}
        <li class="px-4 py-3 space-y-1">
          <div class="flex items-center gap-2">
            <StepIcon class="w-3.5 h-3.5 text-zinc-300 shrink-0" aria-hidden="true" />
            <span class="text-xs font-semibold text-zinc-100">{step.title}</span>
          </div>
          <p class="text-xs text-zinc-400 leading-relaxed">
            {step.desc}
          </p>
        </li>
      {/each}
    </ol>
  </div>
</section>
