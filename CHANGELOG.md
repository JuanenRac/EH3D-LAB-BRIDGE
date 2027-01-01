# Changelog

All notable changes to this project are documented here.

## [Unreleased]

## [0.1.2] - Links that check the data they cite

**Verification:** `link` and `link-check` take the data file and refuse a record whose data changed.

**Fixes:** large deviations, phases compared the short way round, size limits and results that cannot be written.

### Fixed

- `link` and `link-check` take the data file and refuse a record whose data changed; without it they say that nothing was compared.
- An entry of the list of checks with another verdict than `recorded` no longer counts as a citation.
- Large deviations no longer give an empty root mean square, and a deviation too large for a number is marked with `overflow`.
- The size limit of an input file holds while it is read, and `import` reads the file once.
- **A result that cannot be written ends with 2 (fix),** instead of 0 with a cut or empty output.
- **Phases are compared the short way round (fix):** in a curve in `deg`, 180 and -180 are the same angle.

## [0.1.1] - Lab Bridge: instrument files, profile citations and fixes

### Added

- A zizmor check of the GitHub workflows runs on every pull request and push that changes them; it is advice, only findings of high severity or above fail the run.

- **Touchstone and delimited text become curves:** `from-touchstone` turns one trace of a Touchstone 1.x file (1 to 32 ports) into the CSV of this program, and `from-table` does it with two columns of a delimited text whose layout the person says (separator, lines to skip, columns by name or number, units, decimal comma). Version 2.0 of Touchstone is refused. Only public descriptions were used; no file of a real instrument has been read.
- **A test record keeps the citations of manufacturing profiles** (`profiles`, as `cite` of EH3D-MANUFACTURING-PROFILE writes them); a record without any has the same JSON and hash as before.
- A pass over a synthetic corpus of instrument files, with a fixed seed. 15 new tests.

### Changed

- **One word for one thing in the translations:** Spanish says "archivo" (it said "fichero" in places); Chinese says "机器" for the machine. The term the suite already used most was taken; no native speaker reviewed it.

## [0.1.0] - Test records keep the instrument settings and two records can be compared

### Fixed

- **`--help` and `-h` print the usage and end with 0 (fix).** They printed it on the error output as a wrong use (exit code 2), although the convention of the suite says that `--help` ends with 0.

### Added

- **A test record keeps the settings of the instrument and two records can be compared:** the optional `instrument_settings` holds settings by name (a name written twice is refused, and an empty name or value makes the record incomplete), and `same-setup` says what differs in the instrument, the settings, the conditions and the quantity of two complete records (exit 1 when something does). A record without settings has the same JSON and hash as before. 3 new tests.

### Changed

- Documentation: the At a glance table and the tests badge count the Rust tests together with the base tests, the stack names Rust, and the quick start, testing and build sections describe the Rust code (including that EH3D-COMMON must be cloned beside the repository)

- The documents no longer say that the link with the technical passport does not exist (`link`, `link-check`); The requirement row of the project status in the eight READMEs gives the numbers of the register of requirements (implemented, prototype and planned).

- The README now starts with the name and e-mail of the author.

## [0.0.9] - A test record is cited in the records section of the technical passport

- **A record is cited in the section `records` of the passport:** `link` now prints the entry of that section (the name of the data file and the SHA-256 of the record), `link --as-check` prints the entry of the list of checks that passports made before the section used, and `link-check` finds a record cited in either list (an exact citation anywhere is `cited`; the same data file with other content is `changed`). The hash of a record is the same as before. 5 new tests. Tried once, by hand, with EH3D-PROJECT-PASSPORT: the entry printed by `link` in a passport that it checks without findings is found by `link-check`.
- The third-party notices list every dependency of this version again.

- **The lints are the same block in every Rust repository of the suite:** `[workspace.lints.rust]` refuses unsafe code and `[workspace.lints.clippy]` denies the default groups plus `dbg_macro`, `todo` and `unimplemented`; every package takes the block with `[lints] workspace = true`.

- **The text of a file printed on one line comes from the shared command kit:** `eh3d-cli-kit` of EH3D-COMMON holds what the command line carried as its own copy; the exit codes are the convention of the whole suite and do not change: 0 done, 1 a check that did not pass, 2 a wrong use or an input that cannot be used (`3` compared but not judged stays as it is).

- **No workflow runs on a timer any more:** the scheduled triggers (and the notice sent to the central dashboard, where there was one) are removed, so GitHub Actions only works on the software of this repository when it changes or when a person starts it.

## [0.0.8] - Files are read with their size limit held, and a result that cannot be written is told, and a test record can be cited by the technical passport

- **16 more tests** of the Rust code (`tests/curves.rs`), with a fixed seed: a curve written and read again is the same; the interpolation of a straight line is exact inside the curve and gives nothing outside, and the interpolated value is always between its two neighbours; a curve compared with itself has no deviation and a constant offset is recovered at every point; the verdict of a point follows the deviation, the uncertainty and the tolerance as the documentation says, and without a tolerance or with an unknown uncertainty nothing is judged; too few compared points make a fitting curve inconclusive. And the refusals: a file that does not follow the format (every kind of bad header, numbers that are not finite, x that does not increase, an uncertainty below zero) is told with its line, and the limit of points holds on both sides. No program code changed.

- **A test record can be cited by the technical passport (`link`, `link-check`):** `link` prints the entry that cites a record in the list of checks of a passport: the name is `lab-record:` and the data file, the verdict is `recorded` and the hash is the SHA-256 of the record (the compact JSON of its fields in the order of the format; a test pins the hash of a known record). `link-check` says whether a passport cites the record (exit 0), cites a record of the same data file with other content, which means that the record changed after it was cited (exit 1), or does not cite it (exit 1). A record that is not complete is not cited. Only the list of checks of the passport is read, so a field that a newer passport adds does not stop the check.
- **14 more tests** of the Rust code for the above, among them a seeded campaign in which each record is cited once and never another, and the refusal of a passport that cannot be read or of one that is over the size limit. Written on a branch and run on one computer only (`cargo clippy -D warnings` and `cargo test`).

- **Every code file carries the header of authorship with the mail of the author:** the name of the repository and the path of the file, the author with his mail and the licence; `tools/headers.py` writes it (`--write`) and `tools/ci_validate.py` fails on a code file without it.
- **The validation of the repository refuses the address of a real machine of the workshop:** `tools/ci_validate.py` (the shared copy) fails when a tracked file holds it and asks for an address of the documentation range (192.0.2.0/24).

## [0.0.7] - Settings that are not UTF-8 text are refused and far apart points interpolate correctly

- **The test count in the README is the current one:** the README in the eight languages says 93 tests of the Rust code, as the status page does; the translations have no native review.
- **A settings file with bytes that are not UTF-8 text is refused:** the file was read with every wrong byte replaced by a replacement character, so a setting could be read that is not the one that was written. It now stops with exit code 2 and the message `the settings file is not UTF-8 text`, as a test record and a curve already did. The byte order mark is still accepted.
- **2 more tests** of the Rust code, for the above: a letter in Latin-1 in a comment (and the same letter in UTF-8, which is read), and a stray byte inside a value and a file in UTF-16.
- **Two points a long way apart on either side of zero interpolate correctly:** the difference of two numbers near the largest one did not fit, the weight of the interpolation came out as zero and the value at the middle of the span was the value of the first point. The numbers are halved first when the difference does not fit.
- **A test record or a settings file saved with a byte order mark is read:** editors of Windows put the mark at the start of a UTF-8 file and it was refused (a curve saved that way was already read).
- **18 more tests** of the Rust code: the interpolation over the whole span of the numbers, every spelling of a number that is not finite or not plain in each column of a curve, the line named for a row with a missing or an extra column, the header that was defined and no other, exactly the most points, a curve of one point, deviations and uncertainties too large to hold, a tolerance of zero, a comparison with nothing in common, the uncertainty of the file over the one of the settings, a record with a field written twice or a hash in capitals, the numbers of the settings, and the byte order mark, a directory, a file that is not text and curves in other units in the command line.

## [0.0.6] - Records say what was not checked and output lines cannot be forged

- **`record` without the data file says what it did not check:** it printed "0 findings" with no word that the hash had not been compared with any data. It now says so; the exit code does not change.
- **1 more test** of the Rust code, for the above.
- **A name read from a file can no longer forge a line of the output:** line breaks and control characters in the units shown by `import` and the error messages are printed as spaces. What is compared, hashed and the exit codes do not change.
- **1 more test** of the Rust code, for the above.

## [0.0.5] - Records that are not UTF-8 are refused, and many more tests

- **A test record that is not UTF-8 text is refused:** the bytes that were not text were replaced and the record was accepted with other letters than the ones written.
- **A JSON array is no longer read as a record:** only an object is.
- **8 more tests** of the Rust code: seeded curves read back and interpolated between their neighbours, the limits of points, tolerance and coverage exactly on their edge and a record cut at every place.
- **More tests, for the shared tools of the base and for the curves and the records:** `tools/test_shared_tools.py` adds 65 tests that run the lessons linter, the workflow check, the CHANGELOG check of a pull request and the banner check on small inputs made by the test itself (findings, baselines, exit codes and the shape of what they print). The Rust code gets 18 more: seeded curves with and without uncertainty written and read again are the same curve and the same text, 20 000 points are read without a panic, the curve answers exactly on every node and between the neighbours elsewhere, a question that is not a number has no answer, each kind of bad file is refused with the line of the fault (also after blank lines), a value that is not finite is refused however it is spelt, the most points is read and one more is not, the known SHA-256 of nothing and of a million bytes, a text that is not a record is an error and never a panic, and a record names every missing part in a fixed order.
- **The register of requirements names a test for each row:** `docs/REQUIREMENTS.md` has one row for each capability with an identifier (`LBRI-001` on), its state (planned, prototype, implemented or validated), how far it is (done, partial, pending or blocked), its evidence (simulator, host-test or none), the test that shows it and its limits; a capability that is not written names the test that will show it. `tests/reqs.rs` reads the table and fails when a test does not exist, when a state does not agree with the progress or the evidence, when `docs/STATUS.md` does not say the same numbers, when a README does not link the documents or when a document holds a date or a private reference. `docs/SCOPE.md`, `docs/STATUS.md` and `docs/NOT_YET.md` are rewritten to the same shape and the eight READMEs link the five documents.
- The shared workflow checker (`tools/workflow_hygiene.py`) is the current one of the documentation hub: the filters under a trigger (branches, paths, types) are no longer read as events.

## [0.0.4] - Clearer CSV errors and the place of the largest deviation

- **The threat model says what the code already does:** the rows of `docs/THREAT_MODEL.md` that have a mitigation in the code and a test for it are marked `partial` and name the tests and what is still not covered; the rows without either stay `planned`.

- **A comparison that could not be judged no longer exits with 0:** `compare` exits with 3 when the verdict is `not_judged` (no tolerance, an unknown uncertainty) or `inconclusive`, so a script that reads only the exit code cannot take it for a pass; the new setting `exit_on_unjudged = no` keeps the old exit code 0. Tests cover both.
- **A comparison that left most of the measured points out is no longer "within":** the result now states the share of the measured points that were compared (`coverage`), and when every compared point fits the tolerance but that share is below the new `min_coverage` setting (0.9 unless the settings file says otherwise, 0 turns the check off), the verdict is inconclusive instead of within. A point beyond the tolerance still makes the verdict outside whatever the coverage. Tested on synthetic curves with 1 of 11 points inside the simulated range.
- **A simulated bench:** `sim::SimBench` writes the file an instrument would export (a true line plus noise from a seeded generator, so the same seed gives the same file) and damages it on request: a spike, a drift, a clock that steps back, lost points, a lost unit, a text value, a file cut short or an empty one. `tests/simulation.rs` checks that a clean file is read back and judged, that each failure is refused at its own line or found at its own point, that a record made from the clean file does not accept the cut one, and that the next clean file is judged again. The manifest now says `simulator` as its evidence. No real instrument has been used.
- **A curve file with semicolons or tabs says so:** a header separated by `;` or by tabs (the export of many instruments and of spreadsheets in some regions) is refused with a message that says the columns must be separated by commas, instead of a count of columns that makes no sense.
- **The comparison says where the largest deviation is:** the result has a new field `max_abs_deviation_at`, the x of the point with the largest absolute deviation (the first one when several are equal), next to `max_abs_deviation`; it is null when no point was compared.
- **The settings refuse `max_file_bytes = 0`:** a limit of zero bytes would refuse every curve and record, so it is a bad value of its line.

## [0.0.3] - Shared validation tools, a split CI and a pinned Rust toolchain

- **A picture of the command line in the README:** `images/screens/lab-bridge-01-cli.png` shows `import` and `compare` on a measured and a simulated curve with the tolerance of the settings file, taken from the built program; it is shown in the eight READMEs.
- **The shared validation tools are updated:** the validator also runs the workflow and lessons checks of the suite with their latest rules, including a check to run before every push.
- **The CI validation checks the workflows and the lessons of past CI failures against a baseline:** `tools/workflow_hygiene.py` and `tools/lessons_lint.py` (copies of the shared tools) run in the validation, and only findings that are not in `tools/workflow_hygiene_baseline.json` and `tools/lessons_lint_baseline.json` fail it, so what exists today stays as it is and a new one is caught. `python tools/workflow_hygiene.py --root . --detail` and `python tools/lessons_lint.py --repo .` list the findings.
- **The validation of the CI is the reusable one of the documentation hub:** the job `validate` calls `validate.yml` of EH3D-DOCS (pinned by commit) and the check of the CHANGELOG is a job of its own.
- **The CI is split in two workflows:** the validation of the repository (manifest, documentation, pictures, tools) stays in `ci.yml` and the Rust jobs move to `rust.yml`, which does not run for a change that only touches Markdown files or pictures, so a change of the documentation no longer builds the code on two systems, and they keep a cache of the build. The names of the jobs are the same.
- **The Rust toolchain is pinned:** `rust-toolchain.toml` fixes the version of Rust (the same one in every repository of the suite) with `rustfmt` and `clippy`, the workflows install that version and not `stable`, so a new release of Rust cannot turn the CI red by itself.

## [0.0.2] - First release: the library, the command line, the stable error codes and the tests

- Add the library: a measured curve read from one defined CSV format with the unit of each column in the header and an optional uncertainty column.
- Add the test record with instrument, conditions, quantity and the SHA-256 of the data, rejected when a part is missing, and the comparison with a simulated curve with deviation, expanded uncertainty and a verdict that is within, outside, inconclusive or not judged; there is no default tolerance. Stable codes `PHOENIX-LBRI-001` to `PHOENIX-LBRI-004`.
- Add the command line (`import`, `compare`, `record`) and a settings file; run format, lints and tests of the Rust code on Linux and Windows in the CI.
- **Brand:** Add the application icon and the logos of the program.
- **Shared checks updated:** the validator also compares the badge and the Version row of the README with the manifest, fails when one of its checks cannot run, and the CHANGELOG step of the workflow reads the base branch from the environment.
- **The workflows are hardened:** every action is pinned by its commit with its version in a comment, and the checkouts keep no credentials.

## [0.0.1] - The base of the repository

- **The base that every repository of the suite has:** the manifest, the README files in eight languages, this changelog, the CI workflow, the issue and pull-request templates, and the shared checks of EH3D-DOCS (the repository check and the drawers of the two README pictures).
- **A planned project, described honestly:** the scope, the requirements (all planned), the relations with other repositories, the threat model, the decisions that apply and the rules for writing code are in `docs/`; there is no code yet.
