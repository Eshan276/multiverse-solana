// public/docs.md and public/llms.txt are the guide's agent-readable copies. They are written from the same data the
// /docs/ page renders; this test fails when they drift. Rewrite them with `pnpm docs:md`.
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { links } from '../config'
import { WHITEPAPER_URL, docsSections, type Block } from './content'
import { docsMarkdown, llmsTxt } from './markdown'

const PUBLIC = fileURLToPath(new URL('../../public/', import.meta.url))
// the copies name the program's fixed id; mints and keys differ per deployment, so they read as roles
const ids = { contract: 'CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ', sol: 'the test SOL mint', usdc: 'the test USDC mint' }
const FILES: [string, string][] = [['docs.md', docsMarkdown(ids)], ['llms.txt', llmsTxt()]]

if (process.env.WRITE_DOCS === '1') for (const [name, text] of FILES) writeFileSync(`${PUBLIC}${name}`, text)

describe('the agent-readable docs', () => {
  it.each(FILES)('public/%s matches the page', (name, text) => {
    expect(existsSync(`${PUBLIC}${name}`), `${name} is missing: run pnpm docs:md`).toBe(true)
    expect(readFileSync(`${PUBLIC}${name}`, 'utf8'), `${name} is stale: run pnpm docs:md`).toBe(text)
  })

  it('names the deployed program, never a NEAR account', () => {
    const md = docsMarkdown(ids)
    expect(ids.contract).toMatch(/^[1-9A-HJ-NP-Za-km-z]{32,44}$/)
    expect(md).toContain(ids.contract)
    expect(md).not.toMatch(/\.testnet\b/)
  })

  it('has unique section ids and only the three inline marks', () => {
    const sections = docsSections(ids)
    expect(new Set(sections.map((s) => s.id)).size).toBe(sections.length)
    const texts = sections.flatMap((s) => s.blocks.flatMap((b: Block) => (b.type === 'p' || b.type === 'note' ? [b.text] : b.type === 'list' ? b.items : [])))
    // an unbalanced ** or ` would print literally on the page
    for (const t of texts) {
      expect((t.match(/\*\*/g) ?? []).length % 2, t).toBe(0)
      expect((t.match(/`/g) ?? []).length % 2, t).toBe(0)
    }
  })

  it('points llms.txt at the guide, the whitepaper and the README', () => {
    const t = llmsTxt()
    expect(t).toContain('/docs.md')
    expect(t).toContain(WHITEPAPER_URL)
    expect(t).toContain('README.md')
  })

  it('links a whitepaper that public/ serves', () => {
    // a local path must name a file in public/, or every Whitepaper link on the site is a 404
    if (links.whitepaper.startsWith('/')) expect(existsSync(`${PUBLIC}${links.whitepaper.slice(1)}`), links.whitepaper).toBe(true)
  })
})
