<script lang="ts">
	import type { PageProps } from './$types';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.js';
	import { calendarLabel, countLabel } from '#lib/charts/overview.js';
	import { decimalLabel } from '#lib/charts/daily.js';

	let { data, form }: PageProps = $props();
	const pagePath = '/podatki/racuni';
	const editId = $derived(form?.draft ? form.id || '' : data.edit?.id.toString() ?? '');
	const draft = $derived(form?.draft ?? {
		from: data.edit?.from ?? '',
		to: data.edit?.to ?? '',
		amountEur: data.edit?.amountEur.replace('.', ',') ?? '',
		energyKwh: data.edit?.energyKwh?.replace('.', ',') ?? ''
	});
	const removing = $derived(form?.deleting
		? data.bills.find((bill) => String(bill.id) === form?.id) ?? null
		: data.remove);
	const difference = $derived(data.recentDifferenceEur);

	const euro = (value: string) => `${decimalLabel(value)} €`;
	const period = (from: string, to: string) => from === to
		? calendarLabel(from)
		: `${calendarLabel(from)} – ${calendarLabel(to)}`;
</script>

<svelte:head>
	<title>Računi za elektriko | elektrarna.si</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="data-page">
	<header>
		<a href="/" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a>
		<ThemeToggle />
	</header>

	<main>
		<a class="text-link" href="/profil#dodaj-podatke">← Nazaj na dodajanje podatkov</a>
		<h1>Računi za elektriko</h1>
		<p class="intro">Prepišite podatke z računa in spremljajte stroške po obračunskih obdobjih.</p>

		{#if !data.user}
			<section aria-labelledby="bill-sign-in">
				<h2 id="bill-sign-in">{data.authUnavailable ? 'Prijave trenutno ni mogoče preveriti' : 'Prijavite se v Elektrarna.si'}</h2>
				<p>Računi so dostopni v vašem uporabniškem računu.</p>
				<a class={buttonVariants()} href="/prijava">Prijava v Elektrarna.si</a>
			</section>
		{:else}
			{#if removing}
				<section aria-labelledby="delete-title" id="obrazec">
					<h2 id="delete-title">Izbrišem ta račun?</h2>
					<p>{period(removing.from, removing.to)} · {euro(removing.amountEur)}</p>
					{#if form?.message}<p class="feedback" role="alert">{form.message}</p>{/if}
					<form method="POST" action="?/remove" class="actions">
						<input type="hidden" name="id" value={removing.id} />
						<Button type="submit" variant="destructive">Izbriši račun</Button>
						<a class="text-link" href={`${pagePath}#seznam`}>Prekliči</a>
					</form>
				</section>
			{:else}
				<section aria-labelledby="form-title" id="obrazec">
					<h2 id="form-title">{editId ? 'Uredi račun' : 'Vnesi račun za elektriko'}</h2>
					<form method="POST" action="?/save">
						{#if editId}<input type="hidden" name="id" value={editId} />{/if}
						{#if form?.message}<p class="feedback" role="alert">{form.message}</p>{/if}
						<p class="muted" id="period-hint">Datuma najdete ob postavki »Obračunsko obdobje«.</p>
						<div class="dates">
							<div class="field">
								<label for="bill-from">Prvi dan obdobja</label>
								<input id="bill-from" name="from" type="date" value={draft.from} aria-describedby="period-hint" required />
							</div>
							<div class="field">
								<label for="bill-to">Zadnji dan obdobja</label>
								<input id="bill-to" name="to" type="date" value={draft.to} aria-describedby="period-hint" required />
							</div>
						</div>
						<div class="field">
							<label for="bill-amount">Skupni znesek (€)</label>
							<input id="bill-amount" name="amountEur" type="text" inputmode="decimal" maxlength="16" value={draft.amountEur} aria-describedby="amount-hint" required />
							<p id="amount-hint" class="muted">Prepišite znesek pri »Za plačilo«, na primer 82,45.</p>
						</div>
						<div class="field">
							<label for="bill-energy">Obračunana energija (kWh) <span class="muted">· neobvezno</span></label>
							<input id="bill-energy" name="energyKwh" type="text" inputmode="decimal" maxlength="31" value={draft.energyKwh} aria-describedby="energy-hint" />
							<p id="energy-hint" class="muted">Če je na računu navedena količina obračunane energije, jo vpišite v kWh.</p>
						</div>
						<div class="actions">
							<Button type="submit">{editId ? 'Shrani spremembe' : 'Shrani račun'}</Button>
							{#if form?.duplicate}
								<Button type="submit" variant="outline" name="confirmDuplicate" value="yes">Vseeno shrani</Button>
							{/if}
							{#if editId}<a class="text-link" href={`${pagePath}#seznam`}>Prekliči urejanje</a>{/if}
						</div>
					</form>
				</section>
			{/if}

			<section id="seznam" aria-labelledby="bill-list-title">
				<h2 id="bill-list-title">Shranjeni računi</h2>
				{#if data.notice}<p class="feedback" role="status">{data.notice}</p>{/if}
				{#if data.loadError}
					<p role="alert">{data.loadError}</p>
					<a class="text-link" href={pagePath}>Poskusi znova</a>
				{:else if data.bills.length === 0}
					<p>Prvi račun se bo prikazal po shranjevanju.</p>
				{:else}
					{#if difference !== null}
						<p class="comparison">
							{#if difference === '0.00'}
								Zadnja računa imata enak znesek.
							{:else}
								Zadnji račun je za <strong>{euro(difference.replace(/^-/, ''))}</strong>
								{difference.startsWith('-') ? 'nižji' : 'višji'} od prejšnjega.
							{/if}
							<span class="muted">Zadnje obdobje ({countLabel(data.bills[0].days, 'day')}) · prejšnje obdobje ({countLabel(data.bills[1].days, 'day')}).</span>
						</p>
					{/if}
					<ul class="bills">
						{#each data.bills as bill (bill.id)}
							<li class="bill">
								<div>
									<h3>{period(bill.from, bill.to)}</h3>
									<p class="muted">{countLabel(bill.days, 'day')}{#if bill.energyKwh !== null} · {decimalLabel(bill.energyKwh)} kWh{/if}</p>
								</div>
								<strong class="amount">{euro(bill.amountEur)}</strong>
								<div class="row-actions">
									<a class="text-link" href={`${pagePath}?uredi=${bill.id}#obrazec`} aria-label={`Uredi račun za ${period(bill.from, bill.to)}`}>Uredi</a>
									<a class="text-link" href={`${pagePath}?izbrisi=${bill.id}#obrazec`} aria-label={`Izbriši račun za ${period(bill.from, bill.to)}`}>Izbriši</a>
								</div>
							</li>
						{/each}
					</ul>
				{/if}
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
	h3 { font-weight: 580; }
	p, label, input, h3 { font-size: 16px; line-height: 1.6; }
	.intro, .muted { color: var(--muted-foreground); }
	.text-link { color: var(--text-accent); text-decoration: underline; text-underline-offset: 3px; }
	section { margin-top: 36px; }
	section > a { margin-top: 12px; }
	.dates { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr)); gap: 0 16px; }
	.field { display: grid; gap: 4px; max-width: 390px; margin-top: 14px; }
	label { font-weight: 550; }
	input:not([type=hidden]) { min-height: 46px; width: 100%; padding: 8px 12px; border: 1px solid var(--field-border); border-radius: 6px; background: var(--background); color: var(--foreground); }
	.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 20px; margin-top: 16px; }
	.actions :global(button), section > a { min-height: 44px; }
	.feedback { border-inline-start: 3px solid var(--text-accent); padding: 10px 14px; background: var(--secondary); margin-block: 12px; }
	.comparison { margin-block: 12px 18px; }
	.bills { list-style: none; padding: 0; }
	.bill { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: baseline; gap: 3px 14px; border-top: 1px solid var(--border); padding-block: 12px 8px; }
	.amount { font-size: 19px; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
	.row-actions { grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 18px; }
	.row-actions a { display: inline-flex; align-items: center; min-height: 44px; }
	@media (max-width: 420px) {
		.bill { grid-template-columns: minmax(0, 1fr); }
	}
</style>
