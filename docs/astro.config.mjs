// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({
    site: 'https://yomorei.github.io',
    base: '/Nativ',
    integrations: [
        starlight({
            title: 'Nativ',
            description: 'Documentation for the Nativ compatibility runtime.',
            social: [
                {
                    icon: 'github',
                    label: 'GitHub',
                    href: 'https://github.com/Yomorei/Nativ',
                },
            ],
            sidebar: [
                {
                    label: 'Overview',
                    items: [
                        { label: 'Introduction', link: '/' },
                        'overview/capabilities',
                        'overview/roadmap',
                    ],
                },
                {
                    label: 'Getting started',
                    items: [
                        'getting-started/requirements',
                        'getting-started/quick-start',
                        'getting-started/building',
                    ],
                },
                {
                    label: 'Usage',
                    items: [
                        'usage/commands',
                        'usage/shader-translation',
                    ],
                },
                {
                    label: 'Architecture',
                    items: [
                        'architecture/overview',
                    ],
                },
                {
                    label: 'Development',
                    items: [
                        'development/validation',
                    ],
                },
            ],
        }),
    ],
});