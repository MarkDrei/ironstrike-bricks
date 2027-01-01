# Performance: what we learned

Overhaul of 2026-12-29. The user's goal: much weaker devices, no loss of quality. The rules for daily work are in
`CLAUDE.md`, section Performance; this file holds the reasons and the numbers.

## Result
| Seed 731, start | before | after |
|---|---|---|
| Corners per frame, day | 9.96 million | 1.39 million |
| Corners per frame, night by the fires | 11.3 million | 1.64 million |
| Draws per frame, day | 882 | 320 |

Pixel 7, reported by the user: before, single digits near the castle although shadows and glow were off and textures
reduced. After, with all of that on and smooth edges, at 75 % resolution: about 30 FPS near the castle, 16 directly in
front of it with a fire in view. The user is content with this.

## What cost the most, and the remedy
1. **Shadows were 80 % of all corners**: four maps of the sun, all drawn again in every frame, and six more passes per
   fire. Now they are kept and drawn in turns (`shadows.rs`), from meshes that only have the outline.
2. **Small round things in large numbers**: a bush had 2,000 triangles, hundreds of them were nearly half of everything.
   One bed has 15,000 corners. Every model needs levels for the distance.
3. **One quad per block face**: equal neighbours are merged (38 % fewer). Merging needs a small overlap, or bright cracks
   appear. Patterns come from the world position, so merging does not change the look.
4. **Two render passes**: phones then store and reload the whole smoothed picture between them. One pass that
   discards the samples avoids this (`passes.rs`). The gain is reasoned, not measured on its own.
5. **Shadow maps read for every light at every pixel**, also where no light arrives. The light loop in `surface.wesl`
   checks first.
6. **Assets touched in every frame** (material time, sky mesh): the engine prepares everything that uses them again.

## What brought little
- Boards without narrow edges and levels for furniture: only 14 % fewer corners in the main pass of the showcase. Count first
  what a scene consists of; the guess was wrong here.
- `opt-level = 3` for the web: 2 MB more to download (12.5 instead of 10.5), no measurable gain.

## How to measure
- `node scripts/capture.cjs bench <web> --query '...'`: corners, draws and passes per frame are exact. Times come from a
  software renderer and vary; compare two builds in turns, at least twice.
- Always compare pictures of the old and the new build from the same place: day, night, far view, showcase.
- Compare release builds with release builds (`scripts/fetch-web.sh <dir> <run>`), and sizes with the build just before.
- FPS exist only on the user's devices. Ask for the graphics options along with the number.
- `/perf` in the game measures on the user's device; ask for a screenshot after one or two minutes. "Proberechnung" grows: the device slows down its processor.
  Only "Grafikchip" grows with the same counts: the graphics chip is slowed down. "Spiel" or "Zeichenbefehle" alone grow: it is our code.
- User, 2027-01-01 (Pixel 7, looking at the ground): FPS jump between 12 and 25 every 10 to 15 s. In headless Chromium the work of the game was the same in every second.
  Fewer pixels hardly helped there. The user suspected falling leaves: every block of a crown counted as a change of the world, so the fireside was searched (4 ms on
  the VPS) and homes checked (up to 7 ms per bed) again and again for 30 s per tree. With six crowns the longest frame went from 170 to 100 ms (96 without leaves).
- **The same evening, `/perf` on the phone: 39 to 74 of 47 to 86 ms were "Zeichenbefehle", the fixed sum stayed at 0.6 ms: the processor was the limit, by a linker trap.**
  The engine registers its types with 668 constructors (`inventory`). Unless `__wasm_call_ctors` is called in our own code, the linker puts a call to it at the
  beginning of every exported function, also of the memory allocator that the browser's side uses hundreds of times per frame. Called once in `main`: 22 -> 4.5 ms on the VPS,
  same picture. Only the optimised build of CI had it, the local one never: measure the published build (`scripts/fetch-web.sh`), too.
  On the user's phone afterwards (by day, another place): "Zeichenbefehle" 9 ms, 45 to 57 FPS, up to 70 (before: 12 to 21), no more jumps between two speeds.
  Processor about 15.5 ms per frame; in the slow third it waits 6 ms for the graphics chip (22.6 ms), in the fast third hardly (17.4 ms): both are about equal now.
  Open: one clear stutter, cause unknown.
- "Grafikchip" in `/perf` is only right while the processor has time left ("Warten" above a few ms): the browser reports the end of a frame late otherwise.
- Asked and rejected: the engine reads all limits of the graphics device 93 times per frame (2,900 calls to the browser). Keeping them in the page gained nothing measurable.

## Open ends, if it has to be faster
- Directly in front of the castle with a fire in view is the slowest known place. The cause is not known yet: compare
  the FPS at 50 % and 100 % resolution there. If they differ much, pixels are the limit (light loop, fire shadows,
  smoothing), otherwise corners and draws.
- Rooms behind walls are drawn although nobody sees them.
- Smaller vertex format (block meshes use full floats for positions, normals and colours).
