<script lang="ts">
	import { onDestroy, tick } from 'svelte';
	import type { PageProps } from './$types';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.js';
	import { calendarLabel } from '#lib/charts/overview.js';
	import {
		MAX_CSV_BYTES, importFile, previewFile, type FilePreview, type SavedFile
	} from '#lib/api/measurement-file.js';

	let { data }: PageProps = $props();
	let file = $state<File>();
	let preview = $state<FilePreview>();
	let saved = $state<SavedFile>();
	let busy = $state<'preview' | 'import'>();
	let message = $state('');
	let controller: AbortController | undefined;
	const labels = { import: 'Prevzem iz omrežja', export: 'Oddaja v omrežje', power: 'Povprečna moč prevzema' };
	const number = new Intl.NumberFormat('sl-SI');

	onDestroy(() => controller?.abort());

	function choose(event: Event & { currentTarget: HTMLInputElement }) {
		file = event.currentTarget.files?.[0];
		preview = undefined;
		saved = undefined;
		message = '';
		if (!file) return;
		if (!file.name.toLowerCase().endsWith('.csv') || file.size === 0) {
			message = 'Izberite izvirno datoteko .csv, ki ste jo prenesli iz portala Moj Elektro.';
			file = undefined;
		} else if (file.size > MAX_CSV_BYTES) {
			message = 'Datoteka je večja od 12 MiB. Na portalu izvozite krajše obdobje.';
			file = undefined;
		}
	}

	async function submit(action: 'preview' | 'import') {
		if (!file || busy || (action === 'import' && !preview)) return;
		const selectedFile = file;
		const confirmation = preview?.confirmation;
		controller = new AbortController();
		const { signal } = controller;
		busy = action;
		message = '';
		if (action === 'preview') saved = undefined;
		try {
			if (action === 'import' && confirmation) {
				saved = await importFile(selectedFile, confirmation, signal);
				preview = undefined;
			} else {
				preview = await previewFile(selectedFile, signal);
			}
			await tick();
			document.getElementById(action === 'import' ? 'saved-title' : 'preview-title')?.focus();
		} catch (reason) {
			if (!signal.aborted) {
				message = reason instanceof Error ? reason.message : 'Datoteke ni mogoče obdelati.';
				await tick();
				document.getElementById('file-error')?.focus();
			}
		} finally {
			busy = undefined;
		}
	}
</script>

<svelte:head>
	<title>Naloži datoteko z meritvami | elektrarna.si</title>
	<meta name="description" content="Uvozite 15-minutne meritve iz datoteke CSV portala Moj Elektro." />
</svelte:head>

<div class="data-page">
	<header>
		<a href="/" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a>
		<ThemeToggle />
	</header>

	<main>
		<a class="text-link" href="/profil#dodaj-podatke">← Nazaj na dodajanje podatkov</a>
		<h1>Naloži datoteko z meritvami</h1>
		<p class="intro">Za uvoz iz datoteke potrebujete izvoz CSV iz Moj Elektro. Uvoz lahko pripravite brez žetona.</p>

		{#if !data.user}
			<section aria-labelledby="file-signin">
				<h2 id="file-signin">Prijavite se v Elektrarno.si</h2>
				<p>Meritve bodo dostopne v vašem računu.</p>
				<a class={buttonVariants()} href="/prijava">Prijava v Elektrarno.si</a>
			</section>
		{:else}
			<section aria-labelledby="export-help">
				<h2 id="export-help">Kako prenesete datoteko</h2>
				<ol>
					<li>Odprite <a class="text-link" href="https://mojelektro.si/" target="_blank" rel="noopener noreferrer">Moj Elektro (nov zavihek)</a> in se prijavite.</li>
					<li>Izberite svoje merilno mesto in odprite <strong>15 minutni podatki</strong>.</li>
					<li>Izberite obdobje in kliknite <strong>Izvozi CSV</strong>. Datoteka je običajno v mapi Prenosi.</li>
				</ol>
				<p>Datoteko vam lahko pripravi tudi oseba, ki ima dostop do vašega merilnega mesta v Moj Elektro.</p>
				<p><a class="text-link" href="https://www.agen-rs.si/documents/418034/0/PSO_UporabniskaNavodila_Izvoz_15min-profila-odjema_V1-0_20231226.pdf/0dc0ba4d-173f-458b-8e55-a979e4530540#page=3" target="_blank" rel="noopener noreferrer">Navodila za izvoz s slikami (PDF, nov zavihek)</a></p>
			</section>

			<section aria-labelledby="file-heading">
				<h2 id="file-heading">Izberite preneseni CSV</h2>
				<label for="measurement-file">Datoteka z meritvami</label>
				<input id="measurement-file" type="file" accept=".csv,text/csv" onchange={choose} disabled={Boolean(busy)} aria-describedby="file-help" />
				<p id="file-help" class="muted">Naložite CSV do 12 MiB v obliki, v kateri ste ga prenesli.</p>
				<Button disabled={!file || Boolean(busy)} onclick={() => submit('preview')}>
					{busy === 'preview' ? 'Preverjam datoteko …' : 'Predogled meritev'}
				</Button>
			</section>

			{#if message}
				<p id="file-error" class="feedback" role="alert" tabindex="-1">{message}</p>
			{/if}

			{#if preview}
				<section aria-labelledby="preview-title" aria-busy={busy === 'import'}>
					<h2 id="preview-title" tabindex="-1">Preverite meritve pred uvozom</h2>
					<dl>
						<div><dt>Merilno mesto (EIMM)</dt><dd>{preview.eimm}</dd></div>
						<div><dt>Obdobje v datoteki</dt><dd>{calendarLabel(preview.from)}{#if preview.to !== preview.from} – {calendarLabel(preview.to)}{/if}</dd></div>
					</dl>
					<div class="table-wrap">
						<table>
							<thead><tr><th scope="col">Vrsta meritve</th><th scope="col">Na voljo</th><th scope="col">Manjka</th></tr></thead>
							<tbody>
								{#each preview.series as series (series.kind)}
									<tr>
										<th scope="row">{labels[series.kind]}</th>
										<td>{number.format(series.readings)}</td>
										<td>{number.format(series.missingIntervals)}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					{#if preview.duplicates}
						<p class="muted">Enaki ponovljeni odčitki, upoštevani enkrat: {number.format(preview.duplicates)}.</p>
					{/if}
					{#if preview.ambiguousRows}
						<p class="feedback">Za {number.format(preview.ambiguousRows)} vrstic v ponovljeni jesenski uri časa ni mogoče zanesljivo določiti. Te vrstice bodo izpuščene.</p>
					{/if}
					<p class="muted">Za osvežitev meritev pozneje naložite nov CSV za isto merilno mesto.</p>
					<Button onclick={() => submit('import')} disabled={Boolean(busy)}>
						{busy === 'import' ? 'Shranjujem meritve …' : 'Potrdi uvoz meritev'}
					</Button>
				</section>
			{/if}

			{#if saved}
				<section aria-labelledby="saved-title">
					<h2 id="saved-title" tabindex="-1">Meritve so shranjene</h2>
					<p>Uvoženi odčitki: {number.format(saved.readings)}.</p>
					<a class={buttonVariants()} href={`/?meter=${saved.meterId}`}>Odpri dnevni pregled</a>
				</section>
			{/if}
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
	p, li, label, dd, dt, td, th { font-size: 16px; line-height: 1.6; }
	p + p { margin-top: 8px; }
	.intro, .muted, dt { color: var(--muted-foreground); }
	.text-link { color: var(--text-accent); text-decoration: underline; text-underline-offset: 3px; }
	section { margin-top: 36px; }
	section > a, section > :global(button) { margin-top: 12px; }
	ol { list-style: decimal; padding-inline-start: 24px; margin: 10px 0 12px; }
	li { padding-inline-start: 4px; margin: 4px 0; }
	label { display: block; margin-top: 14px; font-weight: 550; }
	input { min-height: 46px; width: 100%; max-width: 560px; margin-top: 5px; background: var(--background); color: var(--foreground); font-size: 16px; }
	input::file-selector-button { min-height: 44px; margin-inline-end: 12px; padding: 0 12px; border: 1px solid var(--border); border-radius: 6px; background: var(--secondary); color: var(--foreground); cursor: pointer; }
	.feedback { border-inline-start: 3px solid var(--text-accent); padding: 12px 16px; background: var(--secondary); margin-top: 18px; }
	dl div { display: flex; flex-wrap: wrap; column-gap: 12px; justify-content: space-between; margin-block: 4px; }
	dd { font-weight: 550; }
	.table-wrap { margin-block: 12px; overflow-x: auto; }
	table { border-collapse: collapse; width: 100%; }
	th, td { padding: 8px 6px; border-bottom: 1px solid var(--border); }
	th { text-align: left; font-weight: 550; }
	td, thead th:not(:first-child) { text-align: right; font-variant-numeric: tabular-nums; }
	:global(.data-page button), :global(.data-page a[data-slot="button"]) { min-height: 44px; white-space: normal; }
</style>
