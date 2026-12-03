import { statSync } from "node:fs";
import { posix } from "node:path";
import { fileURLToPath } from "node:url";
import { defineMd3Config } from "@vaam-apps/vitepress-md3/config";

// Served from GitHub Pages at /meta-whatsapp-rs/. The docs workflow passes
// the path Pages reports in DOCS_BASE (empty on pull requests, hence `||`).
const base = process.env.DOCS_BASE || "/meta-whatsapp-rs/";
const repo = "https://github.com/vaam-apps/meta-whatsapp-rs";
const repoRoot = fileURLToPath(new URL("../..", import.meta.url));

/**
 * The pages are written to be read on GitHub too, so they link to files
 * outside docs/ (`../../crates/…`, `../../OPEN_QUESTIONS.md`) with relative
 * paths, which a test in the workspace checks. On the site those would be
 * dead links: point them at the file on GitHub instead.
 */
function outsideDocs(href: string, page: string): string | undefined {
  if (/^[a-z][a-z0-9+.-]*:|^[/#]/i.test(href)) return undefined;
  const [path, hash] = href.split("#", 2);
  const inDocs = posix.normalize(posix.join(posix.dirname(page), path));
  if (!inDocs.startsWith("../")) return undefined;
  const inRepo = inDocs.slice("../".length);
  let kind = "blob";
  try {
    if (statSync(`${repoRoot}/${inRepo}`).isDirectory()) kind = "tree";
  } catch {
    // Missing: let it through as a file link; the workspace test reports it.
  }
  return `${repo}/${kind}/main/${inRepo.replace(/\/$/, "")}${hash ? `#${hash}` : ""}`;
}

/** GitHub's heading anchors, which the pages' own links are written for. */
function githubSlug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

export default defineMd3Config({
  base,
  lang: "en",
  title: "meta-whatsapp-rs",
  titleTemplate: ":title · meta-whatsapp-rs",
  description:
    "WhatsApp Business Platform for Rust: typed Cloud API client, webhooks, Embedded Signup, templates, OTP, adapters, Typst documents.",
  cleanUrls: true,
  lastUpdated: true,
  // A link to a page that does not exist fails the build.
  ignoreDeadLinks: false,
  head: [["link", { rel: "icon", type: "image/svg+xml", href: `${base}logo.svg` }]],

  markdown: {
    anchor: { slugify: githubSlug },
    config(md) {
      md.core.ruler.push("links_outside_docs", (state) => {
        const page: string = state.env?.relativePath ?? "";
        for (const block of state.tokens) {
          for (const token of block.children ?? []) {
            if (token.type !== "link_open") continue;
            const href = token.attrGet("href");
            const rewritten = href && outsideDocs(href, page);
            if (rewritten) token.attrSet("href", rewritten);
          }
        }
      });
    },
  },

  themeConfig: {
    md3: {
      style: "expressive",
      seed: "#128c7e",
    },

    logo: "/logo.svg",

    nav: [
      { text: "Get started", link: "/getting-started" },
      { text: "Guides", link: "/guides/README", activeMatch: "^/guides/" },
      { text: "Architecture", link: "/architecture", activeMatch: "^/(architecture|design/)" },
      { text: "Status", link: "/coverage", activeMatch: "^/(coverage|parity|categories)" },
      {
        text: "More",
        items: [
          { text: "Roadmap", link: "/roadmap" },
          { text: "Development environment", link: "/dev-environment" },
          { text: "Contributing", link: `${repo}/blob/main/CONTRIBUTING.md` },
          { text: "Changelog", link: `${repo}/blob/main/CHANGELOG.md` },
          { text: "All vaam-apps docs", link: "https://vaam-apps.github.io/vitepress-md3/projects/" },
        ],
      },
    ],

    sidebar: [
      {
        text: "Start here",
        items: [
          { text: "Introduction", link: "/" },
          { text: "Getting started", link: "/getting-started" },
        ],
      },
      {
        text: "Guides",
        items: [
          { text: "Which guide for which job", link: "/guides/README" },
          { text: "Meta setup and first message", link: "/guides/getting-started" },
          {
            text: "Embedded Signup",
            link: "/guides/embedded-signup",
            collapsed: true,
            items: [
              { text: "Set up and start", link: "/guides/embedded-signup/start" },
              { text: "Complete and resume", link: "/guides/embedded-signup/complete" },
              { text: "The token vault, routing and offboarding", link: "/guides/embedded-signup/vault" },
              { text: "Solution Partner mode", link: "/guides/embedded-signup/solution-partner" },
              { text: "Solution Partner mode: offboarding and verification", link: "/guides/embedded-signup/solution-partner-offboarding" },
              { text: "Several WABAs, hosted signup and pre-verified numbers", link: "/guides/embedded-signup/variants" },
              { text: "Coexistence", link: "/guides/embedded-signup/coexistence" },
            ],
          },
          {
            text: "Webhooks",
            link: "/guides/webhooks",
            collapsed: true,
            items: [
              { text: "Dead letters", link: "/guides/webhooks/dead-letters" },
            ],
          },
          {
            text: "CMS inbox",
            link: "/guides/cms-inbox",
            collapsed: true,
            items: [
              { text: "Storage, pipeline, authentication and history", link: "/guides/cms-inbox/setup" },
              { text: "The 24-hour window, receipts and live updates", link: "/guides/cms-inbox/window" },
              { text: "Conversation Routing", link: "/guides/cms-inbox/routing" },
              { text: "Erasure, retention and coexistence", link: "/guides/cms-inbox/erasure" },
            ],
          },
          { text: "Marketing and commerce", link: "/guides/marketing-and-commerce" },
          { text: "WhatsApp OTP login", link: "/guides/otp-login" },
          { text: "Documents", link: "/guides/documents" },
          {
            text: "Bots",
            link: "/guides/bots",
            collapsed: true,
            items: [
              { text: "Commands, guards, middleware and plugins", link: "/guides/bots/commands" },
              { text: "The webhook, inbox replies and help", link: "/guides/bots/wiring" },
              { text: "Markdown and rich replies", link: "/guides/bots/markdown" },
              { text: "Paced broadcasts", link: "/guides/bots/broadcasts" },
              { text: "Paced broadcasts: failed sends, reports and cancels", link: "/guides/bots/broadcast-results" },
              { text: "Jobs, retention and testing", link: "/guides/bots/jobs" },
            ],
          },
          {
            text: "Production",
            link: "/guides/production",
            collapsed: true,
            items: [
              { text: "Storage", link: "/guides/production/storage" },
              { text: "Secrets and keys", link: "/guides/production/secrets" },
              { text: "Logs, limits, throughput and retries", link: "/guides/production/logs-and-limits" },
              { text: "Before going live", link: "/guides/production/go-live" },
              { text: "Retention and erasure on Postgres", link: "/guides/production/retention" },
            ],
          },
          {
            text: "Run the service",
            link: "/guides/server",
            collapsed: true,
            items: [
              { text: "Configure the service", link: "/guides/server/configure" },
              { text: "Storage, tenants and keys", link: "/guides/server/tenants-and-keys" },
              { text: "Send messages", link: "/guides/server/send-messages" },
              { text: "Media", link: "/guides/server/media" },
              { text: "Templates", link: "/guides/server/templates" },
              { text: "Flows", link: "/guides/server/flows" },
              { text: "Payments and commerce", link: "/guides/server/payments-and-commerce" },
              { text: "Groups", link: "/guides/server/groups" },
              { text: "Calling", link: "/guides/server/calling" },
              { text: "Partner APIs", link: "/guides/server/partner-apis" },
              { text: "Conversation routing and broadcasts", link: "/guides/server/routing-and-broadcasts" },
              { text: "The bot", link: "/guides/server/bot" },
              { text: "The inbox and erasure", link: "/guides/server/inbox" },
              { text: "OTP", link: "/guides/server/otp" },
              { text: "Embedded Signup", link: "/guides/server/embedded-signup" },
              { text: "Registration and profile", link: "/guides/server/registration-and-profile" },
              { text: "Number settings", link: "/guides/server/number-settings" },
              { text: "Marketing messages", link: "/guides/server/marketing" },
              { text: "Rate limits, the contract and errors", link: "/guides/server/contract" },
              { text: "The error model", link: "/guides/server/error-model" },
              { text: "Receiving Meta's webhooks", link: "/guides/server/webhooks-in" },
              { text: "Webhooks out", link: "/guides/server/webhooks-out" },
              { text: "Doctor and operations", link: "/guides/server/operations" },
            ],
          },
        ],
      },
      {
        text: "Architecture and design",
        items: [
          {
            text: "Architecture",
            link: "/architecture",
            collapsed: true,
            items: [
              { text: "Stable identifiers", link: "/stable-identifiers" },
              { text: "Error tree", link: "/error-tree" },
              { text: "Client", link: "/client" },
              { text: "Credentials", link: "/credentials" },
              { text: "Feature modules", link: "/feature-modules" },
              { text: "Embedded Signup module", link: "/embedded-signup-module" },
              { text: "Partner modes", link: "/partner-modes" },
              { text: "Webhooks crate", link: "/webhooks-crate" },
              { text: "Adapters", link: "/adapters" },
              { text: "CMS inbox", link: "/inbox" },
              { text: "Bot framework", link: "/bot-framework" },
              { text: "Service", link: "/service" },
            ],
          },
          { text: "arc42 summary", link: "/architecture/README" },
          { text: "Design: the service", link: "/design/server" },
        ],
      },
      {
        text: "What is implemented",
        items: [
          { text: "Feature coverage", link: "/coverage" },
          { text: "Parity", link: "/parity" },
          { text: "Meta platform categories", link: "/categories" },
        ],
      },
      {
        text: "Plan",
        items: [
          { text: "Roadmap to parity", link: "/roadmap" },
          { text: "Open questions", link: `${repo}/blob/main/OPEN_QUESTIONS.md` },
        ],
      },
      {
        text: "Development",
        items: [
          { text: "Development environment", link: "/dev-environment" },
          { text: "The docs MCP server", link: "/docs-mcp" },
          { text: "Contributing", link: `${repo}/blob/main/CONTRIBUTING.md` },
          { text: "Changelog", link: `${repo}/blob/main/CHANGELOG.md` },
        ],
      },
    ],

    outline: { level: [2, 3] },
    search: { provider: "local" },
    socialLinks: [{ icon: "github", link: repo }],
    editLink: {
      pattern: `${repo}/edit/main/docs/:path`,
      text: "Edit this page on GitHub",
    },
    footer: {
      message: "Released under the MIT License.",
    },
  },
});
