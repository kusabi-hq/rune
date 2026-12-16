# Chart drawing spike

Question: is `Shape` and `Path` enough to draw a spreadsheet's charts, each chart as the shapes of one element? The spike is `crates/rune/examples/chart_spike.rs`
(`cargo run --profile perf -p rune --example chart_spike`), started from `rune-mermaid`'s `chart/pie.rs` (slices as arcs) and `chart/xychart.rs` (axes and bars).

## Method

A headless `Runtime` of 1280 x 800 points at scale 1, a scrolling area of 4,000 points under one line of text, and the scene inside the area. Each scene is timed
as the median of 21 rounds after 3 warm-up rounds, with the range (min..max) kept, in a `--profile perf` build on an Apple M3. Four timings:

- first frame + draw: a fresh runtime's first `frame` and first GPU draw (`Renderer` into an offscreen `Bgra8Unorm`), the cost of a chart's first appearance;
- frame: `Runtime::frame` after a state change that runs the view again (the scene's `Shape` is cloned into the element, as a view that builds it does);
- cpu paint: `CpuPainter` for the same instances; gpu draw: `prepare`, `draw`, `submit` and a wait on the device;
- scroll frame + draw: a wheel step, `frame`, and the GPU draw (no view run, the same instances moved).

Headless numbers leave out the window, presentation and the display's pacing. Runs vary by a factor of two on the first scene after a build; the numbers below are the quiet second of two runs.

## Results (ms)

| Scene | instances | first frame + draw | frame | cpu paint | gpu draw | scroll frame + draw |
|---|---|---|---|---|---|---|
| Pie, 12 slices, `Path::arc_to` (new), one `Shape` | 171 | 1.7 | 0.06 | 0.03 | 0.88 | 0.87 |
| Pie, 12 slices, polygons every 4 degrees (as mermaid) | 101 | 1.6 | 0.05 | 0.02 | 0.97 | 1.01 |
| Line, 100,000 points, raw (one `Shape::stroke`) | 100,004 | 13.5 to 32 | 2.7 | 6.4 | 4.9 | 7.6 |
| Line, 100,000 points, decimated to 800 px (first, min, max, last per pixel column) | 2,018 | 1.9 | 0.09 | 0.21 | 0.80 | 0.63 |
| 200 columns, the fills of one `Shape` | 405 | 1.2 | 0.07 | 0.05 | 0.48 | 0.51 |
| 200 columns, 200 elements | 205 | 1.3 | 0.28 | 0.05 | 0.40 | 0.50 |
| 20 charts of 3 series by 200 points, one `Shape` each | 13,715 | 2.0 | 0.31 | 0.66 | 0.96 | 0.88 |

The empty scene (the line of text alone) is 0.04 for the frame and 0.3 to 0.5 for the draw.

## What the numbers say

- Every chart of the plan fits the targets with room: 20 charts of 3 series by 200 points scroll in 0.9 ms (target under 16 ms at p95), and a line of 100,000 points
  shows its first frame in 2 ms decimated and 13 to 32 ms raw (target under 50 ms). No target moves.
- A stroke costs one instance per segment (`runtime/paint/shape.rs`: `KIND_SEGMENT`, no joins, round or butt caps), a fill one per triangle. A raw line of 100,000
  points is therefore 100,004 instances and works (7.6 ms per scroll frame, under 16), but the cost goes with the points, not the pixels. Decimating to one first,
  minimum, maximum and last point per pixel column of the plot (at most 4 per pixel, 2,018 here) draws the same picture for 2 % of the instances and 7 to 30 times faster (first draw 7,
  frame 30, scroll 12). C1's layout should decimate: it is a few lines over the resolved values (`line_decimated` in the example) and can run once per resolved
  series and plot width.
- One `Shape` per chart is as fast as one element per column (200 columns: 0.07 ms against 0.28 ms for the frame, equal for the draw) and is one element for the
  accessibility tree and for selection, so C2 draws a chart as one element with one `Shape`, and the layer on top (selection frame, handles) as separate elements.
- The pie needs no arc in `Shape`: `rune-mermaid` flattens each slice to a polygon with a point every 4 degrees. `Path::from_svg` already read SVG `A` commands, but a
  chart's layout builds slices from numbers, and a path built by formatting `A` commands into a string and parsing it back is not what C1's `Scene` should hold. The
  fork adds `Path::arc_to(radii, rotation, large_arc, sweep, to)`, the same SVG endpoint arc converted to cubics at most 90 degrees each and flattened to 0.1 point
  like every curve, so a slice is `move_to(centre).line_to(start).arc_to([r, r], 0.0, sweep > PI, true, end).close()`. It draws 171 instances for 12 slices against 101 for
  the 4-degree polygons, the same time, with a smooth edge at any size.
- The 12-slice pie, a decimated line and 200 columns each cost under 0.1 ms to build again and under 1 ms to draw, so a redraw within the frame of a change in a chart's
  range (target) holds unless the layout itself is slow: it has the whole frame budget.

## What was added

- `Path::arc_to`, with fork tests in `crates/rune-core/src/shape_tests.rs`: it equals the SVG `A` path for all four flag combinations, stays on the circle, takes the
  right quarter or three quarters, handles a zero radius, equal ends and radii too small to reach (they grow), fills as one `Shape` op, and opens a subpath after a close.
- Nothing for the 100,000-point path: it draws, and decimation is the app's.

## Gaps

- Strokes have no joins and no dash pattern: each segment is its own capsule. With `LineCap::Round` the joins are smooth, with butt caps a wide line gaps at its turns, so a
  chart line uses `LineCap::Round`.
- `El::shape` takes the `Shape` by value, so a view that runs again clones it (100,000 points: 1.6 MB, about 0.1 ms). A chart that does not change should sit in a
  `memo` so the view does not run it again.
- Text (titles, tick labels, legend) is `text()` elements positioned over the shape, not part of it.
