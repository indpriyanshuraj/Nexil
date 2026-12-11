import { defineConfig } from 'vitepress'

export default defineConfig({
  title: 'Nexil',
  description: 'The Kryth toolchain: compiler, VM, package manager and editor tooling.',
  base: '/Nexil/',
  cleanUrls: true,
  lastUpdated: true,
  themeConfig: {
    nav: [
      { text: 'Guide', link: '/guide/install' },
      { text: 'Architecture', link: '/architecture/overview' },
      { text: 'Platforms', link: '/platform/termux' }
    ],
    sidebar: {
      '/guide/': [
        {
          text: 'Guide',
          items: [
            { text: 'Installing Nexil', link: '/guide/install' },
            { text: 'The command line', link: '/guide/cli' },
            { text: 'Project manifest', link: '/guide/manifest' },
            { text: 'Profiles and features', link: '/guide/profiles' }
          ]
        }
      ],
      '/architecture/': [
        {
          text: 'Architecture',
          items: [
            { text: 'Pipeline', link: '/architecture/overview' },
            { text: 'Frontend', link: '/architecture/frontend' },
            { text: 'Backends', link: '/architecture/backends' },
            { text: 'Bytecode format', link: '/architecture/bytecode' },
            { text: 'Errors across backends', link: '/architecture/unwinding' }
          ]
        }
      ],
      '/platform/': [
        {
          text: 'Platforms',
          items: [
            { text: 'Termux', link: '/platform/termux' },
            { text: 'Android', link: '/platform/android' },
            { text: 'Release artifacts', link: '/platform/releases' }
          ]
        }
      ],
      '/contributing/': [
        {
          text: 'Contributing',
          items: [
            { text: 'Workflow', link: '/contributing/workflow' },
            { text: 'Commits and pull requests', link: '/contributing/commits' },
            { text: 'Signing', link: '/contributing/signing' },
            { text: 'Style and review', link: '/contributing/style' }
          ]
        }
      ]
    },
    socialLinks: [
      { icon: 'github', link: 'https://github.com/indpriyanshuraj/Nexil' }
    ],
    editLink: {
      pattern: 'https://github.com/indpriyanshuraj/Nexil/edit/main/docs/:path',
      text: 'Edit this page'
    },
    footer: {
      message: 'Licensed under Apache-2.0. Documentation built with VitePress (MIT).',
      copyright: 'Copyright 2026 The Kryth and Nexil Authors'
    },
    search: { provider: 'local' }
  }
})
