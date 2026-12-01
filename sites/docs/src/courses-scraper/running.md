# Scraping

Run from the repository root inside `collar dev shell`.

## Courses and sections

Sign in to Stellic and save the Cookie request-header value in `data/private/stellic-cookie.txt`. Keep the cookie out of Git and chat. `COOKIE_HEADER` or the interactive prompt also work.

```sh
RUSTC_WRAPPER= cargo run --release -p courses-scraper -- \
  --mode courses --concurrency 1 --cookie-file data/private/stellic-cookie.txt
```

Output goes to `exported/<AndrewID>/courses_history/`. `--export-root PATH` changes the root. Course discovery uses `data/fces.csv` and the public Schedule of Classes.

- Add `--incremental` to skip existing files and resume missing downloads.
- Add `--term S27` to refresh only that published term. This runs serially with a two-second delay, stops on the first failed request, and cannot use `--incremental`.
- HTTP 429 means rate limiting: stop, wait, then resume with one worker. The CLI default is 32 workers; it can trigger limits.
- Check the final failure count and `exported/<AndrewID>/scrape-manifest.json`. A nonzero exit means the scrape is incomplete. Database verification does not establish scrape completeness.

`RUSTC_WRAPPER=` bypasses the optional compiler cache if its server is unavailable.

## Other modes

Use the same command with a different `--mode`:

| Mode | Additional requirements | Output under `exported/` |
| -- | -- | -- |
| `programs` | Stellic cookie | `<AndrewID>/programs/` |
| `syllabi` | Stellic cookie, `CANVAS_TOKEN`, CDN credentials | `syllabi/` |
| `ldap` | Existing course exports, `CMU_LDAP_PASSWORD`; no Stellic login | `ldap.json` |
| `all` | Course, program and syllabus requirements; LDAP is optional | All of the above |

Scraping writes local exports. [Indexing and publishing](../courses-index/distribution.md) builds and uploads the public/member databases. The Forgejo **Scrape and Publish Catalog** workflow publishes databases for `courses` and `all`; it is currently manually dispatched, not scheduled.
