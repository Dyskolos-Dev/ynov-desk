<script lang="ts">
	import { openExternal } from '#lib/utils/open.js';

	interface Props {
		class?: string;
	}

	let { class: className = '' }: Props = $props();
</script>

<span class={className}>
	Made with <span class="text-danger" aria-label="amour">❤</span> by
	<button
		type="button"
		class="font-medium text-foreground underline-offset-2 hover:text-primary hover:underline focus-visible:underline"
		title="https://dyskolos.fr"
		onclick={() => void openExternal('https://dyskolos.fr')}
	>
		Dyskolos_
	</button>
</span>
