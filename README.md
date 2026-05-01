# kutimoj

A command-line habit tracker. *Kutimoj* is Esperanto for "habits."

```
          2026-03-06 → 2026-04-30
teeth     ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■   57d
walking   ·■■·■■· ■■·■■·■ ■·■■·■■ ·■■·■■■ ■·■■■·■ ■■·■■■· ■■■·■■■ ·■■■·■■    2d
vitamins  ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■ ■■■■■■■   57d
```

## Install

```sh
cargo install --path .
```

The binary lands in `~/.cargo/bin/kutimoj`. State lives under `~/.config/kutimoj/`.

## Quick start

```sh
kutimoj add teeth          # create a habit
kutimoj teeth              # mark today done
kutimoj                    # show the heatmap
```

## Commands

| Command                    | What it does                                 |
| -------------------------- | -------------------------------------------- |
| `kutimoj`                  | Show the heatmap (default).                  |
| `kutimoj <name> [when]`    | Mark a habit done. `when` defaults to today. |
| `kutimoj undo <name> [when]` | Unmark a habit.                            |
| `kutimoj add <name>`       | Create a new habit.                          |
| `kutimoj rm <name>`        | Remove a habit (event log is preserved).     |
| `kutimoj list`             | List active habits.                          |
| `kutimoj show [--weeks N]` | Heatmap with explicit window size.           |
| `kutimoj stats [name]`     | Summary table, or detail for one habit.      |
| `kutimoj log [name]`       | Dump raw event log (JSONL).                  |

Reserved names (`add`, `rm`, `undo`, `list`, `show`, `stats`, `log`, `mark`, `help`) cannot be used as habit names.

## Date forms for `[when]`

- `today` (default), `yesterday`
- `2d` — N days ago
- `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun` — most recent occurrence
- `2026-04-28` — explicit ISO date

Marking a date before the habit was created is rejected.

## Streaks

A streak is consecutive days completed. The current streak counts back from today; if today isn't done yet, it counts back from yesterday — so checking the heatmap in the morning before brushing your teeth doesn't pretend you've already broken your run.

## Storage

```
~/.config/kutimoj/
├── habits.toml      # habit definitions, ordered
└── log.jsonl        # append-only event log
```

`log.jsonl` is the source of truth. Each line is `{"habit": ..., "date": ..., "done": ..., "ts": ...}`. Edit it by hand if you need to. State is replayed last-write-wins per `(habit, date)`.

## JSON output

`--json` is supported on read commands for status bars, dashboards, etc.:

```sh
kutimoj --json                    # heatmap data
kutimoj stats --json              # summary stats
kutimoj list --json               # habits
kutimoj log                       # already JSONL
```

## Color

Color is on when stdout is a terminal. Disable it with `--no-color` or by setting `NO_COLOR=1`.

## Testing

```sh
cargo test
```

The integration tests use `KUTIMOJ_CONFIG_DIR` and `KUTIMOJ_TODAY` to run hermetically against a tempdir with a pinned date.

## License

MIT — see [LICENSE](LICENSE).
