<script lang="ts">
	import { onMount } from 'svelte';
	import { RefreshCw } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { getHealth, getMeters } from '#lib/api/client.js';
	import type { Meter } from '#lib/types/energy.js';

	type Status = 'idle' | 'loading' | 'ready' | 'error';
	let healthStatus = $state<Status>('idle');
	let metersStatus = $state<Status>('idle');
	let healthError = $state('');
	let metersError = $state('');
	let meters = $state<Meter[]>([]);
	let checkedAt = $state('');
	let loading = $derived(healthStatus === 'loading' || metersStatus === 'loading');
	let controller: AbortController | undefined;

	async function refresh() {
		controller?.abort();
		const current = new AbortController();
		controller = current;
		healthStatus = 'loading';
		metersStatus = 'loading';
		healthError = '';
		metersError = '';
		meters = [];
		checkedAt = '';

		await Promise.allSettled([
			getHealth(fetch, current.signal).then(() => {
				if (!current.signal.aborted) healthStatus = 'ready';
			}).catch((error: unknown) => {
				if (current.signal.aborted) return;
				healthStatus = 'error';
				healthError = error instanceof Error ? error.message : 'Preverjanje ni uspelo.';
			}),
			getMeters(fetch, current.signal).then((data) => {
				if (current.signal.aborted) return;
				meters = data;
				metersStatus = 'ready';
			}).catch((error: unknown) => {
				if (current.signal.aborted) return;
				metersStatus = 'error';
				metersError = error instanceof Error ? error.message : 'Nalaganje ni uspelo.';
			})
		]);

		if (!current.signal.aborted) checkedAt = new Intl.DateTimeFormat('sl-SI', { hour: '2-digit', minute: '2-digit', second: '2-digit' }).format(new Date());
	}

	onMount(() => {
		void refresh();
		return () => controller?.abort();
	});
</script>

<section id="connection" aria-labelledby="connection-title" class="connection">
	<div class="connection-heading">
		<div><h2 id="connection-title">Povezava z backendom</h2><p>Odgovori Rust API-ja. Zgornji graf še vedno uporablja ločen demo izsek.</p></div>
		<Button variant="outline" size="sm" onclick={() => void refresh()} disabled={loading}><RefreshCw size={15} />{loading ? 'Preverjam …' : 'Preveri znova'}</Button>
	</div>
	<div class="endpoint-grid" aria-live="polite" aria-atomic="true" aria-busy={loading}>
		<div class="endpoint">
			<div class="endpoint-title"><h3>Delovanje strežnika</h3><code>GET /api/health</code></div>
			{#if healthStatus === 'ready'}<p class="result"><span class="status-mark"></span>Strežnik se odziva</p><p class="detail">Status: ok. To še ne potrjuje povezave z MySQL.</p>
			{:else if healthStatus === 'error'}<p class="error-label">Preverjanje ni uspelo</p><p class="detail">{healthError}</p>
			{:else}<p class="detail">{healthStatus === 'loading' ? 'Čakam na odgovor strežnika …' : 'Preverjanje se začne ob odprtju strani.'}</p>{/if}
		</div>
		<div class="endpoint">
			<div class="endpoint-title"><h3>Merilna mesta iz API-ja</h3><code>GET /api/meters</code></div>
			{#if metersStatus === 'ready'}
				{#if meters.length}<ul>{#each meters as meter (meter.id)}<li><strong>{meter.name}</strong><span>ID {meter.id}</span></li>{/each}</ul>
				{:else}<p class="detail">API je vrnil prazen seznam merilnih mest.</p>{/if}
				<p class="detail">Vir teh imen je API. Ali jih bere iz MySQL, določa izvedba backenda.</p>
			{:else if metersStatus === 'error'}<p class="error-label">Merilnih mest ni mogoče naložiti</p><p class="detail">{metersError}</p>
			{:else}<p class="detail">{metersStatus === 'loading' ? 'Nalagam merilna mesta …' : 'Čakam na preverjanje.'}</p>{/if}
		</div>
	</div>
	<p class="connection-footnote">{checkedAt ? `Zadnje preverjanje ob ${checkedAt}. ` : ''}Zahtevi /api/health in /api/meters se posredujeta Rust backendu. Podatkov ob napaki ne nadomestimo z demo seznamom.</p>
</section>

<style>
	.connection { margin: 0 0 35px; padding-top: 27px; border-top: 1px solid var(--brand-border); }
	.connection-heading { display: flex; justify-content: space-between; align-items: flex-start; gap: 20px; margin-bottom: 22px; }
	h2 { font-size: 20px; font-weight: 550; letter-spacing: -0.5px; margin: 0; }
	.connection-heading p { margin: 7px 0 0; color: var(--brand-sage); font-size: 14px; line-height: 1.6; }
	.endpoint-grid { display: grid; grid-template-columns: 1fr 1fr; border: 1px solid var(--brand-border); }
	.endpoint { padding: 20px; min-width: 0; }
	.endpoint + .endpoint { border-left: 1px solid var(--brand-border); }
	.endpoint-title { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 8px; }
	h3 { margin: 0; font-size: 16px; font-weight: 550; }
	code { font-size: 12px; color: var(--brand-sage); }
	.result { display: flex; align-items: center; gap: 8px; margin: 17px 0 0; font-size: 14px; color: var(--brand-olive); }
	.status-mark { width: 7px; height: 7px; border-radius: 50%; background: var(--brand-olive); }
	.detail { margin: 10px 0 0; color: var(--brand-sage); font-size: 14px; line-height: 1.6; }
	.error-label { margin: 17px 0 0; color: var(--brand-forest); font-size: 14px; font-weight: 600; text-decoration: underline; text-decoration-color: var(--brand-lime); text-underline-offset: 5px; }
	ul { margin: 14px 0 0; padding: 0; list-style: none; max-height: 240px; overflow-y: auto; }
	li { display: flex; align-items: baseline; justify-content: space-between; gap: 16px; padding: 9px 0; border-bottom: 1px solid var(--brand-border); font-size: 14px; }
	li strong { font-weight: 500; overflow-wrap: anywhere; }
	li span { color: var(--brand-sage); white-space: nowrap; }
	.connection-footnote { font-size: 12px; color: var(--brand-sage); line-height: 1.7; margin: 12px 0 0; }
	@media (max-width: 650px) { .connection-heading { flex-direction: column; } .endpoint-grid { grid-template-columns: 1fr; } .endpoint + .endpoint { border-left: 0; border-top: 1px solid var(--brand-border); } }
</style>
