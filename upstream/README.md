# upstream/ — read-only reference checkouts

These are the **exact upstream sources** that `rust/crates` mirrors. They exist so every
`// Ported from <path> — keep in sync with upstream` header there has a real, local file to
diff against, and so the recordings of `Oracle/` can be made again from the same version
that was translated.

**Do not edit anything under `upstream/`.** It is reference only and is not part of
any build.

## Pinned versions (match the port + golden fixtures)

The single source of truth for *which commit* the port mirrors is
[`upstream.lock`](./upstream.lock) — exact commit SHAs, consumed by the sync script.
The checkouts under `upstream/echarts` and `upstream/zrender` are **not committed**
(see root `.gitignore`); reconstruct them from the lock with `scripts/sync-upstream.sh`.

| repo | version | commit | date |
|------|---------|--------|------|
| [apache/echarts](https://github.com/apache/echarts) | 6.1.0 | `20ecdf4cae568f31d350a1c547516d08cdcab9b0` | 2026-05-31 |
| [ecomfe/zrender](https://github.com/ecomfe/zrender) | 6.1.0 | `349111033fba0fa08cee745b72dd2ea66dc6fcaa` | 2026-05-26 |

The `Oracle/` golden fixtures were generated from echarts **6.1.0** (see
`Oracle/fixtures/*.json` → `"echartsVersion": "6.1.0"`), so these pinned commits are the
authoritative source-of-truth for the current port.

### Reconstruct / verify the checkouts

```sh
scripts/sync-upstream.sh           # clone/fetch each repo to the locked SHA + pull echarts dist
scripts/sync-upstream.sh --check   # verify working checkouts still match upstream.lock (CI-friendly)
```

> Why a lock + script instead of git submodules? A
> submodule cannot carry echarts' prebuilt `dist/echarts.js` (echarts gitignores its own
> `dist/`), which `Oracle/dump-displaylist.js` needs. The script checks out the exact source
> SHA *and* pulls the matching prebuilt dist from the npm CDN.

## Path mapping

| upstream | port |
|----------|------|
| `upstream/zrender/src/**/<name>.ts` | `rust/crates/zrender/src/**/<name>.rs` |
| `upstream/echarts/src/**/<name>.ts` | `rust/crates/echarts/src/**/<name>.rs` |
| `upstream/zrender/src/canvas/Painter.ts` | *not translated* → `rust/crates/drawlist`, and a player of its draw list for each platform |

## Re-syncing / bumping upstream

1. Edit [`upstream.lock`](./upstream.lock): set the new commit SHA (+ version) for the repo(s).
2. `scripts/sync-upstream.sh` — checks out the new SHAs and pulls the matching echarts dist.
3. Diff to see what changed upstream, then apply the same change to the port:
   `git -C upstream/zrender diff <old-sha>..<new-sha> -- src/<file>.ts`
4. Record again with the scripts of `Oracle/`, see [`Oracle/README.md`](../Oracle/README.md).
5. `cargo test --workspace` in `rust/` and `scripts/compare-examples.sh` have to pass.
6. Update the pinned-versions table above (or just point readers at `upstream.lock`).
