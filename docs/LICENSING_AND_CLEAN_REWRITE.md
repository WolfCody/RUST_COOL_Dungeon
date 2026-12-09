# Licensing and clean-room rewrite plan

## Goal

Move this project toward an independently authored Rust game with a permissive
Apache License 2.0 contribution model, similar to the licensing model used by
Wolfboard. The goal is a genuinely new game project with its own identity,
content, renderer, architecture and contributor workflow—not merely a renamed
copy of the inherited game.

This document is an engineering and provenance plan, not a legal opinion.

## Current legal state — do not mislabel the repository

The current application is derived from Shattered Pixel Dungeon and contains
inherited GPL-3.0-or-later material. The root `LICENSE.txt`, copyright
notices, source headers, asset terms and other applicable notices must remain
intact while that material remains in the project.

Changing the repository name, game concept, programming language, renderer,
package names or percentage of Rust does not by itself change the license of
copied or adapted material. Do not replace the repository-wide GPL notice with
Apache-2.0 while GPL-covered derivative code remains part of the combined
work, unless the relevant copyright holders have separately granted the
necessary rights.

## Target licensing model

Use a provenance-aware, component-level transition:

1. **Inherited code and assets:** retain their original license and notices.
   Do not remove, rewrite or obscure copyright headers or attribution.
2. **New independent modules:** may be Apache-2.0 only when their authors own
   the contributions and the module is genuinely independent rather than a
   translation or adaptation of protected source expression.
3. **Clean-room replacement modules:** author from a written behavioral
   specification and public interfaces. Keep a provenance record showing
   authorship, references consulted, tests and the absence of copied source.
   Have provenance reviewed before assigning Apache-2.0.
4. **Third-party assets and dependencies:** track separately. A code license
   does not grant rights to textures, models, fonts, sounds or trademarks.
5. **Final standalone project:** adopt Apache-2.0 repository-wide only after
   the GPL-derived implementation and incompatible assets have been removed
   or replaced, and the remaining project has a documented rights review.

Apache-2.0 is compatible with GPLv3 in certain combined distributions, but
that does not convert GPL-covered code into Apache-licensed code. Keep license
boundaries explicit until the transition is complete.

## Clean-room engineering rules

- Treat inherited Java code as behavioral reference material, not source to
  mechanically translate into Rust.
- Write subsystem specifications in neutral terms: inputs, outputs, state
  transitions, invariants, edge cases and deterministic behavior.
- Implement from those specifications without copying source comments,
  structure, identifiers, distinctive text, or implementation sequences.
- Use independently written tests and synthetic fixtures. Do not copy
  upstream test code or assets unless their license and attribution permit it.
- Keep a provenance entry for each new module: author, date, intended license,
  specification reference, external references and review status.
- Do not claim a module is clean-room or Apache-licensed until its provenance
  has been reviewed.
- Do not remove legacy implementation until replacement behavior, save
  compatibility and platform integration have been verified.

## Contributor expectations

Contributions to independently authored project components should be welcomed
through ordinary pull requests, with clear build instructions, code review,
tests and provenance requirements. Contributors must not submit material
whose rights they cannot grant. Do not imply that this repository is the
official upstream game or that upstream maintainers endorse it.

The project may use AI-assisted development for independently authored work
where the contributor has the right to submit that work. AI assistance does
not waive copyright, license, attribution, dependency or provenance checks.
Never use AI to copy or disguise upstream source.

## Migration gates

A component can move to the Apache-2.0 track only after all gates pass:

- [ ] Source provenance reviewed and recorded.
- [ ] No copied/adapted GPL source expression remains in the component.
- [ ] Dependencies and generated code have compatible, documented terms.
- [ ] Assets and embedded data have separate rights records.
- [ ] Tests establish the intended behavior without importing upstream tests.
- [ ] Package metadata and file headers state the correct component license.
- [ ] The root license and repository notices accurately describe the mixed
      state of the repository.
- [ ] A final repository-wide review confirms that Apache-2.0 can lawfully
      apply to the complete distributed project.

## Immediate policy

Until the final gate is complete, keep the existing GPL-3.0-or-later root
license and inherited notices. New Rust modules remain under the current
workspace license unless a reviewed, independent component is deliberately
split into a separately licensed package. Do not add a blanket Apache-2.0
badge or claim that the whole repository is Apache-2.0.
