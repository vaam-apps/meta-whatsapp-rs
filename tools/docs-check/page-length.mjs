#!/usr/bin/env node
// Page length: no tracked Markdown page over 2,400 words (about a 10-minute
// read), counted as `wc -w` does. Node standard library only. Run by
// .github/workflows/docs.yml from the repository root.
//
// Exempt: changelogs, licences, the developer skills under .claude/skills,
// and the pages below, which tests read and which cannot be split without a
// code change (see the pull request that added this check).

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const MAX = 2400;
const DEFERRED = new Set([
  'docs/parity.md', // crates/meta-whatsapp-rs/tests/docs_tables.rs
  'docs/categories.md', // same
  'docs/coverage.md', // same
  'docs/roadmap.md', // same
  'OPEN_QUESTIONS.md', // same
  'docs/design/server.md', // include_str! in crates/meta-whatsapp-server-core/src/error.rs
]);
const EXEMPT = /(^|\/)(CHANGELOG|LICEN[CS]E)[^/]*$|^\.claude\/skills\//;

const files = execFileSync('git', ['ls-files', '*.md'], { encoding: 'utf8' })
  .split('\n')
  .filter((f) => f && !EXEMPT.test(f) && !DEFERRED.has(f));
let over = 0;
for (const f of files) {
  const words = readFileSync(f, 'utf8').split(/\s+/).filter(Boolean).length;
  if (words > MAX) {
    console.log(`${f}: ${words} words, over ${MAX}: split it by topic`);
    over++;
  }
}
console.log(`page-length: ${files.length} pages checked, ${over} over ${MAX} words`);
process.exit(over ? 1 : 0);
