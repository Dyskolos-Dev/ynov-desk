<script lang="ts">
	import PortalView from '#lib/components/portal/PortalView.svelte';
</script>

<!--
	L'extranet YNOV tel quel, dans la fenêtre : on s'y connecte sur le site (compte Microsoft),
	la session est gardée d'un lancement à l'autre. Adresse : Paramètres → Adresses des services.
-->

<svelte:head>
	<title>Extranet · Ynov Desktop</title>
</svelte:head>

<PortalView site="extranet" name="l'extranet">
	{#snippet header()}
		<h1 class="truncate font-display text-xl font-semibold tracking-tight">Extranet YNOV</h1>
	{/snippet}
</PortalView>
