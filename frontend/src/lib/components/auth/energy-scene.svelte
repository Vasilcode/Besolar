<div class="energy-scene" aria-hidden="true">
	<svg viewBox="0 0 580 555" fill="none">
		<g transform="translate(0 -55)">
			<path d="m61 245 165-121 289 104-165 122Z" fill="var(--diagram-muted)" fill-opacity=".4" />
			<path d="m61 230 165-121 289 104-165 122Z" fill="var(--diagram-surface)" stroke="var(--diagram-frame)" stroke-width="1.5" />
			<path d="M61 230v15l289 105v-15m165-122v15L350 350" stroke="var(--diagram-frame)" stroke-width="1.5" />
			<g transform="matrix(.82 .295 -.57 .42 221 129)">
				<rect width="315" height="220" fill="var(--diagram-frame)" stroke="var(--diagram-frame)" stroke-width="4" />
				{#each [0, 1, 2] as row}
					{#each [0, 1, 2, 3] as column}
						<g transform={`translate(${column * 79 + 3} ${row * 73 + 3})`}>
							<rect width="72" height="66" fill="var(--diagram-panel)" stroke="var(--diagram-cell)" stroke-width="1.5" />
							<path d="M24 0v66M48 0v66M0 22h72M0 44h72" stroke="var(--diagram-cell)" stroke-opacity=".4" stroke-width=".8" />
						</g>
					{/each}
				{/each}
			</g>
		</g>
		<g stroke="var(--diagram-ink)" stroke-width="1.5">
			<path d="M170 432h75m90 0h60" stroke="var(--diagram-frame)" stroke-opacity=".4" />
			<path d="m233 427 7 5-7 5m150-10 7 5-7 5" />
		</g>
		<path class="data-flow" d="M170 432h75m90 0h60" stroke="var(--diagram-ink)" stroke-width="2" stroke-dasharray="3 38" />
		<g>
			<rect x="80" y="395" width="90" height="74" rx="3" fill="var(--diagram-surface)" stroke="var(--diagram-ink)" stroke-width="1.5" />
			<path d="M95 409h60v22H95Z" stroke="var(--diagram-ink)" stroke-width="1.2" />
			<path d="M101 418h8m7 0h8m7 0h8m-39 30h6m16 0h6m16 0h6" stroke="var(--diagram-ink)" stroke-width="2" />
		</g>
		<g>
			<rect x="245" y="395" width="90" height="74" rx="3" fill="var(--diagram-surface)" stroke="var(--diagram-ink)" stroke-width="1.5" />
			<path d="M257 412h19m-6-5 6 5-6 5m6 22h-19m6-5-6 5 6 5M288 409h34m-34 7h24m-24 20h34m-34 7h24" stroke="var(--diagram-ink)" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
		</g>
		<g>
			<rect x="395" y="395" width="115" height="74" rx="3" fill="var(--diagram-surface)" stroke="var(--diagram-ink)" stroke-width="1.5" />
			<path d="M395 408h115" stroke="var(--diagram-ink)" stroke-width="1" />
			<g fill="var(--diagram-ink)"><circle cx="404" cy="402" r="1.5" /><circle cx="411" cy="402" r="1.5" /><circle cx="418" cy="402" r="1.5" /></g>
			<path d="M407 420v37h92M408 437h90" stroke="var(--diagram-muted)" stroke-width="1" />
			<path d="m412 450 16-10 15 5 17-19 16 6 17-14" stroke="var(--diagram-ink)" stroke-width="2" stroke-linejoin="round" />
		</g>
		<g fill="var(--diagram-text)" font-family="'Geist Variable', sans-serif" font-size="16" text-anchor="middle">
			<text x="292" y="332">Sončni paneli</text>
			<text x="125" y="500">Števec</text>
			<text x="290" y="500">Podatki o odjemu<tspan x="290" dy="22">in oddaji</tspan></text>
			<text x="452" y="500">Pregled<tspan x="452" dy="22">v aplikaciji</tspan></text>
		</g>
	</svg>
</div>

<style>
	.energy-scene { width: 100%; max-width: 580px; margin: auto; }
	svg { display: block; width: 100%; height: auto; }
	.data-flow { animation: flow 12s linear infinite; }
	@keyframes flow { to { stroke-dashoffset: -164; } }
	@media (prefers-reduced-motion: reduce) { .data-flow { animation: none; } }
</style>
