# Decisions

Architecture and product decisions for this repo, newest first. Add an entry whenever a choice is made that the PRD, SPEC or standards do not already settle. Never edit an old entry; if a decision changes, add a new entry that supersedes it.

## 2026-12-10: Organization, owners and repo split

- Status: accepted
- Context: Solaroll is built by two people. The name was checked on 2026-12-10: no GitHub account or repo used it.
- Decision: GitHub organization `solaroll`, owned by OTimileyin, with akinyemi07 as a member. OTimileyin builds `solaroll-contracts` and `solaroll-meter-gateway`; akinyemi07 builds `solaroll-operator-web`. Each commits under their own account and noreply email.
- Reason: two people never change the same files at once, and each repo's history shows who built it.
- Consequences: pull requests from the other owner are reviewed and merged locally with `git merge --no-ff`.
