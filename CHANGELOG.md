# Changelog

User-visible changes. Numbers refer to [issues of the original tool](https://github.com/Pascalco/harvesttemplates/issues).
Add an entry under *Unreleased* with every change.

## Unreleased

### Changed
- The replicas are reached through the `toolforge` crate, with one connection pool per database
  server instead of one per wiki. `replicas.max_connections` (formerly
  `max_connections_per_wiki`, which still works) is now per server. `replicas.host_pattern`,
  `port` and `overrides` are gone: for local development, use the crate's local mode, see
  docs/DEVELOPMENT.md.
- Shared helpers from `wikimisc` replace the tool's own code for entity ids, retried API
  requests, page titles and logging. Visible effects: the "imported from Wikimedia project"
  page URL in references and the template link in the form are spelled the way MediaWiki
  spells them (`title=AC/DC_(band)` instead of `title=AC%2FDC_%28band%29`); property and
  item ids may also be given as Wikidata URLs; namespace prefixes such as `Шаблон:` are
  recognised in any letter case; HTTP 408 is retried too; logs go to stderr.

### Added
- **Export CSV** on a run previews every pending page without editing, then downloads
  the results, so a harvest can go to a spreadsheet or OpenRefine instead of Wikidata
  (#3). The CSV now also names the property of each row, which keeps runs with several
  properties usable outside the tool.
- The results table can be sorted by page, item, property, template value, value or result;
  the whole run is sorted, not just the visible page. Click a column header to toggle the
  direction (#2).
- Health and metrics go to the Buggregator service dashboard when `DASHBOARD_TOKEN` is set:
  requests, runs by phase and outcome, rows (edits made, skipped, errors), edit back-offs, and
  active runs. Without the token nothing changes.

### Fixed
- Deployments and restarts no longer drop requests: on SIGTERM/SIGINT the server finishes
  the requests in flight before exiting, then sends the final dashboard report.
- Updated the `cookie` and `url` crates (RUSTSEC-2026-0594, RUSTSEC-2026-0592) and
  `serde_json`, `serde` and `pin-project-lite` (RUSTSEC-2026-0659, RUSTSEC-2026-0649,
  RUSTSEC-2026-0650), which the dependency audit flagged, including yanked releases.
- Links for external-id values are only made when the property's formatter URL uses
  http(s), so a non-web formatter URL cannot become a clickable link.
- Pages whose infobox contains named self-closing references (`<ref name="…" />`) are no
  longer reported as "template not found": stripping references could treat such a tag as an
  opening tag and delete everything up to the next `</ref>`, including the template's closing
  `}}` (#1).
- The "distinct values" and "conflicts with" constraint checks now find Commons files whose
  names contain spaces: the query spelled them with `_`, where WDQS stores `%20`.
- `--dev-user` is also refused in Toolforge build-service containers, which lack the
  `/etc/wmcs-project` file it used to look for.
- Category members and transclusions on Commons are no longer read from the frozen copies of
  its links tables, which Commons moved to a separate database in September 2026 and which
  stopped changing then. Category members are read from the new database; transclusions,
  which also need a table that stayed behind, come from the API.
- Scholarly articles, which Wikidata's query service keeps in a separate graph, are no longer
  missed: the "instance of" filter and the type, value type, inverse, symmetric, required
  statement and distinct-value checks look there too, instead of reporting false violations.
- A query that times out is reported at once instead of being retried, and the query service's
  own error message is shown. An unexpected reply to a yes/no check is an error, not a violation.

## 0.3.0 – 2026-10-06

### Added
- The old tool's 621 shared queries are imported with their ids, so
  `index.html?htid=…` links work again and load like they used to.
- Values that someone removed from an item before are not added again (#89).
- Several properties from the same template in one run (#111).
- "Other wikis" on a run: the template's other language versions, each opening
  the same settings there (#206).

### Fixed
- Text that Wikibase's date parser rejects with an API error kept its year
  instead of failing the row.

## 0.2.0 – 2026-10-06

A rewrite of [Harvest Templates](https://pltools.toolforge.org/harvesttemplates/)
and its backend PLnode, at <https://harvesttemplates.toolforge.org/>. Old
permalinks keep working. Changes compared to the original:

### Reliability
- Harvests run on the server, not in the browser tab: closing the laptop no
  longer stops or skips anything (#140, #142). After a restart, runs are paused
  and can be resumed.
- Pages and category trees come from the database replicas, which fixes
  loading that hung or silently returned nothing (#208, #193); category walks
  have limits and finish with a clear message instead of hanging.
- Categories work with the current MediaWiki schema (`linktarget`).
- One unusable row no longer stops a run (#209, #207).
- "Already has a value" is checked on the live item right before each edit, so
  no more duplicates from a lagging query service (#211).
- Waits when Wikidata is lagged, and never sends an edit twice. Expired logins
  are renewed during long runs.

### Correctness
- Template parameters are read with a real parser: spaces around pipes (#204),
  redirects whose name starts like another template (#32), nested templates
  and links, `{{!}}` (#132), comments, references and `<nowiki>`.
- Dates: ISO dates keep their day (they were reduced to a year); years with
  fewer than four digits (#110); ranges and *c.*, *circa*, *vor*, *?* are
  rejected; leap years follow the calendar; calendar limits can be a full date
  (#135); Wikibase's own parser fills gaps in our month names (#56).
- Quantities: digits of other scripts, thousands separators, and units written
  after the number (#136); the unit must be allowed by the property
  (#156, #178).
- Items: links to the page itself are refused (#97); optionally the last link
  instead of the first (#149).
- Files: only files on Commons, not local ones with the same name (#104);
  encoded and oddly spaced names (#8, #49).
- Constraints are checked on the live item where possible; format patterns
  support PCRE features (#161); "distinct values" uses search, which still
  covers scholarly articles; the "instance or subclass of" relation works.
- A value of punctuation alone counts as no value (#147). An empty value no
  longer becomes the prefix that "add prefix" adds.

### New
- Preview: check every page before editing.
- Qualifiers on harvested statements, fixed or from another parameter
  (#210, #133).
- Coordinates, including `{{coord}}` inside infoboxes (#16).
- Combine parameters with a pattern like `{1}-{2}` (#52); use the content of
  nested templates such as `{{URL|x}}` (#2, #91); lower or upper case (#70);
  only templates before the first heading (#122); archive links become the
  original URL (#130).
- Filters: instances of given classes (#145), PetScan queries and SPARQL (#71);
  manual lists accept page titles and Q-ids (#109).
- Edit summaries say what was added (#175); every run is an edit group.
- Results link values to their target, e.g. external IDs via the formatter URL
  (#172); CSV log; the page title shows when a run is done (#112).
- Shared queries keep the full settings (#157), show the outcome of their last
  complete run (#137, #141), are searchable and sortable (#153), can be tagged
  (#174), and only their creator can delete them (#176). Saving no longer
  duplicates on reload (#138).
- The permalink stays current while editing the form (#115).
- Help and examples; works on phones.

### Security
- Login tokens stay on the server (they were passed in URLs).
- Database queries are parameterised (the old share page was open to SQL
  injection).
- Cross-site requests are refused; outbound requests only go to Wikimedia
  wikis; user-supplied regexes cannot exhaust the server.
