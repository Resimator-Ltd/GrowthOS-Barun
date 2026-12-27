# Motion

Motion explains what changed. There are five moves.

| Move | Time | Where |
| --- | --- | --- |
| Press | `dur-1`, 120ms | Hover, press, tooltip |
| Turn | `dur-2`, 200ms | Switch, arrow of an accordion, dim behind a dialog |
| Arrive | `dur-3`, 300ms, 8px up | A line in a talk, an answer, a dialog |
| Travel | `dur-travel`, 1.5s | The camera, between places in the city |
| Wait | three dots, 1.2s, repeats | Only while an agent looks something up or something opens |

The logo has its own moves: `open` (2.2s, once), `expand` (2.3s, repeats without a seam) and `launch`, which is `open` followed by `expand`. Only one logo moves at a time, and `expand` always has words beside it that say what is being done.

- Use `ease-out` for things that arrive and `ease-in` for the waiting dots.
- Move only position and opacity. The dots of the logo also change size.
- Numbers change at once. They don't count up.
- People and cars in the city move slowly and stop when the page is hidden.
- With reduced motion on, nothing slides or repeats, the camera jumps and people stand still.
