# Combined verification

The owner does not want incremental installations or a test request after each step.
Run internal checks first. Preserve existing games and saves. Do not publish releases
from work in progress. The Plan tab tracks outstanding acceptance checks.

- `cargo test --locked --workspace --all-features` exercises the Rust engine, synthetic
  cartridge layouts, session bridge and battery-save reader. The fixture feature is not
  included in the device build.
- The internal Mac workflow builds the device app separately from the simulator build,
  checks the package, runs XCUITest and exports pictures. The menus operate on real
  engine sessions with a small original test world. This does not test a commercial
  cartridge, third-party file provider, external controller or physical-device audio.
- The wild encounter UI test charges a move, saves it, releases it, rewinds one
  turn and repeats the release. After relaunch it loads the prepaid move from the
  independent quick slot, checks PP and a stat boost, catches a party member,
  uses storage, walks through a warp and checks the care desk restored HP and PP.
- Rust tests cover the Viridian block, the old man object swap and his demonstration
  battle on the synthetic world for all three games, and the flow was played on the
  local pret Red, Blue and Yellow cartridges.
- Rust tests cover Oak's Poké Ball branches on the synthetic world for all three
  games, and the branches were played on the local pret Red, Blue and Yellow cartridges.
- Rust tests cover the Route 22 rival meeting and battle on the synthetic world for
  every starter in all three games, and the flow was played on the local pret Red, Blue
  and Yellow cartridges.
- Rust tests cover the Viridian Mart parcel and Oak's Pokédex scene on the synthetic
  world, and the flow was also played on the local pret Red, Blue and Yellow cartridges.
- Rust tests cover the lab rival challenge on the synthetic world (three starters in
  each game), the heal and farewell after the win, and the rival staying away when the
  area is reloaded. The flow was also played on the local pret Red, Blue and Yellow
  cartridges.
- Rust tests cover an invented gym room whose leader carries a real gym leader's
  trainer class, the badge reward and its trainer-card list, and Cut on an invented
  tree block with and without the Cascade Badge. The same checks were also run
  against local pret cartridges (Red, Blue, Yellow).
- On a combined candidate, verify real cartridge and ZIP selection in Files, movement,
  events, audio, controls and save migration. Verify old saves, manual save, resume and
  rewind separately. Never overwrite an original cartridge save during a transfer test.
- One final owner test pass only after the roadmap features have been integrated.
