<script lang="ts">
 import {untrack} from 'svelte';
 import type {PageProps} from './$types';
 import type {ViewMode} from '#lib/preferences/view-mode.js';
 import BrandLogo from '#lib/components/brand/brand-logo.svelte';
 import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
 import {Button} from '#lib/components/ui/button/index.js';
 let {data,form}:PageProps=$props();
 let choice=$state<ViewMode>(untrack(()=>data.viewMode));
</script>
<svelte:head><title>Profil in pogled | elektrarna.si</title><meta name="description" content="Izbira med Elektrarna Lite in Elektrarna Pro." /></svelte:head>
<div class="profile-page">
 <header><a href="/" aria-label="elektrarna.si – nazaj na pregled"><BrandLogo /></a><ThemeToggle /></header>
 <main>
  <a class="back" href="/">← Nazaj na pregled</a>
  <p class="eyebrow">NASTAVITVE</p><h1>Profil in pogled</h1>
  <section class="account" aria-label="Podatki profila">
   {#if data.user}<h2>{data.user.name || 'Uporabniški račun'}</h2><p>{data.user.email}</p>
   {:else if data.authUnavailable}<h2>Prijave trenutno ni mogoče preveriti</h2><p>Nastavitev pogleda lahko spremeniš tudi medtem. <a href="/prijava">Preveri prijavo</a></p>
   {:else}<h2>Razvojni predogled</h2><p>Pogled lahko preizkusiš brez prijave. <a href="/prijava">Prijava v račun</a></p>{/if}
  </section>
  <form method="POST">
   <fieldset><legend>Kako želiš pregledovati podatke?</legend>
    <p class="description">Elektrarna Lite pokaže ključne podatke, Elektrarna Pro pa še podrobne analize. Pogled lahko kadarkoli zamenjate.</p>
    <div class="choices">
     <label class:selected={choice==='basic'}><input type="radio" aria-label="Elektrarna Lite" name="viewMode" value="basic" bind:group={choice} /><span><strong>Elektrarna Lite</strong><small>Osnovni pregled</small><span class="features">Dnevni pregled in pregled obdobja. Odjem, oddaja in njuna razlika. Pokritost podatkov, tabela meritev in izvoz.</span></span></label>
     <label class:selected={choice==='pro'}><input type="radio" aria-label="Elektrarna Pro" name="viewMode" value="pro" bind:group={choice} /><span><strong>Elektrarna Pro</strong><small>Podrobne analize</small><span class="features">Vse iz Elektrarna Lite. Dodatno moč in konice, primerjava obdobij, toplotni zemljevid, dnevni profil, trajanje moči ter letni časi. Finančni pregled energije po vaših vnesenih cenah.</span></span></label>
    </div>
   </fieldset>
   <p class="storage-note">Izbira se shrani v tem brskalniku. Po shranjevanju se odpre osvežen pregled z izbranim pogledom. Lite in Pro označujeta globino prikaza, ne izbire plačljivega paketa. Podatki in izračuni ostanejo enaki.</p>
   {#if form?.message}<p class="error" role="alert">{form.message}</p>{/if}
   <div class="actions"><Button type="submit">Shrani pogled in odpri pregled</Button><a href="/">Prekliči</a></div>
  </form>
 </main>
 <footer>elektrarna.si · Nastavitve prikaza</footer>
</div>
<style>
 .profile-page{max-width:1080px;margin:0 auto;padding:0 28px;color:var(--foreground)}header{display:flex;align-items:center;justify-content:space-between;gap:24px;padding:24px 0;border-bottom:1px solid var(--border)}header>a{display:block;width:190px;max-width:55%}main{max-width:850px;margin:42px auto 70px}.back{font-size:16px;color:var(--text-accent)}.eyebrow{font-size:14px;letter-spacing:1.2px;color:var(--muted-foreground);margin-top:32px}h1{font-size:clamp(28px,5vw,36px);font-weight:550;letter-spacing:-1px;margin:8px 0 28px}.account{border-block:1px solid var(--border);padding:20px 0;margin-bottom:32px}h2{font-size:16px;font-weight:550;overflow-wrap:anywhere}.account p{font-size:16px;color:var(--muted-foreground);margin-top:6px;overflow-wrap:anywhere}.account a{color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}fieldset{border:0;padding:0;min-width:0}legend{font-size:19px;font-weight:550}.description{font-size:16px;line-height:1.7;color:var(--muted-foreground);margin:10px 0 22px}.choices{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:18px}.choices label{display:flex;gap:13px;align-items:flex-start;border:1px solid var(--border);padding:24px;cursor:pointer}.choices label.selected{border-color:var(--text-accent);box-shadow:inset 0 0 0 1px var(--text-accent)}input{accent-color:var(--text-accent);width:18px;height:18px;flex-shrink:0;margin-top:3px}.choices strong{display:block;font-size:19px;font-weight:550}.choices small{display:block;font-size:14px;color:var(--text-accent);margin:5px 0 18px}.features{display:block;font-size:16px;line-height:1.8;color:var(--muted-foreground)}.storage-note{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:24px 0}.actions{display:flex;align-items:center;gap:24px;flex-wrap:wrap}.actions :global(button){min-height:44px;white-space:normal}.actions>a{font-size:16px;padding-block:12px;color:var(--muted-foreground)}.error{padding:14px 18px;border-left:3px solid var(--text-accent);background:var(--secondary);font-size:16px;margin:20px 0}footer{font-size:14px;color:var(--muted-foreground);padding:22px 0;border-top:1px solid var(--border)}:global(:focus-visible){outline:3px solid var(--text-accent);outline-offset:4px}@media(max-width:600px){.profile-page{padding-inline:18px}.choices{grid-template-columns:minmax(0,1fr)}.choices label{padding:20px}main{margin-top:28px}.actions{gap:12px}header{gap:14px}}
</style>
