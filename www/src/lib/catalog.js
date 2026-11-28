import catalog from './catalog.json';

export { catalog };

/** Every section, flattened, each remembering the tab and group it came from. */
export const sections = catalog.flatMap((tab) =>
	tab.groups.flatMap((group) =>
		group.sections.map((section) => ({
			...section,
			tab: tab.title,
			group: group.title,
			// A full-bleed page is a screen, not a control: it wants the whole pane
			// in the gallery, and a taller frame on the page that documents it.
			fullBleed: tab.fullBleed
		}))
	)
);

export const bySlug = new Map(sections.map((section) => [section.key, section]));

const FRONTMATTER = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/;

/** `description:` becomes the page's meta description — one unique line each. */
function split(raw) {
	const match = raw.match(FRONTMATTER);
	if (!match) return { meta: {}, body: raw };
	const meta = Object.fromEntries(
		match[1]
			.split('\n')
			.filter((line) => line.includes(':'))
			.map((line) => {
				const at = line.indexOf(':');
				return [line.slice(0, at).trim(), line.slice(at + 1).trim()];
			})
	);
	return { meta, body: raw.slice(match[0].length) };
}

/** Prose keyed by slug. The catalog says what exists; this says what is written. */
export const prose = Object.fromEntries(
	Object.entries(
		import.meta.glob('../../../crates/bezel/docs/*.md', {
			query: '?raw',
			import: 'default',
			eager: true
		})
	).map(([path, raw]) => [path.slice(path.lastIndexOf('/') + 1, -'.md'.length), split(raw)])
);

// The catalog is the source of truth, so prose with no section behind it is a
// build error rather than an orphaned page nobody can reach.
for (const slug of Object.keys(prose)) {
	if (!bySlug.has(slug)) {
		throw new Error(`crates/bezel/docs/${slug}.md has no matching section in the gallery catalog`);
	}
}

/**
 * Only sections that have been written. A rail of "no prose yet" placeholders
 * reads as an abandoned site, so the sidebar grows as the docs do rather than
 * advertising everything still missing.
 */
export const documented = catalog
	.map((tab) => ({
		...tab,
		groups: tab.groups
			.map((group) => ({
				...group,
				sections: group.sections.filter((section) => section.key in prose)
			}))
			.filter((group) => group.sections.length > 0)
	}))
	.filter((tab) => tab.groups.length > 0);

export const documentedSections = documented.flatMap((tab) =>
	tab.groups.flatMap((group) => group.sections)
);

/** Where the "Docs" link points, so it never lands on a page we have not written. */
export const docsHome = documentedSections[0]?.key;

export const repo = 'https://github.com/crabtalk/bezel';

/** What a reader runs to give their agent the bezel skill. */
export const skillInstall = 'npx skills add crabtalk/bezel --skill bezel';

export const discord = 'https://discord.gg/yGZDYnwbx6';

/** Where a section's implementation lives, for a reader who wants the real thing. */
export const sourceUrl = (section) => `${repo}/blob/main/${section.source}`;

/**
 * Rustdoc for the crate a section is written in — the full surface, where the
 * page carries only the part worth reading first. `crates/<lib>` publishes as
 * `bezel-<lib>` and keeps `<lib>` as its lib name, which is the path docs.rs
 * builds. A screen lives under `apps/`, so it has no crate and gets no link.
 */
export const docsUrl = (section) => {
	const crate = section.source?.match(/^crates\/([^/]+)\//)?.[1];
	return crate && `https://docs.rs/bezel-${crate}/latest/${crate}/`;
};

/** The library in one line — search results, share cards, and the agent surface. */
export const tagline = 'A block editor, diagrams and components for native Rust apps, built on gpui.';

/** Canonical URL, used for share links. */
export const site = 'https://bezel.gallery';
