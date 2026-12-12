<script lang="ts" module>
 export type DetailPriority = 'standard' | 'important' | 'attention';
</script>

<script lang="ts">
 import type { Snippet } from 'svelte';
 import { ArrowUpRight, CircleAlert } from '@lucide/svelte';
 import { Button } from './button/index.js';

 let {
  priority = 'standard', icon, controlId, ref = $bindable(null), onclick, children
 }: {
  priority?: DetailPriority;
  icon?: typeof CircleAlert;
  controlId?: string;
  ref?: HTMLButtonElement | null;
  onclick: (event: MouseEvent) => void;
  children: Snippet;
 } = $props();

 let Glyph = $derived(icon ?? (priority === 'attention' ? CircleAlert : priority === 'important' ? ArrowUpRight : undefined));
</script>

<Button
 variant="outline"
 class="detail-trigger"
 data-detail-priority={priority}
 bind:ref
 aria-haspopup="dialog"
 aria-controls={controlId}
 {onclick}
>
 {#if Glyph}<Glyph size={20} class="size-5 detail-icon" aria-hidden="true" />{/if}
 {@render children()}
</Button>

<style>
 :global(button.detail-trigger) {
  height: auto;
  min-height: 44px;
  max-width: 100%;
  padding: 10px 14px;
  gap: 8px;
  white-space: normal;
  text-align: left;
 }
 :global(button.detail-trigger:focus-visible) {
  outline: 2px solid var(--ring);
  outline-offset: 3px;
 }
 :global(button.detail-trigger[data-detail-priority='important']),
 :global(button.detail-trigger[data-detail-priority='attention']) {
  font-weight: 650;
  color: var(--foreground);
  border-color: var(--border);
  border-inline-start: 3px solid var(--detail-mark);
  background: var(--detail-surface);
 }
 :global(button.detail-trigger[data-detail-priority='important']) {
  --detail-mark: var(--text-accent);
  --detail-surface: var(--summary-background);
  --detail-hover: var(--secondary);
 }
 :global(button.detail-trigger[data-detail-priority='attention']) {
  --detail-mark: var(--attention-ink);
  --detail-surface: var(--attention-background);
  --detail-hover: var(--attention-hover);
 }
 :global(button.detail-trigger[data-detail-priority='important']:hover),
 :global(button.detail-trigger[data-detail-priority='attention']:hover) {
  background: var(--detail-hover);
 }
 :global(button.detail-trigger .detail-icon) {
  color: var(--detail-mark, var(--text-accent));
 }
</style>
