<script lang="ts">
	import { enhance } from '$app/forms';
	import { ArrowLeft, ArrowRight, Eye, EyeOff } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import EnergyScene from './energy-scene.svelte';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';

	let { mode, form, googleEnabled, googleMessage }: {
		mode: 'sign-in' | 'sign-up';
		form?: { message?: string; email?: string; name?: string } | null;
		googleEnabled: boolean;
		googleMessage?: string;
	} = $props();
	let pending = $state(false);
	let showPassword = $state(false);
	let registration = $derived(mode === 'sign-up');
</script>

<svelte:head>
	<title>{registration ? 'Ustvari račun' : 'Prijava'} | elektrarna.si</title>
	<meta name="robots" content="noindex" />
	<meta name="description" content={registration ? 'Ustvarite uporabniški račun elektrarna.si.' : 'Prijavite se v uporabniški račun elektrarna.si.'} />
</svelte:head>

<main class="auth-shell">
	<div class="auth-content">
		<header class="auth-header">
			<a class="brand" href="/" data-sveltekit-preload-data="off" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a>
			<div class="header-actions"><a class="back-link" href="/" data-sveltekit-preload-data="off"><ArrowLeft size={14} /> Nazaj na pregled</a><ThemeToggle /></div>
		</header>
		<section class="form-panel" aria-labelledby="auth-title">
			<div class="form-heading">
				<h1 id="auth-title">{registration ? 'Ustvarite račun' : 'Prijava'}</h1>
				<p class="purpose">Preverite, koliko elektrike ste na svojih merilnih mestih prevzeli iz omrežja in koliko ste je oddali.</p>
				<p class="description">{registration ? 'Vnesite ime in e-poštni naslov ter si izberite geslo.' : 'Vnesite e-poštni naslov in geslo.'}</p>
			</div>
			<form method="POST" aria-busy={pending} use:enhance={({ formElement }) => {
				pending = true;
				return async ({ update }) => {
					try {
						await update();
						const password = formElement.querySelector<HTMLInputElement>('[name="password"]');
						if (password) { password.value = ''; password.dispatchEvent(new Event('input', { bubbles: true })); }
					} finally { pending = false; }
				};
			}}>
				{#if form?.message}<div class="form-message" id="form-message" role="alert">{form.message}</div>{/if}
				{#if registration}<div class="field"><label for="name">Ime</label><Input id="name" name="name" autocomplete="name" required maxlength={255} value={form?.name ?? ''} disabled={pending} class="auth-input" /></div>{/if}
				<div class="field"><label for="email">E-poštni naslov</label><Input id="email" name="email" type="email" placeholder="ime@primer.si" autocomplete="email" required maxlength={255} value={form?.email ?? ''} disabled={pending} aria-describedby={form?.message ? 'form-message' : undefined} class="auth-input" /></div>
				<div class="field"><label for="password">Geslo</label><div class="password-field"><Input id="password" name="password" type={showPassword ? 'text' : 'password'} autocomplete={registration ? 'new-password' : 'current-password'} required minlength={registration ? 12 : undefined} maxlength={128} disabled={pending} aria-describedby={registration ? 'password-hint' : undefined} class="auth-input password-input" /><button class="reveal" type="button" aria-label={showPassword ? 'Skrij geslo' : 'Pokaži geslo'} aria-pressed={showPassword} onclick={() => showPassword = !showPassword}>{#if showPassword}<EyeOff size={16} /><span>Skrij</span>{:else}<Eye size={16} /><span>Pokaži</span>{/if}</button></div>{#if registration}<p class="hint" id="password-hint">Geslo naj vsebuje vsaj 12 znakov.</p>{/if}</div>
				<Button type="submit" disabled={pending} class="submit-button">{pending ? (registration ? 'Ustvarjam račun …' : 'Prijavljam …') : registration ? 'Ustvari račun' : 'Prijava'}<ArrowRight size={17} /></Button>
			</form>
			<div class="social-login">
				<div class="divider"><span>ali</span></div>
				<form method="POST" action="/prijava/google">
				<Button type="submit" variant="outline" class="google-button" disabled={!googleEnabled || pending} aria-describedby={googleEnabled ? undefined : 'google-status'}>
					<svg class="google-mark" width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path fill="#4285F4" d="M21.6 12.23c0-.71-.06-1.39-.18-2.05H12v3.87h5.38a4.6 4.6 0 0 1-1.99 3.02v2.51h3.23c1.89-1.74 2.98-4.3 2.98-7.35Z" /><path fill="#34A853" d="M12 22c2.7 0 4.96-.9 6.62-2.42l-3.23-2.51c-.9.6-2.05.97-3.39.97-2.61 0-4.82-1.76-5.61-4.12H3.05v2.59A10 10 0 0 0 12 22Z" /><path fill="#FBBC05" d="M6.39 13.92a6 6 0 0 1 0-3.84V7.49H3.05a10 10 0 0 0 0 9.02l3.34-2.59Z" /><path fill="#EA4335" d="M12 5.96c1.47 0 2.79.51 3.82 1.51l2.87-2.87A9.6 9.6 0 0 0 12 2a10 10 0 0 0-8.95 5.49l3.34 2.59C7.18 7.72 9.39 5.96 12 5.96Z" /></svg>
					Nadaljuj z Googlom
				</Button>
				</form>
				{#if googleMessage}<p class="form-message" role="alert">{googleMessage}</p>{/if}
				{#if !googleEnabled}<p class="google-status" id="google-status">Prijava z Googlom trenutno ni na voljo.</p>{/if}
			</div>
			<p class="switch-mode">{registration ? 'Že imate račun?' : 'Še nimate računa?'} <a href={registration ? '/prijava' : '/registracija'}>{registration ? 'Prijavite se' : 'Ustvarite račun'}</a></p>
		</section>
		<footer>elektrarna.si · Uporabniški dostop</footer>
	</div>
	<aside class="illustration-panel" aria-label="Od števca do prikaza meritev">
		<div class="illustration-header"><span>Od števca do aplikacije</span></div>
		<EnergyScene />
	</aside>
</main>

<style>
	.auth-shell { min-height: 100svh; display: grid; grid-template-columns: 1fr 1fr; color: var(--foreground); background: var(--background); }
	.auth-content { min-width: 0; display: flex; flex-direction: column; padding: 38px 48px 25px; }
	.auth-header { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
	.brand { display: inline-flex; align-items: center; gap: 8px; width: fit-content; font-size: 26px; }
	.header-actions { display: flex; align-items: center; gap: 14px; }
	.back-link { display: inline-flex; align-items: center; gap: 6px; color: var(--muted-foreground); font-size: 13px; min-height: 44px; }
	.back-link:hover { color: var(--foreground); }
	.form-panel { width: 100%; max-width: 400px; margin: auto; padding: 65px 0; }
	.form-heading { margin-bottom: 32px; }
	h1 { font-size: 32px; font-weight: 500; letter-spacing: -1px; margin: 0 0 12px; line-height: 1.2; }
	.purpose { margin: 0 0 18px; color: var(--foreground); font-size: 16px; line-height: 1.6; }
	.description { margin: 0; color: var(--muted-foreground); font-size: 16px; line-height: 1.6; }
	form { display: grid; gap: 22px; }
	.field { display: grid; gap: 8px; }
	label { font-size: 15px; font-weight: 500; }
	.form-panel :global(.auth-input) { height: 50px; border-radius: 3px; padding: 10px 12px; font-size: 16px; border-color: var(--field-border); color: var(--foreground); background: var(--background); box-shadow: none; }
	.form-panel :global(.auth-input:focus-visible) { border-color: var(--text-accent); --tw-ring-color: color-mix(in srgb, var(--ring) 25%, transparent); }
	.password-field { position: relative; }
	.form-panel :global(.password-input) { padding-right: 98px; }
	.reveal { position: absolute; right: 3px; top: 3px; width: 90px; height: 44px; display: flex; justify-content: center; align-items: center; gap: 5px; font-size: 13px; color: var(--muted-foreground); background: transparent; border: 0; cursor: pointer; border-radius: 3px; }
	.reveal:hover { background: var(--secondary); }
	.hint { color: var(--muted-foreground); font-size: 14px; line-height: 1.6; margin: 0; }
	.form-panel :global(.submit-button) { width: 100%; height: 50px; padding: 10px 14px; border-radius: 3px; justify-content: space-between; font-size: 16px; margin-top: 3px; background: var(--button-bg); color: var(--button-text); box-shadow: none; }
	.form-panel :global(.submit-button:hover) { background: var(--button-hover); }
	.form-message { padding: 12px 14px; background: var(--secondary); border-left: 2px solid var(--text-accent); color: var(--foreground); font-size: 15px; line-height: 1.65; }
	.social-login { margin-top: 27px; }
	.divider { display: flex; align-items: center; gap: 14px; margin-bottom: 18px; color: var(--muted-foreground); font-size: 14px; }
	.divider::before, .divider::after { content: ''; height: 1px; flex: 1; background: var(--border); }
	.form-panel :global(.google-button) { width: 100%; height: 50px; gap: 10px; background: var(--background); color: var(--muted-foreground); border: 1px solid var(--border); border-radius: 3px; font-size: 15px; opacity: 1; }
	.google-status { color: var(--muted-foreground); text-align: center; font-size: 14px; line-height: 1.5; margin: 9px 0 0; }
	.switch-mode { font-size: 15px; color: var(--muted-foreground); margin: 29px 0 0; line-height: 1.8; }
	.switch-mode a { color: var(--foreground); font-weight: 500; margin-left: 4px; text-decoration: underline; text-underline-offset: 4px; display: inline-flex; align-items: center; min-height: 44px; }
	.switch-mode a:hover { color: var(--text-accent); }
	.auth-content > footer { font-size: 12px; color: var(--muted-foreground); }
	.illustration-panel { min-width: 0; display: flex; flex-direction: column; padding: 44px 40px 30px; background: var(--diagram-background); border-left: 1px solid var(--border); }
	.illustration-header { color: var(--foreground); font-size: 16px; font-weight: 500; }
	.auth-shell :global(a:focus-visible), .reveal:focus-visible { outline: 2px solid var(--text-accent); outline-offset: 4px; }
	@media (min-width: 1500px) { .auth-content { padding-right: 65px; padding-left: 65px; } .illustration-panel { padding-right: 65px; padding-left: 65px; } }
	@media (max-width: 1000px) { .auth-content { padding: 30px 28px 24px; } .illustration-panel { padding: 36px 25px 24px; } }
	@media (max-width: 900px) {
		.auth-shell { grid-template-columns: 1fr; }
		.auth-content { min-height: 100svh; padding: 20px; }
		.form-panel { padding: 60px 0; max-width: 380px; }
		.illustration-panel { display: none; }
		.brand { font-size: 25px; }
		.header-actions { width: 100%; justify-content: space-between; }
		h1 { font-size: 30px; }
	}
</style>
