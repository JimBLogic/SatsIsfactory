# Documentation UX roundtable — 26 December

[Home](../README.md) · [Current visual overview](visual-overview.md) · [Evidence map](evidence-map.md).

## Five independent review perspectives

| Perspective | Finding | Decision |
|---|---|---|
| Information architecture | Opening had a long milestone/link wall and dated presentation before navigation. | Short introductory page, four pathways, linked deep evidence and documents. |
| Visual design | Large existing technical diagrams are useful on demand, but dates and scope needed updating. | Four compact, zoomable current visuals with written alternatives and evidence links. Keep existing technical diagrams and slides as archive. |
| Research rigor | Current status omitted verified 26 December results; some headings/claims were stale. | Date the evidence map, add 26 December history, separate actual operations from local fixtures, modeled data and untested goals. |
| Developer experience | Historical mutating commands appeared on newcomer path; Windows runner status stale. | Offline-only front door; platform and scope matrix; explicit no-repeat rules. |
| Skeptical reader | Risk of confusing keys with humans, coinbases with wallets, cumulative payments with concurrent nodes, and empty-state restart with funded recovery. | Plain scope statements beside the relevant figures, transparent next gates. |

## Agreed implementation

- Keep all deeper research and old artifacts; mark dated decks and original proposals historical.
- Preserve stable README headings and their links; normalize chronological table rendering.
- Use mobile-readable SVGs, clear text rather than color alone, no decorative invented data.
- Publish documentation only. No test replay, new wallet actions or protocol changes.

## Comprehension gates

A first-time reader should be able to identify, within one short page: the proposed buyer/seller/reviewer roles, the separation of information/principal/rewards, the evidence class for each result, one N01 example and its direct-cost limitations, how to start offline, and the next open research question. A skeptical contributor should be able to reach dated receipts and exact run guides within three links. These are editorial acceptance criteria, not results from an independent human study.

At each new breakthrough, refresh the living overview and evidence map from the actual receipt. Archive dated decks rather than relabeling them as current. Follow the [diagram maintenance policy](../assets/diagrams/README.md).

## Verification of the documentation candidate

The tracked tree at the reviewed revision contained 497 entries, including 92 Markdown pages and 40 SVGs. With the new pages, all 98 Markdown pages were scanned against the tracked tree and staged documents: 803 relative link/image references, zero missing paths or detected missing Markdown anchors. README changed from 1,604 to approximately 726 whitespace-separated words and from 88 to 35 link/image references. Four new SVGs and the corrected scale diagram were rendered and inspected, including a 360-pixel thumbnail layout. The second UX and evidence review found no publication blockers after precision edits. This is static documentation QA, not an actual human UX study, browser benchmark, security audit or protocol rerun.
