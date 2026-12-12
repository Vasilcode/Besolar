<script lang="ts">
	import { ArrowLeft, ChevronRight, FileText, Plug, Upload, UserRound } from '@lucide/svelte';
	import type { PageProps } from './$types';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let { data, form }: PageProps = $props();

	const sources = [
		{
			href: '/podatki/racuni',
			title: 'Vnesi račun za elektriko',
			description: 'Vnesite znesek in obdobje ali odprite shranjene račune.',
			icon: FileText
		},
		{
			href: '/podatki/datoteka',
			title: 'Naloži datoteko z meritvami',
			description: 'Uvozite 15-minutne meritve iz datoteke CSV.',
			icon: Upload
		},
		{
			href: '/podatki/moj-elektro',
			title: 'Poveži Moj Elektro',
			description: 'Uvozite meritve prek žetona ali uredite obstoječo povezavo.',
			icon: Plug
		}
	];

	const views = [
		{
			value: 'basic',
			title: 'Elektrarna Lite',
			subtitle: 'Osnovni pregled',
			description: 'Prevzem in oddaja energije po dnevih ali obdobjih, pregled manjkajočih meritev in prenos odčitkov.'
		},
		{
			value: 'pro',
			title: 'Elektrarna Pro',
			subtitle: 'Podrobne analize',
			description: 'Primerjave obdobij in letnih časov, dnevni profil, toplotni zemljevid, konice in stroški po vaših cenah.'
		}
	] as const;
</script>

<svelte:head>
	<title>Profil in pogled | elektrarna.si</title>
	<meta name="description" content="Dodajte podatke in izberite pogled Elektrarna Lite ali Elektrarna Pro." />
</svelte:head>

<div class="profile-page">
	<header class="topbar">
		<a class="brand" href="/" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a>
		<ThemeToggle />
	</header>

	<main>
		<a class="back" href="/"><ArrowLeft size={17} aria-hidden="true" /> Nazaj na pregled</a>
		<h1>Profil</h1>

		<div class="profile-layout">
			<section class="account" aria-labelledby="account-heading">
				<div class="account-heading">
					<UserRound size={20} aria-hidden="true" />
					<h2 id="account-heading">Uporabniški račun</h2>
				</div>
				{#if data.user}
					{#if data.user.name}<p class="account-name">{data.user.name}</p>{/if}
					<p class="muted">{data.user.email}</p>
				{:else if data.authUnavailable}
					<p class="muted">Prijave trenutno ni mogoče preveriti. Pogled lahko kljub temu spremenite.</p>
					<a class="text-link" href="/prijava">Preveri prijavo</a>
				{:else}
					<p class="muted">Prijavite se za dostop do svojih meritev in računov. Pogled lahko izberete tudi brez prijave.</p>
					<a class="text-link" href="/prijava">Prijava v račun</a>
				{/if}
			</section>

			<div class="profile-settings">
				<section id="dodaj-podatke" aria-labelledby="data-heading">
					<h2 id="data-heading">Dodaj podatke</h2>
					<ul class="sources">
						{#each sources as source (source.href)}
							<li>
								<a class="source" href={source.href}>
									<span class="source-icon"><source.icon size={21} aria-hidden="true" /></span>
									<span class="source-copy">
										<strong>{source.title}</strong>
										<span class="muted">{source.description}</span>
									</span>
									<ChevronRight class="chevron" size={18} aria-hidden="true" />
								</a>
							</li>
						{/each}
					</ul>
				</section>

				<form method="POST" class="view-form">
					<fieldset aria-describedby="view-help">
						<legend>Pogled aplikacije</legend>
						<p class="muted view-help" id="view-help">Izberite, koliko podrobnosti želite videti v pregledu.</p>
						<div class="choices">
							{#each views as view (view.value)}
								<label class="choice">
									<input type="radio" name="viewMode" value={view.value} checked={data.viewMode === view.value}
										aria-labelledby={`view-${view.value}`} aria-describedby={`details-${view.value}`} />
									<span>
										<strong id={`view-${view.value}`}>{view.title}</strong>
										<span class="choice-subtitle">{view.subtitle}</span>
										<span class="muted choice-description" id={`details-${view.value}`}>{view.description}</span>
									</span>
								</label>
							{/each}
						</div>
					</fieldset>
					<p class="muted storage-note">Izbira je brez doplačila. Brskalnik si jo zapomni za naslednji obisk.</p>
					{#if form?.message}<p class="error" role="alert">{form.message}</p>{/if}
					<div class="actions">
						<Button type="submit">Shrani pogled in odpri pregled</Button>
						<a class="text-link" href="/">Prekliči</a>
					</div>
				</form>
			</div>
		</div>
	</main>
</div>

<style>
	.profile-page {
		max-width: 1120px;
		margin-inline: auto;
		padding-inline: clamp(18px, 4vw, 36px);
		color: var(--foreground);
	}

	.topbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		padding-block: 20px;
		border-bottom: 1px solid var(--border);
	}

	.brand { display: block; width: 184px; max-width: 60%; }
	main { max-width: 980px; margin: 20px auto 64px; }

	.back, .text-link {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		min-height: 44px;
		color: var(--text-accent);
		font-size: 15px;
	}

	.back:hover, .text-link { text-decoration: underline; text-underline-offset: 4px; }

	h1 {
		margin: 8px 0 25px;
		font-size: clamp(31px, 4vw, 42px);
		font-weight: 550;
		letter-spacing: -0.035em;
		line-height: 1.15;
	}

	.profile-layout {
		display: grid;
		grid-template-columns: minmax(205px, 0.65fr) minmax(0, 1.55fr);
		align-items: start;
		gap: clamp(26px, 5vw, 58px);
	}

	.account {
		min-width: 0;
		padding: 20px;
		border-radius: 6px;
		background: var(--summary-background);
		overflow-wrap: anywhere;
	}

	.account-heading { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
	.account-heading :global(svg) { flex-shrink: 0; color: var(--text-accent); }
	.account-heading h2 { font-size: 16px; }
	.account-name { margin-bottom: 2px; font-size: 19px; font-weight: 550; }
	.account .text-link { margin-top: 4px; }
	.muted { color: var(--muted-foreground); }

	h2, legend {
		font-size: 22px;
		font-weight: 550;
		letter-spacing: -0.02em;
		line-height: 1.3;
	}

	.account p, .view-help, .storage-note { font-size: 15px; line-height: 1.6; }

	.sources {
		margin-top: 10px;
		padding: 0;
		list-style: none;
		border-top: 1px solid var(--border);
	}

	.sources li { border-bottom: 1px solid var(--border); }

	.source {
		display: grid;
		grid-template-columns: 40px minmax(0, 1fr) 18px;
		align-items: center;
		gap: 13px;
		padding: 13px 10px;
		line-height: 1.45;
	}

	.source:hover { background: var(--summary-background); }

	.source-icon {
		display: grid;
		place-items: center;
		width: 40px;
		height: 40px;
		border-radius: 5px;
		background: var(--summary-background);
		color: var(--text-accent);
	}

	.source-copy { display: grid; gap: 3px; }
	.source-copy strong, .choice strong { font-size: 16px; font-weight: 550; }
	.source-copy .muted, .choice-description { font-size: 15px; }
	.source :global(.chevron) { color: var(--muted-foreground); }

	.view-form { margin-top: 36px; }
	fieldset { min-width: 0; padding: 0; border: 0; }
	.view-help { margin: 7px 0 14px; }

	.choices {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 12px;
	}

	.choice {
		display: grid;
		grid-template-columns: 18px minmax(0, 1fr);
		align-items: start;
		gap: 10px;
		padding: 15px;
		border: 1px solid var(--field-border);
		border-radius: 5px;
		cursor: pointer;
		line-height: 1.55;
	}

	.choice:hover { border-color: var(--text-accent); }
	.choice:has(input:checked) { border-color: var(--text-accent); background: var(--summary-background); }
	.choice input { width: 18px; height: 18px; margin-top: 3px; accent-color: var(--text-accent); }
	.choice strong, .choice-subtitle, .choice-description { display: block; }
	.choice-subtitle { color: var(--text-accent); font-size: 14px; }
	.choice-description { margin-top: 6px; }

	.storage-note { margin-top: 14px; }
	.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 18px; margin-top: 14px; }

	.actions :global(button) {
		min-height: 44px;
		height: auto;
		max-width: 100%;
		padding: 10px 15px;
		border-radius: 4px;
		font-size: 15px;
		white-space: normal;
	}

	.error { margin-top: 12px; padding: 10px 14px; border-left: 3px solid var(--text-accent); background: var(--secondary); }
	.profile-page :is(a, input):focus-visible { outline: 2px solid var(--text-accent); outline-offset: 3px; }

	@media (max-width: 740px) {
		.profile-layout { grid-template-columns: minmax(0, 1fr); gap: 28px; }
		.account { padding: 15px 16px; }
		.account-heading { margin-bottom: 8px; }
	}

	@media (max-width: 480px) {
		.choices { grid-template-columns: minmax(0, 1fr); }
		.source { grid-template-columns: 34px minmax(0, 1fr) 16px; gap: 10px; padding-inline: 4px; }
		.source-icon { width: 34px; height: 38px; }
		.source :global(.chevron) { width: 16px; }
	}
</style>
