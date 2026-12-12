<script lang="ts">
 import { ArrowRight, FileText } from '@lucide/svelte';
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import type { FinanceReportInput, MeterAvailability } from '#lib/types/energy.js';

 let {
  id, availability, from, to, pro, financeInput = null, featured = false
 }: {
  id: string;
  availability: MeterAvailability;
  from: string;
  to: string;
  pro: boolean;
  financeInput?: FinanceReportInput | null;
  featured?: boolean;
 } = $props();

 let open = $state(false);
 const reportsModule = () => import('./energy-reports.svelte');
</script>

<DetailDialog {id} class={featured ? 'report-entry featured' : 'report-entry'} bind:open title="Poročila in izvoz" priority={featured ? 'important' : 'standard'} icon={FileText} wide>
 {#snippet label()}
  {#if featured}
   <span class="entry-copy">
    <strong>Poročila in izvoz</strong>
    <span>Povzetek izbranega obdobja v PDF, Excelu ali CSV.</span>
   </span>
   <span class="entry-action">Pripravi poročilo <ArrowRight size={18} aria-hidden="true" /></span>
  {:else}
   Poročila in izvoz
  {/if}
 {/snippet}
 {#if open}
  {#await reportsModule()}
   <p role="status">Nalagam nastavitve poročila …</p>
  {:then {default: Reports}}
   <Reports {availability} {from} {to} {pro} {financeInput} />
  {:catch}
   <p role="alert">Poročil ni mogoče odpreti. Osvežite stran.</p>
  {/await}
 {/if}
</DetailDialog>

<style>
 :global(.report-entry) { margin: 28px 0; min-width: 0; }
 :global(.report-entry.featured > .detail-trigger) {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 12px 16px;
  width: 100%;
  padding: 18px 22px;
  border-radius: 6px;
 }
 .entry-copy { display: grid; gap: 3px; white-space: normal; }
 .entry-copy strong { font-size: 18px; font-weight: 600; }
 .entry-copy span { color: var(--muted-foreground); font-size: 15px; font-weight: 400; }
 .entry-action {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--text-accent);
  font-size: 16px;
  font-weight: 600;
 }
 @media (max-width: 600px) {
  :global(.report-entry.featured > .detail-trigger) {
   grid-template-columns: auto minmax(0, 1fr);
   padding: 14px 16px;
   gap: 8px 12px;
  }
  .entry-action { grid-column: 2; justify-self: start; white-space: normal; }
 }
</style>
