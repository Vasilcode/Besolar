<script lang="ts">
	import { onMount } from 'svelte';
	import { Moon, Sun } from '@lucide/svelte';

	let dark = $state(false);
	let ready = $state(false);
	const key = 'elektrarna.theme';

	function preference(): string | null {
		try { return localStorage.getItem(key); } catch { return null; }
	}

	function apply(value: boolean) {
		dark = value;
		document.documentElement.classList.toggle('dark', value);
		document.documentElement.style.colorScheme = value ? 'dark' : 'light';
	}

	function toggle() {
		apply(!document.documentElement.classList.contains('dark'));
		try { localStorage.setItem(key, dark ? 'dark' : 'light'); } catch {}
	}

	onMount(() => {
		const media = window.matchMedia('(prefers-color-scheme: dark)');
		const sync = () => {
			const saved = preference();
			apply(saved === 'dark' || (saved !== 'light' && media.matches));
		};
		const storage = (event: StorageEvent) => { if (event.key === key || event.key === null) sync(); };
		sync();
		ready = true;
		media.addEventListener('change', sync);
		window.addEventListener('storage', storage);
		return () => { media.removeEventListener('change', sync); window.removeEventListener('storage', storage); };
	});
</script>

<button class="theme-toggle" type="button" disabled={!ready} onclick={toggle} aria-label={dark ? 'Vklopi svetli način' : 'Vklopi temni način'}>
	{#if dark}<Sun size={18} /><span>Svetli način</span>{:else}<Moon size={18} /><span>Temni način</span>{/if}
</button>

<style>
	.theme-toggle { display: inline-flex; align-items: center; justify-content: center; gap: 7px; min-height: 44px; padding: 8px 10px; color: var(--foreground); border: 1px solid var(--border); border-radius: 4px; background: var(--background); font-size: 13px; white-space: nowrap; cursor: pointer; }
	.theme-toggle:hover { background: var(--secondary); }
	.theme-toggle:focus-visible { outline: 2px solid var(--ring); outline-offset: 3px; }
	@media (max-width: 540px) { .theme-toggle { padding: 8px; min-width: 44px; } .theme-toggle > span { display: none; } }
</style>
