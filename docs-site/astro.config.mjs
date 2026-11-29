// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import mermaid from 'astro-mermaid';

// https://astro.build/config
export default defineConfig({
	site: 'https://allentv.github.io',
	base: '/tributary-gateway',
	integrations: [
		mermaid(),
		starlight({
			title: 'Tributary Gateway',
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/allentv/tributary-gateway' }],
			sidebar: [
				{
					label: 'Getting Started',
					items: [
						{ label: 'Introduction', slug: 'index' },
						{ label: 'Quick Start', slug: 'getting-started' },
					],
				},
				{
					label: 'Core',
					items: [
						{ label: 'Configuration', slug: 'configuration' },
						{ label: 'API Reference', slug: 'api-reference' },
						{ label: 'Architecture', slug: 'architecture' },
					],
				},
				{
					label: 'Operations',
					items: [
						{ label: 'Benchmarks', slug: 'benchmarks' },
						{ label: 'Deployment', slug: 'deployment' },
					],
				},
			],
		}),
	],
});
