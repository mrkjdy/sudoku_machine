# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).
Game versions follow the [release versioning policy](README.md#release-versioning).


## [0.5.1](https://github.com/mrkjdy/sudoku_machine/compare/sudoku_machine-v0.5.0...sudoku_machine-v0.5.1) - 2027-01-01

### Other

- *(deps)* bump fearless_simd from 1.3.0 to 1.4.0 ([#365](https://github.com/mrkjdy/sudoku_machine/pull/365))
- *(deps)* bump uuid from 1.29.3 to 1.30.0 ([#364](https://github.com/mrkjdy/sudoku_machine/pull/364))
- *(deps)* bump skrifa from 0.44.0 to 0.50.0 ([#363](https://github.com/mrkjdy/sudoku_machine/pull/363))
- *(deps)* bump unicode-segmentation from 1.13.3 to 1.14.0 ([#362](https://github.com/mrkjdy/sudoku_machine/pull/362))
- *(deps)* bump async-task from 4.7.1 to 4.8.0 ([#361](https://github.com/mrkjdy/sudoku_machine/pull/361))
- *(deps)* bump zbus from 5.19.0 to 5.19.3 ([#359](https://github.com/mrkjdy/sudoku_machine/pull/359))
- *(deps)* bump moxcms from 0.8.1 to 0.8.2 ([#358](https://github.com/mrkjdy/sudoku_machine/pull/358))
- *(deps)* bump smallvec from 1.16.7 to 1.16.8 ([#357](https://github.com/mrkjdy/sudoku_machine/pull/357))
- *(deps)* bump pastey from 0.2.3 to 0.2.4 in the patches group ([#356](https://github.com/mrkjdy/sudoku_machine/pull/356))
- *(deps)* explain why Parley must stay aligned with Bevy ([#355](https://github.com/mrkjdy/sudoku_machine/pull/355))
- review dependency vulnerabilities on pull requests to main ([#354](https://github.com/mrkjdy/sudoku_machine/pull/354))
- *(deps)* bump async-io from 2.6.0 to 2.7.0 ([#351](https://github.com/mrkjdy/sudoku_machine/pull/351))
- *(deps)* bump async-fs from 2.2.0 to 2.3.0 ([#350](https://github.com/mrkjdy/sudoku_machine/pull/350))
- *(deps)* bump tokio from 1.54.2 to 1.55.0 ([#349](https://github.com/mrkjdy/sudoku_machine/pull/349))
- *(deps)* bump polling from 3.11.0 to 3.12.0 ([#348](https://github.com/mrkjdy/sudoku_machine/pull/348))
- *(deps)* bump async-process from 2.5.0 to 2.6.0 ([#347](https://github.com/mrkjdy/sudoku_machine/pull/347))
- *(deps)* bump indexmap from 2.14.2 to 2.15.0 ([#346](https://github.com/mrkjdy/sudoku_machine/pull/346))
- *(deps)* bump futures-lite from 2.6.1 to 2.7.0 ([#345](https://github.com/mrkjdy/sudoku_machine/pull/345))
- *(deps)* bump cc from 1.12.0 to 1.15.0 ([#344](https://github.com/mrkjdy/sudoku_machine/pull/344))
- *(deps)* bump http from 1.5.0 to 1.6.0 ([#343](https://github.com/mrkjdy/sudoku_machine/pull/343))
- *(deps)* bump the patches group with 51 updates ([#342](https://github.com/mrkjdy/sudoku_machine/pull/342))
- *(deps)* bump rust-toolchain from 1.100 to 1.101 ([#338](https://github.com/mrkjdy/sudoku_machine/pull/338))
- lock GitHub Actions dependencies and verify workflow coverage ([#337](https://github.com/mrkjdy/sudoku_machine/pull/337))
- *(deps)* group routine Dependabot updates and check Cargo every weekday ([#336](https://github.com/mrkjdy/sudoku_machine/pull/336))
- *(deps)* bump tracing from 0.1.44 to 0.1.45 ([#330](https://github.com/mrkjdy/sudoku_machine/pull/330))
- *(deps)* bump serde from 1.0.229 to 1.0.230 ([#329](https://github.com/mrkjdy/sudoku_machine/pull/329))
- *(deps)* bump serde_json from 1.0.156 to 1.0.157 ([#328](https://github.com/mrkjdy/sudoku_machine/pull/328))
- *(deps)* bump tracing-subscriber from 0.3.23 to 0.3.24 ([#327](https://github.com/mrkjdy/sudoku_machine/pull/327))
- *(deps)* bump indoc from 2.0.8 to 2.0.9 ([#326](https://github.com/mrkjdy/sudoku_machine/pull/326))

## [0.5.0](https://github.com/mrkjdy/sudoku_machine/compare/sudoku_machine-v0.4.0...sudoku_machine-v0.5.0) - 2026-12-19

### Added

- add Pen and Pencil modes to Classic Sudoku ([#313](https://github.com/mrkjdy/sudoku_machine/pull/313))
- enlarge the Sudoku board in mobile landscape ([#310](https://github.com/mrkjdy/sudoku_machine/pull/310))
- support touch-only digit entry in Classic Sudoku ([#301](https://github.com/mrkjdy/sudoku_machine/pull/301))
- add a Puzzle info dialog to the Game screen ([#299](https://github.com/mrkjdy/sudoku_machine/pull/299))
- add search to puzzle History ([#288](https://github.com/mrkjdy/sudoku_machine/pull/288))
- show created and last played dates in History ([#286](https://github.com/mrkjdy/sudoku_machine/pull/286))
- persist last played timestamps for Sudoku attempts ([#285](https://github.com/mrkjdy/sudoku_machine/pull/285))
- add Copy Seed to History playthrough cards ([#284](https://github.com/mrkjdy/sudoku_machine/pull/284))
- add Retry to History playthrough cards ([#283](https://github.com/mrkjdy/sudoku_machine/pull/283))
- show responsive playthrough cards in History ([#282](https://github.com/mrkjdy/sudoku_machine/pull/282))
- add History and resume for Classic Sudoku ([#279](https://github.com/mrkjdy/sudoku_machine/pull/279))
- unify Classic playthrough persistence across desktop and browser ([#275](https://github.com/mrkjdy/sudoku_machine/pull/275))
- persist Classic Sudoku playthrough history ([#264](https://github.com/mrkjdy/sudoku_machine/pull/264))
- persist Classic Sudoku progress across desktop sessions ([#263](https://github.com/mrkjdy/sudoku_machine/pull/263))
- persist Classic Sudoku progress across browser sessions ([#262](https://github.com/mrkjdy/sudoku_machine/pull/262))
- add versioned saves for classic Sudoku sessions ([#261](https://github.com/mrkjdy/sudoku_machine/pull/261))

### Fixed

- improve touch feedback on the Classic Sudoku number pad ([#325](https://github.com/mrkjdy/sudoku_machine/pull/325))
- place the caret where players tap in the browser text fields ([#324](https://github.com/mrkjdy/sudoku_machine/pull/324))
- match number pad digit sizes to the Sudoku grid ([#323](https://github.com/mrkjdy/sudoku_machine/pull/323))
- keep browser text field focus in sync ([#322](https://github.com/mrkjdy/sudoku_machine/pull/322))
- Clear the selected cell in both entry modes ([#321](https://github.com/mrkjdy/sudoku_machine/pull/321))
- keep mobile text fields visible above the keyboard ([#320](https://github.com/mrkjdy/sudoku_machine/pull/320))
- use regular font weight for penciled-in numbers ([#314](https://github.com/mrkjdy/sudoku_machine/pull/314))
- make the selected Sudoku cell easier to see ([#312](https://github.com/mrkjdy/sudoku_machine/pull/312))
- keep Start reachable on short New Puzzle screens ([#304](https://github.com/mrkjdy/sudoku_machine/pull/304))
- open mobile keyboard for History and seed inputs ([#296](https://github.com/mrkjdy/sudoku_machine/pull/296))
- preserve active puzzles across screen transitions ([#260](https://github.com/mrkjdy/sudoku_machine/pull/260))
- validate Classic Sudoku boards before solving ([#256](https://github.com/mrkjdy/sudoku_machine/pull/256))
- remove distinct clues from classic Sudoku puzzles ([#253](https://github.com/mrkjdy/sudoku_machine/pull/253))

### Other

- *(deps)* bump resvg from 0.50.0 to 0.51.0 ([#294](https://github.com/mrkjdy/sudoku_machine/pull/294))
- *(deps)* bump tokio from 1.54.1 to 1.54.2 ([#293](https://github.com/mrkjdy/sudoku_machine/pull/293))
- *(deps)* bump getrandom from 0.4.3 to 0.4.4 ([#292](https://github.com/mrkjdy/sudoku_machine/pull/292))
- *(deps)* bump rustls from 0.23.48 to 0.23.49 ([#291](https://github.com/mrkjdy/sudoku_machine/pull/291))
- *(deps)* bump rand from 0.10.4 to 0.10.5 ([#290](https://github.com/mrkjdy/sudoku_machine/pull/290))
- cover Sudoku History resume after a restart ([#280](https://github.com/mrkjdy/sudoku_machine/pull/280))
- share playthrough switching for Continue and New Puzzle ([#278](https://github.com/mrkjdy/sudoku_machine/pull/278))
- limit browser integration concurrency ([#272](https://github.com/mrkjdy/sudoku_machine/pull/272))
- reuse workspace builds for benchmark smoke tests ([#271](https://github.com/mrkjdy/sudoku_machine/pull/271))
- split native and Wasm Rust checks ([#270](https://github.com/mrkjdy/sudoku_machine/pull/270))
- render the Classic game from the shared puzzle model ([#259](https://github.com/mrkjdy/sudoku_machine/pull/259))
- share seeded Sudoku generation across variants ([#258](https://github.com/mrkjdy/sudoku_machine/pull/258))
- share the iterative Sudoku solver across variants ([#257](https://github.com/mrkjdy/sudoku_machine/pull/257))
- *(deps)* bump rustls from 0.23.47 to 0.23.48 ([#249](https://github.com/mrkjdy/sudoku_machine/pull/249))
- make Classic Sudoku benchmarks repeatable ([#254](https://github.com/mrkjdy/sudoku_machine/pull/254))
- *(deps)* bump serde_json from 1.0.154 to 1.0.156 ([#250](https://github.com/mrkjdy/sudoku_machine/pull/250))
- pin Release-plz tag format and exclude xtask ([#247](https://github.com/mrkjdy/sudoku_machine/pull/247))
- fix the v0.4.0 changelog comparison link ([#246](https://github.com/mrkjdy/sudoku_machine/pull/246))

## [0.4.0](https://github.com/mrkjdy/sudoku_machine/compare/v0.3.0...sudoku_machine-v0.4.0) - 2026-12-07

### Added

- expose Sudoku grid accessibility and migrate cell interactions ([#224](https://github.com/mrkjdy/sudoku_machine/pull/224))
- add a favicon ([#204](https://github.com/mrkjdy/sudoku_machine/pull/204))
- share Wasm site builds between local runs and releases ([#183](https://github.com/mrkjdy/sudoku_machine/pull/183))
- classic ui ([#93](https://github.com/mrkjdy/sudoku_machine/pull/93))

### Fixed

- enable device-width viewport on mobile ([#236](https://github.com/mrkjdy/sudoku_machine/pull/236))
- fit the Sudoku board on small viewports ([#235](https://github.com/mrkjdy/sudoku_machine/pull/235))
- make Home and New Puzzle responsive on small viewports ([#234](https://github.com/mrkjdy/sudoku_machine/pull/234))
- correct Game header wrapping at high DPI ([#233](https://github.com/mrkjdy/sudoku_machine/pull/233))
- filter secondary pointer presses before button activation ([#222](https://github.com/mrkjdy/sudoku_machine/pull/222))
- skip unused asset metadata checks ([#203](https://github.com/mrkjdy/sudoku_machine/pull/203))
- keep the web game responsive after Escape on Home ([#158](https://github.com/mrkjdy/sudoku_machine/pull/158))
- handle clipboard failures without crashing ([#156](https://github.com/mrkjdy/sudoku_machine/pull/156))
- packaging ([#134](https://github.com/mrkjdy/sudoku_machine/pull/134))

### Other

- declare the Game header with Bevy scene notation ([#228](https://github.com/mrkjdy/sudoku_machine/pull/228))
- declare the New Puzzle layout with Bevy scene notation ([#227](https://github.com/mrkjdy/sudoku_machine/pull/227))
- pilot Bevy scene notation on Home ([#226](https://github.com/mrkjdy/sudoku_machine/pull/226))
- migrate button styling to Bevy picking ([#225](https://github.com/mrkjdy/sudoku_machine/pull/225))
- replace legacy pointer focus with Bevy picking ([#223](https://github.com/mrkjdy/sudoku_machine/pull/223))
- validate PR titles against the release commit policy ([#221](https://github.com/mrkjdy/sudoku_machine/pull/221))
- upgrade to Bevy 0.20 ([#220](https://github.com/mrkjdy/sudoku_machine/pull/220))
- version game releases independently of api ([#217](https://github.com/mrkjdy/sudoku_machine/pull/217))
- run presubmit extras in separate PR workflows ([#215](https://github.com/mrkjdy/sudoku_machine/pull/215))
- centralize PR label dispatch ([#213](https://github.com/mrkjdy/sudoku_machine/pull/213))
- add native integration coverage ([#212](https://github.com/mrkjdy/sudoku_machine/pull/212))
- add a native Bevy UI test hook ([#211](https://github.com/mrkjdy/sudoku_machine/pull/211))
- share integration scenarios and UI assertions ([#210](https://github.com/mrkjdy/sudoku_machine/pull/210))
- *(deps)* bump strum_macros from 0.27.2 to 0.28.0 ([#208](https://github.com/mrkjdy/sudoku_machine/pull/208))
- *(deps)* bump rustls from 0.23.46 to 0.23.47 ([#209](https://github.com/mrkjdy/sudoku_machine/pull/209))
- share the Rust cache from main and automate toolchain updates ([#205](https://github.com/mrkjdy/sudoku_machine/pull/205))
- document when to use each kind of test ([#202](https://github.com/mrkjdy/sudoku_machine/pull/202))
- run browser integration tests on labeled PRs and main ([#199](https://github.com/mrkjdy/sudoku_machine/pull/199))
- add Rust Cucumber runner for packaged WebGPU game ([#194](https://github.com/mrkjdy/sudoku_machine/pull/194))
- expose read-only UI state in browser test builds ([#193](https://github.com/mrkjdy/sudoku_machine/pull/193))
- cargo update ([#191](https://github.com/mrkjdy/sudoku_machine/pull/191))
- *(deps)* bump dark-light from 2.0.0 to 3.0.0 ([#189](https://github.com/mrkjdy/sudoku_machine/pull/189))
- *(deps)* bump tempfile from 3.23.0 to 3.27.0 ([#190](https://github.com/mrkjdy/sudoku_machine/pull/190))
- *(deps)* bump tower-http from 0.6.11 to 0.7.1 ([#188](https://github.com/mrkjdy/sudoku_machine/pull/188))
- *(deps)* bump strum from 0.27.2 to 0.28.0 ([#187](https://github.com/mrkjdy/sudoku_machine/pull/187))
- *(deps)* bump arrayvec from 0.7.6 to 0.7.8 ([#186](https://github.com/mrkjdy/sudoku_machine/pull/186))
- automate Wasm browser test setup with xtask ([#182](https://github.com/mrkjdy/sudoku_machine/pull/182))
- pilot Bevy EditableText for the New Puzzle seed field ([#170](https://github.com/mrkjdy/sudoku_machine/pull/170))
- reduce build and bench caching ([#172](https://github.com/mrkjdy/sudoku_machine/pull/172))
- run wasm clippy too ([#171](https://github.com/mrkjdy/sudoku_machine/pull/171))
- adopt Bevy UI widgets and centralize keyboard navigation ([#165](https://github.com/mrkjdy/sudoku_machine/pull/165))
- upgrade to Bevy 0.19 ([#163](https://github.com/mrkjdy/sudoku_machine/pull/163))
- replace font-based icons with custom SVGs ([#159](https://github.com/mrkjdy/sudoku_machine/pull/159))
- use Bevy's UI feature collection ([#155](https://github.com/mrkjdy/sudoku_machine/pull/155))
- upgrade to Bevy 0.18 and bevy_defer 0.17.0 ([#154](https://github.com/mrkjdy/sudoku_machine/pull/154))
- store seed field's editable value separately from display text ([#151](https://github.com/mrkjdy/sudoku_machine/pull/151))
- derive navigation from ScreenState ([#150](https://github.com/mrkjdy/sudoku_machine/pull/150))
- use InputFocus ([#148](https://github.com/mrkjdy/sudoku_machine/pull/148))
- deterministic Escape handling ([#145](https://github.com/mrkjdy/sudoku_machine/pull/145))
- use DespawnOnExit ([#144](https://github.com/mrkjdy/sudoku_machine/pull/144))
- upgrade Bevy to 0.17 and `bevy_defer` to 0.15.1 ([#143](https://github.com/mrkjdy/sudoku_machine/pull/143))
- upgrade rand, rand_seeder, and getrandom ([#142](https://github.com/mrkjdy/sudoku_machine/pull/142))
- upgrade wasm-bindgen-futures and add test ([#141](https://github.com/mrkjdy/sudoku_machine/pull/141))
- upgrade rand ([#140](https://github.com/mrkjdy/sudoku_machine/pull/140))
- split pre-submit, post-submit, and release workflows ([#139](https://github.com/mrkjdy/sudoku_machine/pull/139))
- don't optimize as much on regular prs ([#137](https://github.com/mrkjdy/sudoku_machine/pull/137))
- separate workflow for benchmarks ([#136](https://github.com/mrkjdy/sudoku_machine/pull/136))
- package on release prs and create draft ([#135](https://github.com/mrkjdy/sudoku_machine/pull/135))
- upgrade to rust 1.100.0 ([#133](https://github.com/mrkjdy/sudoku_machine/pull/133))
- *(deps)* bump actions/checkout from 6 to 7 ([#132](https://github.com/mrkjdy/sudoku_machine/pull/132))
- *(deps)* bump rand from 0.9.2 to 0.9.3 ([#131](https://github.com/mrkjdy/sudoku_machine/pull/131))
- *(deps)* bump actions/upload-pages-artifact from 4 to 5 ([#130](https://github.com/mrkjdy/sudoku_machine/pull/130))
- *(deps)* bump actions/configure-pages from 5 to 6 ([#129](https://github.com/mrkjdy/sudoku_machine/pull/129))
- *(deps)* bump actions/deploy-pages from 4 to 5 ([#128](https://github.com/mrkjdy/sudoku_machine/pull/128))
- *(deps)* bump mshick/add-pr-comment from 2 to 3 ([#127](https://github.com/mrkjdy/sudoku_machine/pull/127))
- *(deps)* bump actions/upload-artifact from 6 to 7 ([#126](https://github.com/mrkjdy/sudoku_machine/pull/126))
- *(deps)* bump actions/download-artifact from 7 to 8 ([#125](https://github.com/mrkjdy/sudoku_machine/pull/125))
- *(deps)* bump bytes from 1.10.1 to 1.11.1 ([#124](https://github.com/mrkjdy/sudoku_machine/pull/124))
- *(deps)* bump actions/upload-artifact from 5 to 6 ([#117](https://github.com/mrkjdy/sudoku_machine/pull/117))
- *(deps)* bump actions/download-artifact from 6 to 7 ([#118](https://github.com/mrkjdy/sudoku_machine/pull/118))
- *(deps)* bump wasm-bindgen-futures from 0.4.55 to 0.4.56 ([#116](https://github.com/mrkjdy/sudoku_machine/pull/116))
- *(deps)* bump actions/checkout from 5 to 6 ([#115](https://github.com/mrkjdy/sudoku_machine/pull/115))
- document run commands and wasm-bindgen stuff ([#113](https://github.com/mrkjdy/sudoku_machine/pull/113))
- disable non-classic modes for now ([#110](https://github.com/mrkjdy/sudoku_machine/pull/110))
- *(deps)* bump wasm-bindgen-futures from 0.4.54 to 0.4.55 ([#107](https://github.com/mrkjdy/sudoku_machine/pull/107))
- optimize caching ([#109](https://github.com/mrkjdy/sudoku_machine/pull/109))
- *(deps)* bump indoc from 2.0.6 to 2.0.7 ([#103](https://github.com/mrkjdy/sudoku_machine/pull/103))
- switch x86 macos runner to macos-15-intel ([#108](https://github.com/mrkjdy/sudoku_machine/pull/108))
- *(deps)* bump actions/upload-artifact from 4 to 5 ([#106](https://github.com/mrkjdy/sudoku_machine/pull/106))
- *(deps)* bump actions/download-artifact from 5 to 6 ([#105](https://github.com/mrkjdy/sudoku_machine/pull/105))
- *(deps)* bump getrandom from 0.3.3 to 0.3.4 ([#101](https://github.com/mrkjdy/sudoku_machine/pull/101))
- *(deps)* bump num_enum from 0.7.4 to 0.7.5 ([#102](https://github.com/mrkjdy/sudoku_machine/pull/102))

## [0.3.0](https://github.com/mrkjdy/sudoku_machine/compare/v0.2.0...v0.3.0) - 2025-09-29

### Added

- enable webgpu ([#98](https://github.com/mrkjdy/sudoku_machine/pull/98))

### Fixed

- hide nav on home ([#97](https://github.com/mrkjdy/sudoku_machine/pull/97))
- implement iterative solution visitor, improve perf, fix lint, and various refactors ([#95](https://github.com/mrkjdy/sudoku_machine/pull/95))

### Other

- cargo update ([#96](https://github.com/mrkjdy/sudoku_machine/pull/96))
- *(deps)* bump wasm-bindgen-futures from 0.4.51 to 0.4.53 ([#94](https://github.com/mrkjdy/sudoku_machine/pull/94))
- *(deps)* bump wasm-bindgen-futures from 0.4.50 to 0.4.51 ([#92](https://github.com/mrkjdy/sudoku_machine/pull/92))
- *(deps)* bump actions/upload-pages-artifact from 3 to 4 ([#90](https://github.com/mrkjdy/sudoku_machine/pull/90))
- *(deps)* bump tracing-subscriber from 0.3.19 to 0.3.20 ([#91](https://github.com/mrkjdy/sudoku_machine/pull/91))
- *(deps)* bump arboard from 3.6.0 to 3.6.1 ([#89](https://github.com/mrkjdy/sudoku_machine/pull/89))
- use rust-toolchain.toml ([#88](https://github.com/mrkjdy/sudoku_machine/pull/88))
- *(deps)* bump actions/checkout from 4 to 5 ([#86](https://github.com/mrkjdy/sudoku_machine/pull/86))
- *(deps)* bump actions/download-artifact from 4 to 5 ([#85](https://github.com/mrkjdy/sudoku_machine/pull/85))

## [0.2.0](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.8...v0.2.0) - 2025-08-03

### Added

- use symbols and font for nav button ([#67](https://github.com/mrkjdy/sudoku_machine/pull/67))

### Fixed

- make fps counter actually readable ([#83](https://github.com/mrkjdy/sudoku_machine/pull/83))
- couple issues after 0.16 upgrade ([#65](https://github.com/mrkjdy/sudoku_machine/pull/65))
- disable BorderlessFullscreen on wasm ([#49](https://github.com/mrkjdy/sudoku_machine/pull/49))

### Other

- *(deps)* bump rand from 0.9.1 to 0.9.2 ([#82](https://github.com/mrkjdy/sudoku_machine/pull/82))
- *(deps)* bump strum_macros from 0.27.1 to 0.27.2 ([#81](https://github.com/mrkjdy/sudoku_machine/pull/81))
- *(deps)* bump strum from 0.27.1 to 0.27.2 ([#80](https://github.com/mrkjdy/sudoku_machine/pull/80))
- bump arboard to 3.6.0 ([#84](https://github.com/mrkjdy/sudoku_machine/pull/84))
- *(deps)* bump num_enum from 0.7.3 to 0.7.4 ([#78](https://github.com/mrkjdy/sudoku_machine/pull/78))
- create issues for TODOs ([#68](https://github.com/mrkjdy/sudoku_machine/pull/68))
- *(deps)* bump bevy from 0.16.0 to 0.16.1 ([#77](https://github.com/mrkjdy/sudoku_machine/pull/77))
- split up themed ([#66](https://github.com/mrkjdy/sudoku_machine/pull/66))
- *(deps)* bump getrandom from 0.3.2 to 0.3.3 ([#64](https://github.com/mrkjdy/sudoku_machine/pull/64))
- upgrade to bevy 0.16 ([#63](https://github.com/mrkjdy/sudoku_machine/pull/63))
- *(deps)* bump rand from 0.9.0 to 0.9.1 ([#60](https://github.com/mrkjdy/sudoku_machine/pull/60))
- add CODEOWNERS ([#59](https://github.com/mrkjdy/sudoku_machine/pull/59))
- *(deps)* bump divan from 0.1.17 to 0.1.18 ([#54](https://github.com/mrkjdy/sudoku_machine/pull/54))
- *(deps)* bump arboard from 3.4.1 to 3.5.0 ([#53](https://github.com/mrkjdy/sudoku_machine/pull/53))
- *(deps)* bump getrandom from 0.3.1 to 0.3.2 ([#52](https://github.com/mrkjdy/sudoku_machine/pull/52))
- *(deps)* bump crossbeam-channel from 0.5.14 to 0.5.15 ([#55](https://github.com/mrkjdy/sudoku_machine/pull/55))
- only cargo build on non-release events ([#58](https://github.com/mrkjdy/sudoku_machine/pull/58))
- don't install code signing cert on dependabot ([#56](https://github.com/mrkjdy/sudoku_machine/pull/56))
- cargo update ([#50](https://github.com/mrkjdy/sudoku_machine/pull/50))

## [0.1.8](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.7...v0.1.8) - 2025-02-28

### Fixed

- macOS code signing (#45)
- use correct path for wasm import in index.html (#43)

### Other

- add job to deploy to GitHub pages (#47)
- setup fps counter (#46)

## [0.1.7](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.6...v0.1.7) - 2025-02-21

### Fixed

- wasm building and clipboard (#40)

### Other

- build binaries on all PRs and remove macOS env vars (#42)
- build binaries on release PRs (#41)
- *(deps)* bump strum_macros from 0.27.0 to 0.27.1 (#38)
- *(deps)* bump strum from 0.27.0 to 0.27.1 (#37)

## [0.1.6](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.5...v0.1.6) - 2025-02-17

### Other

- upgrade actions/upload-artifact (#35)

## [0.1.5](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.4...v0.1.5) - 2025-02-17

### Other

- explicitly set release-plz release outputs so that dependent jobs can use them (#33)
- only enable bevy dynamic_linking with d aliases (#32)

## [0.1.4](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.3...v0.1.4) - 2025-02-17

### Other

- use toJSON to stringify release plz release output (#30)

## [0.1.3](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.2...v0.1.3) - 2025-02-17

### Other

- use PAT instead of default GITHUB_TOKEN to trigger other workflows (#29)
- print release-plz release output (#27)

## [0.1.2](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.1...v0.1.2) - 2025-02-16

### Other

- use releases_created as boolean rather than string (#25)

## [0.1.1](https://github.com/mrkjdy/sudoku_machine/compare/v0.1.0...v0.1.1) - 2025-02-16

### Other

- build binaries in workflow after successful release-plz release and fix changelog header (#23)

## [0.1.0](https://github.com/mrkjdy/sudoku_machine/releases/tag/v0.1.0) - 2025-02-16

### Added

- create a new puzzle screen and code to generate classic puzzles

### Fixed

- use correct path for LICENSE.txt in README.md
- use correct path for Heroicons license
- correct PartialOrd for ElementSet

### Other

- add system dependencies to release-plz workflow (#22)
- release v0.1.0 (#19)
- release v0.1.0 (#16)
- add repository and author to Cargo.toml (#17)
- release v0.1.0 (#13)
- add bench to ci (#14)
- release v0.1.0 (#10)
- fix CI / CD (#11)
- Revert "chore: release v0.1.1"
- fix errors in benches/
- update test data after upgrading rand crates
- update dependencies
- Merge branch 'main' into dependabot/cargo/strum-0.27.0
- configure description and license in Cargo.toml
- configure publishing to crates.io
- use correct trigger for binary release and name for release-plz workflows
- release v0.1.0
- configure ci and release workflows
- create dependabot.yml
- use indoc for puzzle descriptions
- create README.md and licenses
- address clippy issues
- remove commented code
- use structs with default instead of builder pattern
- rename package to sudoku_machine
- upgrade to bevy 0.15
- setup bevy
- create new project with cargo
