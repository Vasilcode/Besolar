<script lang="ts">
	import { onMount, tick } from 'svelte';
	import type { PageProps } from './$types';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.js';
	import { calendarLabel } from '#lib/charts/overview.js';

	let { data }: PageProps = $props();

	interface Connection {
		meterId: number;
		eimm: string;
		status: 'v_teku' | 'uspesen' | 'prazno' | 'napaka' | 'preklican' | 'prekinjen' | null;
		from: string | null;
		to: string | null;
		processedThrough: string | null;
		readings: number | null;
		message: string | null;
		latestDate: string | null;
		lastSuccessAt: string | null;
		autoRefresh: boolean;
	}

	const statusText: Record<NonNullable<Connection['status']>, string> = {
		v_teku: 'Uvoz poteka',
		uspesen: 'Uvoz je končan',
		prazno: 'Za izbrano obdobje ni meritev',
		napaka: 'Uvoz se je ustavil',
		preklican: 'Uvoz je preklican',
		prekinjen: 'Uvoz je bil prekinjen'
	};

	const dateTime = new Intl.DateTimeFormat('sl-SI', {
		dateStyle: 'medium', timeStyle: 'short', timeZone: 'Europe/Ljubljana'
	});
	let connections = $state<Connection[]>([]);
	let autoAvailable = $state(false);
	let loading = $state(true);
	let pending = $state(false);
	let checking = $state(false);
	let listError = $state('');
	let error = $state('');
	let errorElement = $state<HTMLParagraphElement>();
	let notice = $state('');
	let checkedMeter = $state<number | null>(null);
	let connectEimm = $state('');
	let connectToken = $state('');
	let autoRefresh = $state(false);
	let importMeter = $state<number | null>(null);
	let from = $state('');
	let to = $state('');
	let importToken = $state('');
	let watched = $derived(connections.some((item) => item.status === 'v_teku'));

	async function call(endpoint: string, payload?: Record<string, unknown>, signal?: AbortSignal) {
		const response = await fetch(`/api/moj-elektro/${endpoint}`, {
			method: payload ? 'POST' : 'GET',
			headers: payload ? { 'Content-Type': 'application/json' } : undefined,
			body: payload ? JSON.stringify(payload) : undefined,
			cache: 'no-store',
			signal
		});
		if (!response.ok) {
			const result = await response.json().catch(() => null);
			throw new Error(result?.error ?? 'Zahteve ni bilo mogoče obdelati.');
		}
		return response.json();
	}

	let refreshController: AbortController | undefined;
	async function refresh() {
		refreshController?.abort();
		const controller = new AbortController();
		refreshController = controller;
		try {
			const result = await call('connections', undefined, controller.signal);
			if (controller.signal.aborted) return;
			connections = result.connections;
			autoAvailable = result.autoRefreshAvailable;
			listError = '';
		} catch (reason) {
			if (!controller.signal.aborted) listError = reason instanceof Error ? reason.message : 'Povezav ni mogoče prebrati.';
		} finally {
			if (!controller.signal.aborted) {
				loading = false;
				refreshController = undefined;
			}
		}
	}

	onMount(() => {
		if (!data.user) return;
		void refresh();
		const timer = window.setInterval(() => {
			if (watched && !pending && !refreshController && document.visibilityState === 'visible') void refresh();
		}, 3500);
		const onFocus = () => { if (!pending) void refresh(); };
		window.addEventListener('focus', onFocus);
		return () => {
			window.clearInterval(timer);
			window.removeEventListener('focus', onFocus);
			refreshController?.abort();
		};
	});

	async function submit(endpoint: string, payload: Record<string, unknown>) {
		if (pending) return;
		pending = true;
		notice = '';
		error = '';
		try {
			const result = await call(endpoint, payload);
			if (endpoint === 'connect') {
				checkedMeter = result.meterId;
				connectToken = '';
				connectEimm = '';
				autoRefresh = false;
				notice = 'Dostop do merilnega mesta je potrjen. Začeli smo uvoz zadnjih sedmih dni.';
			} else if (endpoint === 'import') {
				importToken = '';
				importMeter = null;
				notice = 'Začeli smo uvoz izbranega obdobja.';
			} else if (endpoint === 'disconnect') {
				notice = 'Samodejno osveževanje je izklopljeno, shranjeni žeton pa odstranjen.';
			} else {
				notice = 'Uvoz je preklican. Že prenesene meritve ostanejo v pregledu.';
			}
			await refresh();
		} catch (reason) {
			error = reason instanceof Error ? reason.message : 'Zahteve ni bilo mogoče obdelati. Poskusite znova.';
			await tick();
			errorElement?.focus();
		} finally {
			pending = false;
			checking = false;
		}
	}

	function prepareImport(entry: Connection) {
		const opening = importMeter !== entry.meterId;
		importMeter = opening ? entry.meterId : null;
		from = entry.from ?? '';
		to = entry.to ?? '';
		importToken = '';
		error = '';
	}

	function replaceToken(entry: Connection) {
		connectEimm = entry.eimm;
		connectToken = '';
		autoRefresh = entry.autoRefresh;
		document.getElementById('access-token')?.focus();
	}
</script>

<svelte:head>
	<title>Poveži Moj Elektro | elektrarna.si</title>
	<meta name="description" content="Povežite svoje merilno mesto in uvozite meritve iz portala Moj Elektro." />
</svelte:head>

<div class="data-page">
	<header>
		<a href="/" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a>
		<ThemeToggle />
	</header>

	<main>
		<a class="text-link" href="/profil">← Nazaj na profil</a>
		<h1>Poveži Moj Elektro</h1>
		<p class="intro">Prenesite meritve svojega merilnega mesta v Elektrarno.si in jih odprite v dnevnem pregledu.</p>
		<p><a class="text-link" href="/podatki/datoteka">Naloži datoteko z meritvami brez žetona</a></p>

		{#if !data.user}
			<section aria-labelledby="sign-in">
				<h2 id="sign-in">Prijavite se v Elektrarno.si</h2>
				<p>Uvožene meritve bodo povezane z vašim računom.</p>
				<a class={buttonVariants()} href="/prijava">Prijava v Elektrarno.si</a>
			</section>
		{:else}
			<section aria-labelledby="connect">
				<h2 id="connect">Dodajte merilno mesto</h2>
				<ol>
					<li>Odprite <a class="text-link" href="https://mojelektro.si/" target="_blank" rel="noopener noreferrer">Moj Elektro (nov zavihek)</a> in se prijavite.</li>
					<li>Pri svojem merilnem mestu poiščite oznako <strong>EIMM</strong>. Videti je na primer kot 4-123456.</li>
					<li>V razdelku <strong>API storitve</strong> ustvarite žeton in ga takoj kopirajte.</li>
				</ol>
				<form onsubmit={(event) => {
					event.preventDefault();
					checking = true;
					void submit('connect', { eimm: connectEimm.trim(), token: connectToken.trim(), autoRefresh });
				}}>
					<fieldset disabled={pending}>
						<label for="eimm">Številka merilnega mesta (EIMM)</label>
						<input id="eimm" type="text" bind:value={connectEimm} placeholder="4-123456" autocomplete="off" maxlength="50" required />
						<label for="access-token">Žeton iz portala Moj Elektro</label>
						<input id="access-token" type="password" bind:value={connectToken} autocomplete="off" maxlength="4096" required />
						{#if autoAvailable}
							<label class="checkbox"><input type="checkbox" bind:checked={autoRefresh}/> Samodejno osvežuj meritve</label>
						{/if}
						<p class="muted">{autoRefresh ? 'Žeton bomo šifrirano shranili za dnevno osveževanje.' : 'Žeton bomo uporabili za ta uvoz.'} Najprej uvozimo zadnjih sedem zaključenih dni. Daljše obdobje lahko izberete pozneje.</p>
						<Button type="submit">{checking ? 'Preverjam dostop …' : 'Preveri dostop in uvozi meritve'}</Button>
					</fieldset>
				</form>
			</section>

			{#if error}<p class="feedback" role="alert" tabindex="-1" bind:this={errorElement}>{error}</p>{/if}
			<p class:feedback={notice} role="status">{notice}</p>

			<section aria-labelledby="connections" aria-busy={loading}>
				<h2 id="connections">Vaša merilna mesta</h2>
				{#if listError}
					<p role="alert">{listError}</p>
					<Button variant="outline" onclick={refresh}>Poskusi znova</Button>
				{:else if loading}
					<p>Nalagam merilna mesta …</p>
				{:else if !connections.length}
					<p>Dodano merilno mesto in potek uvoza se prikažeta tukaj.</p>
				{/if}
				{#if watched}<p class="muted">Uvoz se nadaljuje tudi, če zaprete stran.</p>{/if}
				{#each connections as entry (entry.meterId)}
					<article>
						<h3>Merilno mesto {entry.eimm}</h3>
						<div class="status" role="status">
							{#if checkedMeter === entry.meterId}<span>Dostop je potrjen.</span>{/if}
							{#if entry.status}<strong>{statusText[entry.status]}</strong>{/if}
							{#if entry.from && entry.to}<span>{calendarLabel(entry.from)} – {calendarLabel(entry.to)}</span>{/if}
							{#if entry.status === 'v_teku' && entry.processedThrough}<span>Prebrano do {calendarLabel(entry.processedThrough)}.</span>{/if}
							{#if entry.readings}<span>Preneseni odčitki: {entry.readings.toLocaleString('sl-SI')}</span>{/if}
							{#if entry.message}<span>{entry.message}</span>{/if}
						</div>
						<dl>
							{#if entry.latestDate}<div><dt>Meritve na voljo do</dt><dd>{calendarLabel(entry.latestDate)}</dd></div>{/if}
							{#if entry.lastSuccessAt}<div><dt>Zadnje uspešno preverjanje</dt><dd>{dateTime.format(new Date(entry.lastSuccessAt))}</dd></div>{/if}
							<div><dt>Samodejno osveževanje</dt><dd>{entry.autoRefresh ? 'Vklopljeno' : 'Izklopljeno'}</dd></div>
						</dl>
						<div class="actions">
							{#if entry.latestDate}
								<a class={buttonVariants()} href={`/?meter=${entry.meterId}`}>Odpri dnevni pregled</a>
							{/if}
							{#if entry.status === 'v_teku'}
								<Button variant="outline" disabled={pending} onclick={() => submit('cancel', { meterId: entry.meterId })}>Prekliči uvoz</Button>
							{:else}
								<Button variant="outline" disabled={pending} aria-expanded={importMeter === entry.meterId} onclick={() => prepareImport(entry)}>Uvozi drugo obdobje</Button>
								<Button variant="ghost" disabled={pending} onclick={() => replaceToken(entry)}>{entry.autoRefresh ? 'Zamenjaj žeton' : 'Ponovno poveži'}</Button>
							{/if}
							{#if entry.autoRefresh}
								<Button variant="ghost" disabled={pending} onclick={() => submit('disconnect', { meterId: entry.meterId })}>Odklopi osveževanje</Button>
							{/if}
						</div>

						{#if importMeter === entry.meterId && entry.status !== 'v_teku'}
							<form aria-label={`Uvoz za merilno mesto ${entry.eimm}`} onsubmit={(event) => {
								event.preventDefault();
								void submit('import', { meterId: entry.meterId, from, to, token: importToken.trim() || null });
							}}>
								<fieldset disabled={pending}>
									<div class="dates">
										<div><label for="from">Prvi dan</label><input id="from" type="date" bind:value={from} required /></div>
										<div><label for="to">Zadnji dan</label><input id="to" type="date" bind:value={to} min={from || undefined} required /></div>
									</div>
									{#if !entry.autoRefresh}
										<label for="import-token">Žeton iz portala Moj Elektro</label>
										<input id="import-token" type="password" bind:value={importToken} autocomplete="off" maxlength="4096" required />
									{/if}
									<p class="muted">Izberete lahko do 1096 dni. Zadnji datum je lahko včeraj.</p>
									<Button type="submit">Uvozi meritve</Button>
								</fieldset>
							</form>
						{/if}
					</article>
				{/each}
			</section>
		{/if}
	</main>
</div>

<style>
	.data-page { max-width: 1080px; margin: auto; padding: 0 clamp(16px, 4vw, 28px); }
	header { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 24px 0; border-bottom: 1px solid var(--border); }
	header a { display: block; width: 190px; max-width: 55%; }
	main { max-width: 760px; margin: 34px auto 72px; }
	h1 { margin: 18px 0 8px; font-size: clamp(29px, 6vw, 40px); line-height: 1.15; font-weight: 580; }
	h2 { font-size: 23px; font-weight: 580; margin-bottom: 10px; }
	h3 { font-size: 20px; font-weight: 570; }
	p, li, label, dd, dt { font-size: 16px; line-height: 1.6; }
	.intro, .muted, dt { color: var(--muted-foreground); }
	.text-link { color: var(--text-accent); text-decoration: underline; text-underline-offset: 3px; }
	section { margin-top: 40px; }
	section > a { margin-top: 14px; }
	ol { list-style: decimal; padding-inline-start: 24px; margin: 12px 0 24px; }
	li { padding-inline-start: 4px; margin: 5px 0; }
	fieldset { min-width: 0; }
	form { margin-top: 18px; }
	label { display: block; margin-top: 14px; font-weight: 550; }
	input:not([type=checkbox]) { min-height: 46px; width: 100%; max-width: 390px; padding: 8px 12px; margin-top: 5px; border: 1px solid var(--border); border-radius: 6px; background: var(--background); color: var(--foreground); font-size: 16px; }
	.checkbox { display: flex; align-items: center; gap: 10px; min-height: 44px; }
	.checkbox input { width: 19px; height: 19px; accent-color: var(--text-accent); }
	form p { margin: 12px 0; }
	.feedback { border-inline-start: 3px solid var(--text-accent); padding: 12px 16px; background: var(--secondary); margin-top: 20px; }
	article { border-top: 1px solid var(--border); margin-top: 18px; padding-top: 20px; }
	.status { display: grid; gap: 2px; margin: 10px 0; line-height: 1.6; }
	dl div { display: flex; align-items: baseline; flex-wrap: wrap; column-gap: 16px; justify-content: space-between; margin-block: 4px; }
	.actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 14px; }
	.dates { display: grid; grid-template-columns: repeat(auto-fit, minmax(155px, 1fr)); gap: 12px; }
	:global(.data-page button), :global(.data-page a[data-slot="button"]) { min-height: 44px; white-space: normal; }
</style>
