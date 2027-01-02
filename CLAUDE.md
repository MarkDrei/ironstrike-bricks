# Ironstrike Bricks

Lasting decisions and working rules for this repo (project brief of 2026-12-28, plus later user decisions).

## Code style
- Apply the ponytail skill (`.claude/skills/ponytail`, from DietrichGebert/ponytail, MIT) to all work in
  this repo: smallest complete change, no unrequested abstractions, keep the code lean (user's wish).

## Goal
A block-world game in Rust: a very large, procedurally generated world of blocks (in the spirit of
block-building games, but our own). Web version plus a Windows download. Single player only.
Peaceful, with progress through residents and biomes: `docs/vision.md` (German). Check it before larger
features and keep its status table current; brainstorm open points with the user, do not build them unasked.

## Working with the user
- The user steers from the Claude mobile app, usually on a phone. Answer in German, short.
- They cannot see the terminal or local files: show progress with screenshots and short videos
  (SendUserFile). Look at every image before sending it.

## Machine limits (VPS ironstrike.de, shared)
- 6 cores, ~3.5 GB RAM free, no GPU, ~11 other sessions and live sites. Keep RAM low.
- Working rhythm (retro with the user, 2026-12-29): after every change `scripts/check.sh quick` (seconds), the full
  gate once before the push. Push every finished feature on its own. Keep working while CI builds, and go on with an
  announced next step instead of stopping. Never judge a run by the exit code of a pipe; look for "e2e passed".
- **Tests (user decision 2026-12-29): most of the functionality is proven by fast unit tests**, integration tests come
  after they are green. Three layers, always use the first that can show it:
  1. `bricks_world`: rules and numbers without an engine. New logic goes here whenever it can.
  2. `crates/bricks_game/src/tests.rs`: the whole game without window, graphics and sound (10 tests in 6 s). Keys and
     taps go in like from a window; look at the resources afterwards. Every new feature gets a test here. An action may
     take effect one step after the tap.
  3. `capture.cjs e2e`: only what needs a browser (drawing, sound, stored games, pause). Rarely add something here.
- Two sessions work on this repo (second clone `ironstrike-bricks-2`): heavy commands only through
  `flock ~/.cache/bricks-heavy.lock <command>`, pull before pushing, agree by message who changes which files.
- **Work locally, never wait for CI** (user decision 2026-12-28). `scripts/check.sh` is the gate before
  every push: format, clippy, unit tests, local web build (dev profile, 3 jobs, niced), then
  the browser part in headless Chromium. Push when it is green and carry on; look at the CI result later
  and fix or revert if it failed. The first native build of the tests takes ~7 min.
  CI alone builds the optimised web version and Windows, and publishes.
- Rust is in `~/.cargo` (rustup). Keep `target/` for incremental builds; close browsers and servers.
- The repo is public (user decision 2026-12-28), so standard Actions runners are free. Still use caching
  and avoid needless runs (docs/scripts changes do not trigger CI). Windows is cross-compiled on Linux
  (x86_64-pc-windows-gnu). Nothing secret belongs in the repo.

## Architecture
- `crates/bricks_world`: blocks, chunks, generation, meshing. **No Bevy dependency** – testable alone,
  Bevy replaceable later. One mesh per chunk, never one entity per block.
- `crates/bricks_game`: Bevy 0.20 shell (window, input, camera, light, UI, later sound).
- Web uses WebGPU (Bevy feature `webgpu`); browsers without it get a message. Accepted by the user.
- wasm is single-threaded: generation/meshing is spread over frames (time budget per frame).
  A web worker running `bricks_world` is a later option.
- Performance target is the PC; the phone must be playable for testing (simple touch controls).
- FPS counter always visible: real speed is only measurable on the user's devices.

## Player and controls (user decisions 2026-12-28)
- 1 block = 1 m. Jump apex exactly 1.5 m (v = √(2·g·h), gravity integrated exactly), so 1.5-block
  steps become jumpable later. Physics lives in `bricks_world::physics` with tests.
- Walk mode (collision, gravity) and fly mode (free, no collision), switchable.
- PC: WASD, mouse look (click captures the mouse), Space jump/up, Shift always faster, Ctrl down (user wish 2027-01-01; the page asks before Ctrl+W closes it). Flying only with `/fly` (user wish 2026-12-31).
- Gamepad (user wish 2027-01-01, `pad.rs`): sticks fill `Controls`, triggers are the mouse buttons, most buttons press the keys of the keyboard, so a new key
  only needs a line there. In menus a pointer: stick, or the cross from button to button (`UiHits::next`, needs a `Name`). Help for 30 s once one is found.
  While paused the game wakes 20 times a second if a gamepad is there. Linux has no driver in the build (no libudev): tests send the messages themselves.
- Boat (`boat.rs` in both crates): one boat, created with `/spawn boat`, boarded within 5 m with B / "Boot" and from everywhere by whoever
  swims at the surface: it comes there, wherever it was (user wish 2026-12-31); rows
  10 m/s, current runs south; first-person, look stays free. In the boat on natural water Y / X (keys Z / X on US keyboards) or
  "Welt -/+" change the parallel world at the same position, unless something solid was built there. Carry limits
  are not built yet. Fog closes and opens while the new world loads (`sky.rs`, `sight`).
- Swimming: floats by itself, Ctrl / Down dives, jump against a bank climbs out.
- Building (`hotbar.rs`, `mining.rs`): the bar is the first row of the bag; PC right click, 1-9 or wheel;
  phone short tap (< 0.25 s, still), tap a slot. Never inside the player's own body.
- Menus (bag, log book, letters, options) stop the game clock, and a tap beside them closes them (user wish 2026-12-29).
- Player menu (`inventory.rs`): E (also I, Tab), button "Tasche" or using a workbench; skills, bag, crafting side by side.
  Items, recipes and the bag live in `bricks_world::items`; mined blocks go into the bag, a full bag stops mining.
  Things move by tapping both places or by pulling (`inventory.rs`, `Pull`), in the bag, its bar and the chest.
- Bags (user decision 2027-01-01): every world keeps what the player carried there (`Bag::away`, swapped in `change_worlds` however the player leaves), also after
  dying: home gives back its own bag. Only the chest in the boat (`bricks_world::chest`, 3 slots of 20, shown with the bag while in the boat) brings things along: what
  once grew. The rest feels wrong to the player (`chest::refusal(item, linings)`), without exceptions for quests. New quests across worlds: check what the chest
  takes, and name Knut in the log book while the lining is missing (as `Goal::Lamp`, `Vaults` and `Sign` do).
- Knut Ballast (`bricks_world::knut`, game side `knut.rs`, chapter "Knuts Schmuggeltruhe", user 2027-01-01) lines the chest, never the boat: five `LININGS`, bits in
  `Story::linings`, seen on the chest (`shapes::boat_chest`). Above (`Who::Smuggler`, `Site::Keel`, once the player has travelled): cherry wood (stone and crystals), quartz
  glass (coal, copper, iron), iron with crystals (silver, diamond, star ore). In world -1 (`Who::Pirate`, `Site::Hoard`, same place): roots (loot), stone hearts (tools).
  Both ships lie on a bank (`knut::place`, not searched like the other sites). Their shape is shared with the models (`section`, `HEAP`, `PLANK`): who changes it makes
  the models again. `World::boxes_near` has boxes of parts and ships. `/set knut 0..3`, `/set pirat 0..2`.
- Cherry wood (`Block::CherryWood`) is the wood of the cherry groves and counts as wood for crafting (`Inventory::stock`).
- Needs (`bricks_world::needs`, game side `needs.rs`): food (empty after 1.5 days; below 30 no healing and breath
  comes back at half speed, below 10 slow and weak too, never deadly) and unease.
  Bed: from 19:00, skips to 6:30.
  Berries: right click / tap on a bush; picked bushes bear again every morning (`World::regrow`). What grows where:
  `Biome::growth`; around the start of world 0 there are always many bushes.
- Unease (user decision 2027-01-01, `Surroundings::strain`): grows in the dark (night, caves) and cold; at home and above light or company within 8 m (residents,
  tame animals) calms down, only a cold night wants a roof, too. Below it always grows, faster from world to world, also near creatures: light and company
  only slow it, a lit roof holds it, sky trees and a bed calm down. Effects never harm (`dread.rs`): from 40 heartbeat, whispers, dark edge; from 70 breath comes back
  at half speed (`Effect::Uneasy`); from 90 shades at the edge of the view that are not there (`Phantom`) and go when looked at. The thing in the hand trembles
  from 10 on (`hand::tremble`), and a third of the unease is the chance that a blow or a stroke of digging misses (`Needs::misses`; if tools ever wear out, misses
  shall wear them, too). A beaten creature takes 20 away. `/set unease 0..100`.
- What weakens the player is an `Effect` (symbol above the bars, explains itself for 9 s and on a tap); effects of fights shall be added there.
- Food (user decision 2027-01-01): vegetarian in the worlds >= 0, animals cannot be killed. Food grows only there and in
  peaceful land below (`World::can_grow`). Apple trees are rare (`Biome::apples`). Grain and carrots come with Korbin's quest line, wild only in one place
  each (`Site::Grain` in world 1, `Site::Carrots` in world 3).
  They grow on `Block::Field` only, made and undone with the rake (`World::rake`; Korbin gives it and teaches the recipe). A tap picks (`Block::harvest`), `Block::next_morning` lets it grow again; a sapling (from
  apple leaves) becomes a tree overnight. Bread: 3 grain in the oven (`Block::Oven`, `Recipe::at`),
  whose plan Bolko draws once Korbin wants bread (user decision 2027-01-01).
- Korbin Moos (`bricks_world::korbin`, game side `korbin.rs`, chapter "Lass es wachsen"): a hermit in a house of his own in a forest of home (`Site::Den`; up to
  5 km away is fine, user 2027-01-01), never moves in. Signs at apple trees lead there (`Story::signs`). His door opens for a new apple tree (`Deed::Grown`), then he wants
  grain, a carrot (three hares lead to them: `Animal::leads`), an oven, bread, and comes to the party. `/set korbin 0..7`.
- His mirror image (`Who::Hunter`, `bricks_world::hunt`, model `korbin_dark`, chapter "Ein ordentliches Stück Fleisch", user 2027-01-01) lives at the same place in
  world -1 (`Site::Burrow`), which is never explained; a note hangs there until Bolko's mirror image can be found, who draws the grill (`Block::Grill`). `/set hunt 0..7`.
- Hunting (user decision 2027-01-01): only below home, only with the knife in the bag, only `Species::game`: lean hare (-1), stag (-2), boar (from -3, paws the ground, then
  charges straight: step aside). They stay rare (`animals::group`), never in the land of sky trees. A blow they do not see coming counts three times. Sneaking: C or Ctrl, on
  the phone and gamepad the stick pushed a little. Roasts and dried meat make strong for a while (`Effect::Strong`: harder blows, faster breath); raw meat is not eaten.
- Stamina (user decision 2026-12-31, `bricks_world::stamina`): green bar. Running (Shift, on the phone the stick pulled far out of its ring) costs, walking
  gives a little back, standing more; blows cost too. Practice lowers the cost: skill "Rennen" and "Kampf". Out of breath: no running until 30, weak blows.
- Skills grow by use (user decision, like the old Elder Scrolls games): `bricks_world::skills`, one per tool
  type plus running, swimming, rowing. Right tool and level make breaking faster (`Block::hand_seconds`, `tool`).
- Phone: landscape, overlay controller: floating stick in the lower left quarter of the screen (user wish 2027-01-01: the rest is for digging), drag right half to look, buttons
  right (jump/up, down, boat). Fullscreen button locks landscape where supported.

## Buildings of board parts
- User decision 2026-12-29: ready-made parts that snap together, freely combinable; pulling up a whole house is an
  optional extra. Blocks stay beside it. Several storeys and inner stairs. Parts need no support.
- `bricks_world::parts`: grid of 2 x 2 m cells, storeys of 3 m; the first part decides where the grid lies. Slots (cell +
  layer), snapping (`spot`), pulling (`plan`), costs, collision boxes, roofs, gables. Saved as `part` lines.
- `building.rs`: item "Bauhammer" (1 plank, 2 sticks, recipe from Bolko) shows the row of parts; mouse wheel or tap chooses, a click
  builds one, holding and pulling builds many, as far as the boards last. Taking away gives all boards back.
  On the phone in two steps (user wish 2027-01-01): tap or pull puts up the plan (`Building::plan`), which stands while the player looks and walks around
  and changes part, colour or turn; the tick builds (or takes away), the cross discards. With the mouse letting go builds, as before.
  Posts, beams, gables and roof edges follow from the neighbours. Doors open without the hammer.
- Prices were doubled by the user (2026-12-29). Two switches at the end of the row, reached with the wheel too: set (R: straight,
  round, finished buildings, `CHOICES`), wood / white with blue roofs (C, `Part::paint`). Q or "Drehen" turns stairs and finished buildings by quarters (`Look::turn`). Models are in `boards.rs`.
- Third colour "Eisen" (user decision 2026-12-31, from pictures; `PAINTS`): dark riveted plates, rust, gears, pipes; same price, windows as open
  as in wood, no lights in them. Explained by Bolko's mirror image once his wish is granted (`Story::has_ironwork`). A second gloomy style, bog
  and bones, was liked and is kept for later: local branch `entwurf-duester` (style 3 there), never to be merged as it is.
- Round parts (`round.rs`): quarters around a grid corner, a tower is 4 m across; winding stairs, pointed roofs,
  battlements, slim corner turrets. "Turm aufziehen": the higher the player looks while pulling, the higher the tower.
- Finished buildings (`plans.rs`, user wish 2026-12-29: more variants): porch, roof terrace, two storeys, lookout, small castle.
  Drawn with the front to +z, turned to the viewer, grow with pulling. A test proves that each is a valid home from every side.
- Showcase (`showcase.rs`, world 5000, `/bauten`): finished buildings from a hut to a castle, for looking, pictures
  (`--query 'world=5000&view=player&fly&cam=...'`) and tests. Never saved, built again on every visit. New kinds of
  parts must be shown there (a test checks it).
- Slim corner turrets are open to the room and cut the walls there (`Parts::turret_open`, `cuts`; user wish), closed when
  they stand free. What a part blocks between its neighbours: `Parts::shape`, not `boxes`. No windows behind stairs.
- User wish: no gaps between boards and no flicker. Behind all boards lies a closed layer (`slab`, `lining`), and tops never
  share a height; the ray test in `boards.rs` checks both, a test in `showcase.rs` walks up to the highest tower.
- Homes (`rooms.rs`, `World::home`): any closed room counts, of blocks, rock (caves), board parts or a mixture (user decision
  2026-12-29). The search fills cubic metres; blocks and parts stop it, doors and stairs connect rooms. Livable: way out
  through a door part (2 m wide free on both sides) or a framed doorway of 1 x 2 blocks at floor level (`is_doorway`, user
  wish 2026-12-30), 12 m². A hole of one block with a frame is a window, not a missing
  wall (user wish 2026-12-29); a bed per resident, a light. The hammer shows what is missing
  (`Building::home`). Examples in the showcase: stone house, stones with boards above, cave.
- `Body::step_among` collides with parts and walks up steps of 0.4 m; anything else that asks for "solid" sees blocks only.
- Pictures: `capture.cjs shot --save <file>` starts from a saved game, `--do 'pull x y x y'` keeps the finger down.

## Blocks, world data, saving
- Endless world, water surface at y = 0 everywhere. y from -64 (bedrock) to 159 (build limit), slate below
  ~-36, stone with granite and gravel pockets, 3-5 soil. Mining: aim (PC crosshair / touch hold still),
  reach 5 m, break time per block type (`Block::hand_seconds`), bedrock unbreakable. Block numbers are
  saved: only append to the enum.
- `river.rs`: river net from the seed alone (same in all parallel worlds): jittered diamond lattice, land
  ~960 m across (user: about 5x the first world), some cells are lakes. `generate.rs`: land from seed + world
  number; world 0 is home; worlds above have the same mild biomes, lower ones get colder; Ice only far below. No ash land (user
  decision 2026-12-30): more biomes with own animals shall come above, and the higher, the better the resources (ores, diamonds).
  `cargo run --release -p bricks_world --example map -- 1234 0 8 > map.ppm` draws a map.
- Biomes (user wish 2026-12-30): one per land between rivers (`Rivers::plot`, climate of its middle), so a biome ends only at a river, in all
  worlds; mountains fill their land too. The land around the start of world 0 is always `Biome::Lowland`: flat, many trees and bushes.
  `Generator::start` decides where letters, house and ferryman are: keep [0, 0] for seed 731.
- Grass spreads over bare earth beside it (user wish 2027-01-02, `World::spread_grass`): one block at a time, about a minute each, only by day, one step up or down, under open sky or leaves,
  not under roofs; only earth the player placed or uncovered. Not `GloomGrass`, and fields stay fields.
- `store.rs`: only chunks that can show a surface are built; rock below is built when dug next to
  (`World::ensure`). `World::dig` lets water flow into holes below y = 0. `World.edits` holds all changes.
- Lands only above home (user wish 2026-12-30, look and animals approved from pictures): `HIGH_LANDS` with the first world of each: cherry grove (+2),
  lavender hills (+3), giant forest (+4), crystal land (+5), blue lagoon (+6); about half of the land there that is no mountain. `Biome::cover`: small
  plants and crystals on the ground. Pools of the lagoon are natural water without a passage; `world.rs` makes them turquoise. A fairy land with castles, fairies and
  unicorns is an idea for later, not to be built yet. `flutter.rs`: butterflies, fireflies and petals, only drawn, near the player.
- Ores (user decision 2026-12-30): `generate::ORES`, small veins in the rock: coal and copper from home on, iron from +2, silver and single diamonds
  from +4, star ore from +6. Each gets more from world to world (up to `RICHEST`) and is a little more frequent deep down. Worlds below have the same as home.
  Tools of copper, iron, silver, diamond and star: workbench, ore, one coal, sticks. Such recipes are only listed while the ore is in the bag (`Recipe::is_listed`).
- Felled trees (user wish 2026-12-29): once the last block of a trunk is gone (a giant: once its trunk is cut through at one height), the crown comes down over 30 s (`World::loose_leaves`,
  `leaves.rs`). Known from the generator, nothing extra is saved: after loading or a change of worlds the rest goes on falling.
  Leaves that a neighbour tree holds or the player placed stay. A falling block is no change of the world (`World::shed`) until the crown is down: `World::changes`
  makes homes, the fireside and the save look again.
- `world.rs`: columns load around the player (8 ms per frame), dropped 2 chunks beyond the view distance.
- RAM: 1 byte per block; chunks of one block type are `Chunk::Uniform`. View 8 chunks: ~400 chunks, ~13 MB.
- `mesh.rs` merges equal neighbouring faces into rectangles (38 % fewer). They reach 1 mm over their edges, or bright
  pixel cracks appear where they meet smaller ones.
- Saving (`bricks_world::save` format, `save.rs` in the game): seed, world number, player, time and changed
  blocks only (4 characters each), as text lines; new keys can be added freely. Saved 1 s after a block
  change, otherwise every 10 s; localStorage, Windows: text files in `%APPDATA%\Ironstrike Bricks` (older saves next to
  the exe are still found). Test mode only saves with `save`. Old saves may be lost for now (user decision 2026-12-28), so the
  generator can change freely.

- Several named worlds (user wish 2026-12-29): pause screen, "Meine Welten" (`worlds.rs`). Each has a slot: `welt`, `welt-N`
  with `seed=N`, new ones `welt-n1`, `welt-n2` ...; `aktuell` holds the slot played last. Changing worlds saves, then starts the
  page or program again. Names are typed in the browser's own prompt on the web (keyboard on phones). Worlds cannot be
  deleted in the game yet.
- Default seed 731 (`save::HOME_SEED`): flat, green, wooded start (user wish), found with
  `cargo run --release -p bricks_world --example seeds -- 20000`. Tests keep seed 1234.

## Residents
- `bricks_world::residents` (who comes, wishes, trades, texts; tested there), game side `residents.rs`: Marla moves into any
  livable home, Bolko needs a workbench in it, Nimm at least 4 lights. One resident per bed; without the bed they move out.
  They stroll in their own room only. Tap / right click (not with the hammer) opens the talk: wish, then trade; Nimm brings
  presents. Saved as `resident` lines. Every resident has a purpose: story, trade or both (user decision 2026-12-29).
- Marla's quest line "Was das Meer mir schuldet" (`bricks_world::wreck`, game side `wreck.rs`): she asks once she lives in a home and is happy. The player builds
  a board of 4 x 2 blocks (`Block::Board`, all eight come and go together) in a home of 30 m². `FINDS`: eight pieces on the banks of worlds 0 to +7, one after the
  other, picked up by walking there; Marla hangs them up when talked to. Never items, so nobody loses one (`Story::wreck`). The fourth gives a bell to ring, the fifth
  the compass on the screen (points to the start), the sixth the lens for the lantern. `/set marla 0..8`.
- Its dark twin "Was ich dem Meer schulde" (`wreck::DEEP`, `Story::deep`) belongs to Marla's mirror image (`Who::Mirror`, user decision 2026-12-31): a second Marla with one
  leg and crutches, for whom the shipwreck ended worse. She lives below home only, Marla above only. Once Nimm lives below and Marla's board hangs (`Story::has_mirror`) she
  moves into a home of 30 m² with a torch at the entrance under a sky tree (`Goal::Descent`) and asks for a dark board. Clock (-1), anchor (-2), Berta's shadow (-3), snuffer
  (-4, only after the log book of +5), each in a part of the hull on the bank, two shades there at night. The clock ticks when enemies are near, the anchor (button, H) pulls
  home from below once a day, the shadow keeps enemies 80 m from her bed. `/set deep 0..4`. Missing: the flame in world -5 with the end (`docs/story.md`).
- Mirror images and those above know nothing of each other: simply a parallel reality, no text and no quest between them (user decision 2026-12-31).
  Everyone has one but Nimm, the siblings, Fiete and Trude. Bolko's (`Who::Iron`, model `bolko_dark`, `bricks_world::iron`, game side `iron.rs`) stands still on a bank of
  world -1 once Nimm lives below and Bolko is known; the key from his workshop near by (`Story::key`, never an item) winds him up (then he is in `Story::met`), and he moves into
  a home with a workbench under a sky tree. Trades tools for loot of enemies. Bolko and Marla live above only; old saves send them home. `/set bolko 0..3`.
- Every quest text must stand alone (user, 2026-12-30): name the thing ("Mit der Linse", never "Damit") and now and then what it is about (Marla's
  ship); hours of play or weeks may lie between two quests. The log book says the same in one sentence and what is missing next.
- Marla is funny; exactly one main chapter will depend on her (not built), the rest are side quests. Most main chapters are
  found as complete messages, no collecting of fragments (user decision 2026-12-29). Drafts: `docs/story.md`.
- Style of all figures (user decision 2026-12-29, chosen from four proposals): like an animated film, child-friendly, positive,
  detailed: slender, big expressive head, bright clothes. Residents and ferryman are in `examples/creatures/people.rs`; build
  new ones from its `head`, `eyes`, `coat`, `arm`, `boot`. Faces are drawn into the vertex colours, so the head is a part
  with a finer grid; patterns finer than about 1 cm on the body smear. A little light of their own (`friendly`) keeps
  them clear in torch light. New styles: show pictures first, then build.

- Travellers (user wish 2026-12-30), second line of the main story: from dusk to dawn one who needs a home sits at the fire (`guests.rs`;
  who comes: `residents::guest`), with smoke and one short line per evening. Only who told there what he needs moves in, by day
  (`Story::met`). Once all have a home they celebrate every seventh evening (`residents::party`).
- First arrivals (`arrivals.rs`, ways in `bricks_world::arrival`, shown once: `Story::arrived`): Marla on a plank, Bolko with his luggage (stays
  with him), Nimm's eyes in the dark until there are two torches or 12 calm seconds. `/guest marla|bolko|nimm|party` starts them at once.
- The place is any campfire with benches and free ground in the home world (`bricks_world::beach`, `World::fireside`), at first the
  camp at the start. It may be taken apart; then the quest `Goal::Fireside` names what is missing. Fires and benches are blocks.

## Worlds below home
- Negative worlds: gloomy light (`sky.rs`), biomes Gloomwood and Mire, creatures (`bricks_world::creatures`, game side
  `beasts.rs`): toad in the mire, root crawler in the woods, skull crab near water, shade at night and afraid of fire
  light, golem from world -2. From world -3 stronger versions full of light (`STRONG_WORLD`). Worlds >= 0 stay peaceful.
- In world -1 all of them come only at night and are gone in the morning (user decision 2026-12-29, `creatures::awake`).
- Calm for working (user wish 2026-12-29): `Habitat` settles every 24 m square once a day, never within 25 m of the
  player (all notice the player only within 7-11 m); where one was beaten it stays quiet for a day.
- Sky trees (user wish 2026-12-30, `bricks_world::peace`, drawn by `skytree.rs`): below home they make the land peaceful: green, own flowers,
  clear sky (blended by `Peace::depth`), no creatures, and only there residents move in. A tree reaches 30 m, a grove (trees within 20 m) 30 m times the
  root of their number, up to 25. The tree is one block (`Block::SkyTree`), there at once; crown and trunk are only drawn, `Blocks::solid` knows the trunk.
  Made of loot of world -1 (`Creature::drops`: shard, root, pearl) and an emberflower; nothing of it can be bought. Taking it away gives it back.
  Nothing but the tree is saved: `World::insert` repaints natural land, changed columns wait in `World::stale` and are built again from the tree outwards.
  Quest `Goal::Sky` from Nimm, done once Nimm lives below (`residents::returns`). What asks for the biome of a place for its mood uses `World::land`.
- Old buildings (user wish 2026-12-30, `bricks_world::ruins`): in world -1 a fortress (snow), a tomb (desert) and a temple (mire) keep one seal each, the
  three open the gate (mountains). They follow from the seed (`Site::place`; without the right land somewhere else) and are laid over the land in
  `World::insert`, nothing is saved but what the player changes. Seals are bits in `Story::seals`, never items, so nobody loses one; the gate keeps them as blocks.
  Dressed stones, never blocks mixed at random (user wish: nothing speckled), but not dull either: masonry of different stone sizes, and a second
  stone (`Darkstone`, `Redstone`) in order at plinths, corners, bands and frames (`trimmed`). `Nightstone` and `Runestone` are broken only
  by the star hammer from world -3 (user wish). Tests walk and dive to every seal, and to the flame only through the door.
  Guards stand at posts (`creatures::Home::Post`), by day too, once a day; nobody else is settled there. Pillars there carry no fires: lights cost too much.
- Nimm's siblings Lumm, Fenn and Ilk (names approved) are told of from the blue light on and are found one by one in ever deeper worlds. Looks chosen by the user
  (`people.rs`, `sibling`): scout with a crystal lamp, painter, furs. Built: Lumm in the mine of world -2 (`Site::Mine`, game side `lumm.rs`): knocks behind the
  rubble, follows the steps of the player only where a fire is within 9 m (`Story::led`, not saved: begins again in the mine), waits at the fire outside, moves in
  below home under a sky tree. Trades dressed stones. Then Lumm's lamp (3 `StoneHeart` of golems, `Goal::Lamp`) opens world -3, where Fenn hides in the painted
  cave (`Site::Cave`, user decision 2026-12-30): pictures (`Picture`, drawn as glowing strokes in `paint.rs`) in front of landmarks show the next one
  (`Story::trail`, not saved), of five painted doors only the one with four hands opens (`World::open_door`), three faded pictures are painted again with
  glowcaps (`Story::painted`, saved; one whose wall is gone does not count). Fenn follows without light. The hammer in the star there points to the star hammer:
  Fenn at home tells of it (`Goal::Hammer`), it sticks in a fallen star (`Site::Crater`, world -3; who has none finds one there again) and alone breaks `Nightstone` and
  `Runestone` (`Block::seconds_with`, not the star tools from above). The three closed `vault`s of world -1 hold silver, diamond and star ore (`Goal::Vaults`, `INSCRIPTIONS`).
  Then Fenn's sign (1 star ore, `Goal::Sign`; who has none left gets a piece from the fallen star) opens world -4, where Ilk sings in the ice (`Site::Hall`, user
  decision 2026-12-30). `bricks_world::song`, game side `ilk.rs`: humming over the whole land, louder and from the right side towards the hall, notes in the air for
  those without sound; five crystals (only drawn, never blocks, so nobody can break them) to be played after Ilk in three rounds, then the wall breaks (`Goal::Song`).
 
  Signs on boulders (`Ruin::signs`) lead there; rails and wagon are only drawn (`Decor`).
- Models: distance functions in `crates/bricks_world/examples/creatures` (no slimes and nothing low-poly: user wish), made with
  `cargo run --release -p bricks_world --example creatures [-- name]` into `crates/bricks_game/creatures/*.bin`
  (18,000 triangles each, with bones; about 2 MB of the download together). Skin and hit flash: `beasts.wesl`.
- Every surface has a kind (`.of(SKIN)`, CLOTH, HAIR, WOOD, else HIDE) with its own fine pattern in `beasts.wesl`. Bumps there need
  exact slopes (`waves`), never `dpdx` of a computed height: that gives 2x2 pixel blocks. Faces need a part with a finer grid.
- `hooded.bin` and `river_spirit.bin` guard the old buildings (`Kind::Hooded`, `Kind::Spirit`; three bones, the hooded one has its arms as a fourth). Their forms are in
  `examples/creatures/ferrymen.rs`.
- Fighting is in `mining.rs` (`strike`): a creature in reach comes before blocks. Every swing is heard, also a miss, and lands
  0.13 s later; hits flash, throw splinters and show a cross; the crosshair is red when one is in reach. Sword recipes, skill "Kampf".
- Attacks (user decision 2026-12-31, chosen from videos): `bricks_world::combat` has the moves with their times (`Script`), shots and groups,
  `Creature::step` plays them: golem slams (jump over the wave) and hurls boulders, crawler leaps, crab guards and snaps twice, shade comes out of
  the mist behind the player, toad spits mud (puddles slow down), hooded guard casts three lights. Every attack is seen and heard coming and leaves a gap. At most
  two attack at once, the others circle. A hit throws off balance only every 2 s, the golem never. In world -1 one alone must stay easy, a group
  is trouble (a test checks it); below they get faster (`pace`) and come in groups more often (`pack`).
  Game side: `beasts/moves.rs` (curves of the bodies, also how the beaten break down: `Falling`), `beasts/shots.rs` (what flies, puddles, trembling camera).
- Parry (user decision 2026-12-31, `bricks_world::guard`, game side `guard.rs`): right mouse button with a weapon, own button on the phone. Keeps off a part,
  how much depends on the thing (`Cover`), costs stamina, slow steps meanwhile. Raised at most 0.3 s before the hit (`MOMENT`): all of it, and the attacker
  is thrown back and helpless for 1.6 s (`Creature::stun`). A sword only weakens shots; shields (wood from letter 2, then from each ore) stop them and send the lights of the
  guard back. The best shield of the bar hangs on the left arm by itself. With a sword every third blow of a row is heavy and also moves a golem.
- Hands of the player (user wish 2027-01-01, from pictures; `arms.rs`, models `hand_grip_*` from `examples/creatures/hands.rs`): closed blue-black gloves, no skin is ever
  seen (brown leather looked like skin), around every tool and the shield. The wrist stays in line with the forearm (`MOST_BEND`), also in blows; the elbow gives way. Blocks,
  food and torches are not shown in the hand yet. Spells in the left, right or both hands are an idea for later, drafted (fire, frost, lightning over an open hand) in the local
  branch `entwurf-haende`, never to be merged as it is: where they come from and what they cost is open.
- Step aside (`bricks_world::dodge`): twice the same direction (A A, D D, S S, or the stick) within 0.4 s, 2.5 m, costs stamina; only with a creature
  within 12 m, so that nobody falls off a roof while building.
  Whoever hurts the player adds to `Harm`, `suffer` applies it. Creatures do not hunt flyers: for pictures use `--do 'fly;spawn golem'`.
  At 0 life the player wakes at the start in world 0 with the bag of that world (user decision). Creatures ignore flyers.
- Access is open for now via `/world -1` and the boat; `/spawn toad|crawler|crab|shade|golem|hooded|spirit` for testing (strong ones in world -3 and below).
- Story texts and voice scripts: `docs/story.md` (draft); the TextToSpeech session makes the recordings.

## Animals
- User wish 2026-12-29: friendly, cute animals in all worlds, mostly >= 0 (few below). Twenty kinds, behaviour in
  `bricks_world::animals` (`group`: who lives where), game side `critters.rs`; nobody can hit them (but see Hunting), monsters ignore them.
- They graze and stroll about their place, look at the player from 7 m, and shy ones run: the faster the player, the
  sooner (never from someone who stands still); a herd runs together. Hedgehog and penguin trust everyone. Water is ground
  for `Species::swims`, the others never enter it. At most 14 at once, settled with the same `Habitat` as the creatures.
- Models: `examples/creatures/animals.rs` (surface kind FUR), all with the same twelve bones, so `joints_of` moves them all;
  each also has a coarse form (`*_far.bin`, a ninth of the triangles) from 12 m, large ones from 20 m (`COARSE`).
  `/spawn stag|doe|fawn|reindeer|hare|snow_hare|fox|fennec|hedgehog|squirrel|duck|penguin|
  red_panda|peacock|sheep|bear|owl|ibex|turtle|flamingo` (the last eight for the lands above, `examples/creatures/highland.rs`).

- Trust (user wish 2026-12-29): berries in the hand draw animals from 10 m, unless the player runs. Tap / right click feeds one
  (`mining::feed`): it is tame from then on, never runs again and comes along for 2 minutes. Not saved, and forgotten when
  it is left behind. Voices: `Species::voice`, computed like all sounds, called every 12-42 s, on fright and when fed.

## Story
- `bricks_world::story`: letters in bottles (texts are read from `docs/story.md`), each teaches recipes and sets a task
  (`Deed`); recipes in no letter are known from the start. The writer's half-ruined house stands south of the start; it is
  put into the edits of a new game (`World::furnish`), without a door but with a doorway (user wish 2026-12-30): with its roof repaired it is a valid home.
  The first home may just as well be built of blocks anywhere; no hammer is needed for it. `quests.rs`: bottle, letter, log book (J, book button). The writer is
  Fiete Kiesel (user decision). A bottle that is reached opens before the eyes first (`bottle.rs`, 3.6 s, user wish 2026-12-31: a test player did
  not understand where the letter came from), then the page comes by itself.
- Quests are offers (open world), at most one is active (`Story::active`). New ones of the main story become active at once (user
  decision 2026-12-30, `Quest::leads`), and when one is done the next open one follows; the player can switch or stop that in the log book.
  Side quests only give a short line and a dot on the button. `Story::quests` lists open and done ones. Quests besides the story go into `story::SIDES` (append
  only, never needed to go on, optional reward and recipes; without a text they are not listed). First one: the first talk with Bolko gives the hammer and its
  recipe (user decision 2026-12-29); old saves know it already: those with a hammer in the bag or without any part. The book is drawn in `style.wesl` (`book`).
- Narrator (user wish 2026-12-30, `narrator.rs`, `story::NARRATIONS`, texts `erzaehler_*`): a few words once per event, never while others
  speak. The first comes after 30 s; only then the first bottle floats and the first quest starts (`/set story 0` skips it, for tests).
- No dead ends (user wish 2026-12-30): whatever the player takes apart must be replaceable: build it again, collect it again, or the quest opens
  again (`Story::moved` is who has a home now). Places of quests count by position, whatever stands there. Unbreakable blocks only as a
  last resort, none so far. Check this for every new quest. A boat more than 40 m away can be replaced by a new one.
- `guide.rs` shows the way to the active quest without disturbing (user wish): mark with the distance, pillar of light at the place, a swarm of lights that
  flies ahead every 8 s, but not while the player already walks there. Option "Wegweiser" turns it down. "Zurück zum Start" is always first in
  the log book (`Goal::Start`, user wish 2026-12-31), works from every world, and gives way to the quest before once the player is there.
- Ferryman (`ferryman.rs`, `story::TALKS`): from dusk to dawn, near the place of the house, in every world but the
  showcase, once the player has rowed after letter 5; the quest leads to him at home. Friendly and colourful with warm
  light in worlds >= 0, gloomy with glowing eyes and cold light below (user decision 2026-12-29). The one below is a
  mirror image with five lines of his own (`story::DEEP_TALKS`, approved 2026-12-31), over and over, that change nothing in the story. Rises from the water, at dawn drives off along the river, away from the player, and fades (user wish 2026-12-31); greets within 9 m, each tap / right click gives the next line (panel + voice).
- Progress is saved by the names of letters and talks (`Save`, lines `letters`, `done`, `heard`), so new chapters can be
  inserted in `LETTERS` / `TALKS` before existing ones, which the user plans (2026-12-29); in memory they are bits and numbers.
  Letters come from a `Source`: bottle, ferryman (when paid) or camp. A `Quest` has the number of the world its place is in.
- Debt: after his seven talks the ferryman wants three emberflowers (`Story::listen`, `DEBT`; they grow only in worlds 2 and 3), then hands
  over letter 7. It leads to Fiete's camp in world 4 (`camp.rs` in both crates, model `shapes::camp`), where letter 8 lies.
  The river has no end, there are endlessly many worlds (user, 2026-12-30). The finale is decided, see `docs/story.md`. Shown texts are approved by the user first.
- River lantern (user decision 2026-12-30): the light of the boat opens the worlds (`Story::reach`, `crosses`; follows from talks and
  sides, nothing extra saved): calm flame from the ferryman (`faehrmann_licht`): +1; clear glass from Bolko for 6 logs of the silver beech (`Block::SilverWood`, banks
  of world 1 only, user wish 2027-01-01; quartz lies there, too, and is kept for the chest): +2, +3; ember flame once the debt is paid: +4; the lens of Marla's ship: up to +7, the end for now; blue light from Nimm, living in a home: -1; dark flame behind the gate: -2 (each deeper world gets its own quest). Homewards always
  works, too far closes the fog (`Ship::lost`). `/world` ignores it. Its colour shows the stage (`boat.rs`), roman
  numerals in the glass the world (nothing at home, red below) and smaller how far it gets (`bricks_world::boat::engraving`; ∞ = no end). Look chosen by the
  user from six (2026-12-30): letters with serifs, forged (ridge and dents, `shapes::numerals`), a bar between world and reach.
- `/set story 6` gives all recipes for testing, 7 the way to the camp. Voices: `voice.rs`, `Voice::say(<id>)` plays `assets/voice/<id>.ogg`
  (made by the TextToSpeech session; loudness: option "Stimmen", apart from "Klang", user wish 2027-01-02); letters are read aloud while open, `/voice <id>` for all.
  Residents: `bricks_world::spoken` finds the recording by the words, so whoever changes a line needs a new recording. Texts
  without a recording stay silent (`spoken::is_missing`). The exe takes every file in the folder (`build.rs`).

## Lighting
- Day/night (`sky.rs`, 10 min per day, T fast-forwards, `time=` sets the start hour): one
  shadow-casting directional light is sun or moon; sky, fog and ambient follow the sun height
  (warm and long shadows at dawn and dusk). HDR + bloom. Campfires (`fire.rs`, `Block::Campfire`): flickering
  shadow-casting point lights.

## Graphics options
- `gfx.rs`, menu button or G: resolution, shadows, anti-aliasing, bloom, view distance, textures. Level 0 of every row is the
  best, the default, and never reduced for weak devices (user decision 2026-12-28). Test mode ignores the
  saved choice, so screenshots and videos always show full graphics; `gfx=221120` overrides, `menu` opens it.
- Overlay look (user wish 2026-12-28: modern, cool): everything uses `style.rs` (fonts, colours, `panel`, `pill`,
  `corner` buttons). Symbols, touch controls, parchment and wax seal are drawn by `style.wesl` (`Icon`); no text on
  touch buttons. Alpha blends in linear space: light fields need tiny alphas. Fonts in `crates/bricks_game/fonts` (OFL):
  Chakra Petch replaces Bevy's default (umlauts work), Caveat for letters.
- Row "Modelle": oven and Korbin's house in all detail when close (`Prop`). The PC program starts with "fein", the browser with "einfach" (user decision 2027-01-01).
- The choice is kept in localStorage (web) or `gfx.txt` with the saves (Windows).

## Performance (user wish 2026-12-29: much weaker devices, without giving up any quality)
- Reasons, numbers, what did not help and open ends: `docs/performance.md`. Read it before larger work on graphics.
- Pixel 7 with all effects at 75 % resolution: ~30 FPS near the castle, 16 in front of it with a fire in view (user,
  2026-12-29; content with it). New features must not lose this again: run `bench` before and after anything that adds
  models, lights or passes.
- Never remove `__wasm_call_ctors` from `main`: without it the published web build is several times slower (2027-01-01, reasons in `docs/performance.md`). The local build does not show it.
- Lights with shadows are the most expensive thing to add, then many copies of a finely built model. Count before optimising.
- `capture.cjs bench <web> --query ...` counts draws and corners per render pass and the processor time per frame. The
  counts are exact; the software renderer's time only shows the direction. Compare old and new pictures after every change.
- Before / after (seed 731, start, day): 9.96 -> 1.39 million corners, 882 -> 320 draws; at night by the fires 11.3 -> 1.64.
- `shadows.rs`: shadow maps stay valid for some frames and are drawn in turns; maps of the sun surround the camera, so
  turning the head costs nothing. A light that casts shadows may only move when `Turns::is_due`. The ground casts its shadow with a
  merged mesh on a layer of its own (`ONLY_SHADOW`), so lights with shadows need `casts_all()`.
- `passes.rs`: solid and transparent things in one render pass, samples are discarded (memory traffic on phones), near
  things first. It replaces two systems of the engine and panics at the start if a new Bevy version renames them.
- `surface.wesl` has its own light loop: shadow maps are only read where light arrives.
- Never touch a material or mesh asset every frame: the engine prepares everything that uses it again. Shaders take the
  time from `globals.time` (in test mode the simulated time).
- Every model in a block needs a simpler form for the distance (`Shape::at_level`, `MODEL_DISTANCES`): bushes were half of
  all corners, a bed has 15,000. Buildings (`building.rs`): `Shape::coarse` leaves out the narrow edges of boards, for shadows
  and from 64 m on.

## Look and pause
- `surface.wesl` (material `surface.rs`) computes all block textures from the world position: 16x16 texels per
  block, one pattern per block type, no image files. The mesher passes the block number in the vertex alpha.
  Water: moving waves, mirrors the horizon colour. A new block needs a pattern there.
- `pause.rs`: P, Esc, button or lost focus. Uses Bevy's reactive update mode, so nothing is rendered while
  paused; the e2e test checks that the frame counter stands still.
- PC at full graphics (RX 6800 class): three-digit FPS at 70 % GPU load, before textures (user, 2026-12-28).

## Sound
- All sounds are computed (`bricks_world::sound`, no files): effects, five loops (river, wind, crickets, fire, gloom),
  animal calls, and a `Composer` that writes quiet music with long rests. The recorded voices are the exception.
- `sound.rs` in the game: `Sounds::play` from any system; steps, hits and levels are noticed in `listen`. The browser
  plays through `window.bricksAudio` (index.html), Windows through Bevy audio, other systems are silent.
- Options menu: "Musik", "Klang" and "Stimmen" (an, leise, aus). Listen without the game:
  `cargo run -p bricks_world --example sounds > all.wav`.

## Console
- "/" or its button. Logic, help and parsing in `bricks_world::console` (tested there), display and effects in
  `console.rs`. Tab completes, suggestions show while typing and can be tapped, arrow up = history (session only).
  `/help`, `/spawn boat|fire`, `/set mining|food|time|timespeed <n>`, `/give <item> <n>`, `/respawn`, `/fly`,
  `/new [seed]` (new world, the others stay), `/teleport x z` or `x y z`, `/world <n>` (moving: `world::Travel`). New test switches go here (user wish
  2026-12-28), not on new keys; only add what is needed.
- `/perf` (`perf.rs`): milliseconds per part of a frame, graphics chip, a fixed sum that shows a throttled processor, and counts; compares the fastest with the slowest
  third of the last two minutes and shows the worst single frame, so one screenshot from the user's phone tells what changes. Also written to the browser's log once a second.

## Models
- The world is blocks, but things in it need not be (user decision 2026-12-28): workbench, boat and tools are
  smooth models built from curves in `shapes.rs` (one wood material, vertex colours), no asset files. Blocks that
  are models (`!Block::is_cube`) are left out by the mesher and spawned per chunk in `world.rs`.
- Item pictures are painted at start in `icons.rs`.

## Testability
- `capture.cjs shot --do 'give wood 9;KeyI;wait 2;tap 450 300;tap close'` runs commands, keys, taps (place or button name) first;
  `e2e <web> --only e2eVoice` plays single parts. `window.__bricksUi` has the positions of named buttons.
- Drawing without a GPU takes most of the time, so test pages start with the 3D view off (`window.__bricksBlind`).
  Pictures fast-forward without drawing and draw only the end; every e2e part draws a few frames at its end and
  `e2eBuild` all of them, so shader errors still fail the gate.
- Test mode: `?test&seed=N&step=manual` (web) or `--test --seed N` (native); `view=player`, `fly`,
  `touch` (show overlay), `cam=x,y,z,yaw,pitch`, `time=HH`, `lapse=N` for other test images
  (`view=player` is needed with `cam`, otherwise the camera orbits the start; `world=N`; `boat` starts in
  the boat at the `cam` position).
- `capture.cjs video --cuts 'q1;q2'` renders several views side by side (240 frames at 640x360: ~4 min).
  Never run more than three game pages at once: they take all cores of the shared VPS. Fixed seed, camera path
  driven by a simulated clock with fixed steps; HUD hides the FPS number. The page title reports
  `bricks frame= step= stepframe= ready= chunks=`; `window.__bricksStep` advances manual steps.
- `scripts/fetch-web.sh` downloads the latest web build from CI; `scripts/capture.cjs` makes
  screenshots and frame-by-frame videos with headless Chromium + SwiftShader WebGPU (~2 fps,
  so videos are rendered step by step). It borrows Playwright from `~/clones/Spacewars3/node_modules`.

## Deployment
- https://bricks.ironstrike.de (basic auth, admin only – test locally).
- Only a push to branch `deploy` deploys. `deploy` holds finished files: Dockerfile (nginx, port 3000),
  nginx.conf (`gzip_static on`, ship `.gz` next to large files) and `site/`.
- `.github/workflows/ci.yml` on main: test → web + Windows builds → publish to `deploy`
  (`permissions: contents: write`). Files must stay < 100 MB.
- Windows download: `site/download/ironstrike-bricks-windows.zip`.
- Each publish replaces `deploy` with one fresh orphan commit (force-push, approved by the user
  2026-12-28) so binaries do not pile up. Never force-push main.
- Platform (`~/clones/config`) belongs to the Orchestrator session; message it for changes there.
  Deploy logs: `~/clones/config/logs/`.

## Measured (2026-12-28, first CI runs)
- CI cold cache: web ~13 min, Windows ~18 min (cross-build), test < 1 min. Watch Actions minutes.
- Web: wasm 25.7 MB, 6.6 MB gzipped on the first day; 32.7 / 10.5 MB on 2026-12-29 (`wasm-release`: opt-level s, fat LTO). Windows zip 22.8 MB.
- The workflow's GITHUB_TOKEN push to `deploy` does trigger the VPS webhook (deploy log 007).
- SwiftShader: world of 72 chunks ready after ~20 s; ~5–10 s per video frame when the VPS is busy.
  Two different builds gave byte-identical test screenshots.

## Roadmap
1. Tiny Bevy scene through the whole chain (CI build, VPS screenshot, live site, Windows download).
   If Bevy does not fit, stop and tell the user.
2. Small generated world to walk around in; measure load time and stutter on PC and phone with the
   user, then confirm or drop Bevy.
3. Endless world, then removing and placing blocks.
