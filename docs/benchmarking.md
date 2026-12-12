# Benchmarking

The `satellite` crate has [Criterion](https://docs.rs/criterion) benchmarks in
`src/servo/benches`. They start the whole engine through the embedding API,
render into a `SoftwareRenderingContext`, and need no window or GPU.

| Target | What it measures |
|--------|------------------|
| `page_load` | Navigating to a document until it has loaded: `about:blank`, documents with many elements, paragraphs of text, and tables. Also creating a `WebView` and loading `about:blank` in it. |
| `javascript` | `evaluate_javascript` round trips, pure JavaScript (loops, recursion, allocation, JSON, strings, regular expressions), and DOM operations (creating elements, `innerHTML`, `querySelectorAll`, `getElementById`, tree walking). |
| `layout` | Restyle and relayout forced by reading `offsetHeight` after a change: restyling everything, relaying out one element, toggling a class, rewrapping text, and table relayout. Also resizing the `WebView`. |
| `paint` | Screenshots of static pages, and the time from a style change to a finished screenshot, for plain, text, table, and effect-heavy pages. The second waits for the next frame, so it is bounded below by the refresh driver's frame interval: a change shows up only when it grows past that. |

Each measurement goes through the embedding API, so it includes the messages
between the embedder and the engine's threads. `javascript/round_trip` measures
that cost on its own.

The `page_load` pages are `data:` URLs. Their origins are opaque, so every load
starts a new script thread and JavaScript runtime, like a cross-site
navigation. For small pages that is most of the time. The previous page's
script thread shuts down in the background, so its teardown can overlap the
next load.

## Running

```sh
scripts/bench.sh                          # every satellite benchmark
scripts/bench.sh --bench layout           # one target
scripts/bench.sh -- 'dom/'                # benchmarks whose name matches a regex
scripts/bench.sh --quick                  # short runs, to see that they work
scripts/bench.sh --list                   # list the benchmarks
scripts/bench.sh --no-run                 # compile only
scripts/bench.sh --bench pixels_load_from_memory  # a former crate's benchmarks
```

The benchmarks build with cargo's `bench` profile, which inherits `release`.
Pass `--profile NAME` to use another one, such as `production` or `profiling`.
The script runs only bench targets (`--bench '*'`) unless you pick targets
yourself, because a library's test harness would reject Criterion's flags.
Use `scripts\bench.ps1` with the same flags on Windows. In a PowerShell
session, quote the separator, as in `scripts\bench.ps1 '--' 'dom/'`, because
PowerShell drops a bare `--`.

`scripts/test-unit.sh --bench` runs every crate's benchmarks, these included,
so it takes a long time. Use `scripts/bench.sh` to run only these.

A full run takes a while, because each sample runs the whole engine. The
defaults are 30 samples, 3 seconds of warm-up and 10 seconds of measurement per
benchmark. Criterion's own flags, given after `--`, override them, for example
`scripts/bench.sh -- --sample-size 10 --measurement-time 5`.

## Comparing changes

Criterion compares each run with the previous one and reports the change.
Results go to `target/criterion`, and the HTML report is at
`target/criterion/report/index.html`.

To compare a branch with `develop`, save a named baseline from a `develop`
worktree and compare against it from your branch's worktree. Each worktree has
its own `target/`, so point both at one results directory with
`CRITERION_HOME`, which Criterion reads before anything else:

```sh
export CRITERION_HOME="$HOME/satellite-criterion"

# In a worktree that has develop checked out (or a detached copy of it):
scripts/bench.sh --save-baseline develop

# In your feature branch's worktree:
scripts/bench.sh --baseline develop
```

With `CRITERION_HOME` set, the HTML report is in that directory instead of
`target/criterion`.

`--baseline` fails if a benchmark has no saved baseline, as happens for one
added on the branch. Use `scripts/bench.sh -- --baseline-lenient develop` to
skip the comparison for those instead.

## Getting stable numbers

- Close other heavy programs. The engine uses many threads, so other load on
  the machine shows up in the numbers.
- On a laptop, plug it in and turn off power saving.
- On Linux, set the CPU governor to `performance` if you can.
- Don't compare numbers taken on different machines, or across WSL and native
  runs.

## Writing a benchmark

Servo can start only once per process. Each file in `src/servo/benches` is a
separate binary that makes one `BenchHarness` in `main` and passes it to each
benchmark function, which takes `&mut Criterion` and `&BenchHarness`. Add a new
file as a `[[bench]]` target with `harness = false` in `src/servo/Cargo.toml`.

`benches/common/mod.rs` has the harness and page generators:

- `BenchHarness::load` navigates and waits for the load to finish.
  `load_html` loads a page for a benchmark to work on, and also waits for it
  to be rendered.
- `iter_settled` times one run of the routine, like `Bencher::iter`, then
  calls `settle` outside the measured time. `settle` clears the session
  history and waits until the rendering is up to date, so that one
  iteration's rendering is not counted in the next. Use it for anything that
  loads a page or changes it.
- `evaluate` runs a script and returns its value. It panics if the script
  throws, so a broken benchmark fails instead of measuring an error path.
- `screenshot` waits until the rendering is up to date and reads it back.
- `dom_page`, `text_page`, and `table_page` generate test documents.

Keep the setup, such as loading the page under test, outside `b.iter`, so that
only the operation is measured.
