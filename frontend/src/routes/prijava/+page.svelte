<script lang="ts">
	import AuthForm from '#lib/components/auth/auth-form.svelte';
	import type { PageProps } from './$types';
	let { form }: PageProps = $props();
</script>

<AuthForm mode="sign-in" {form} />
