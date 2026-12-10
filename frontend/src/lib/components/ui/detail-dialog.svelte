<script lang="ts">
 import type { Snippet } from 'svelte';
 import { Button } from './button/index.js';
 import { closeOnBackdrop } from './close-on-backdrop.js';

 let {
  title,
  id,
  class: className,
  wide = false,
  open = $bindable(false),
  label,
  children
 }: {
  title: string;
  id?: string;
  class?: string;
  wide?: boolean;
  open?: boolean;
  label?: Snippet;
  children: Snippet;
 } = $props();

 const uid = $props.id();
 let dialog = $state<HTMLDialogElement>();
 let trigger: HTMLButtonElement | null = $state(null);

 $effect(() => {
  if (!dialog) return;
  if (open && !dialog.open) dialog.showModal();
  if (!open && dialog.open) dialog.close();
 });

 function closed() {
  if (dialog?.open) return;
  open = false;
  const active = document.activeElement;
  if (!active || active === document.body || !active.getClientRects().length || active.closest('[inert]')) {
   trigger?.focus();
  }
 }
</script>

<div {id} class={className}>
 <Button variant="outline" class="detail-trigger" bind:ref={trigger} aria-haspopup="dialog" aria-controls={`${uid}-dialog`} onclick={() => open = true}>
  {#if label}{@render label()}{:else}{title}{/if}
 </Button>
 <dialog bind:this={dialog} use:closeOnBackdrop id={`${uid}-dialog`} aria-labelledby={`${uid}-title`} class:wide onclose={closed}>
  <header>
   <h2 id={`${uid}-title`}>{title}</h2>
   <Button variant="outline" onclick={() => dialog?.close()}>Zapri</Button>
  </header>
  <div class="detail-content">{@render children()}</div>
 </dialog>
</div>

<style>
 :global(button.detail-trigger) {
  height: auto;
  min-height: 44px;
  max-width: 100%;
  padding: 10px 14px;
  white-space: normal;
  text-align: left;
 }
 dialog {
  width: min(42rem, calc(100vw - 32px));
  max-height: calc(100dvh - 32px);
  margin: auto;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--background);
  color: var(--foreground);
  overflow: auto;
  overscroll-behavior: contain;
 }
 dialog.wide { width: min(72rem, calc(100vw - 32px)); }
 dialog::backdrop { background: rgb(0 0 0 / 0.55); }
 header {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  gap: 12px 20px;
  align-items: flex-start;
  justify-content: space-between;
  flex-wrap: wrap;
  background: var(--background);
  padding: 24px 24px 12px;
 }
 header h2 { font-size: 24px; font-weight: 550; line-height: 1.4; overflow-wrap: anywhere; }
 header :global(button) { min-height: 44px; }
 .detail-content { padding: 0 24px 24px; min-width: 0; }
 @media (max-width: 600px) {
  dialog, dialog.wide { width: calc(100vw - 16px); max-height: calc(100dvh - 16px); }
  header { padding: 16px 16px 12px; }
  header h2 { font-size: 20px; }
  .detail-content { padding: 0 16px 16px; }
 }
</style>
