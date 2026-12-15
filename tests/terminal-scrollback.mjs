export async function verifyTerminalScrollback(tab) {
  const result = await tab.run(async ({ page }) => {
    const terminal = '.terminal[aria-label="Terminal"]';
    const box = await page.$eval(terminal, element => element.getBoundingClientRect().toJSON());
    const readVisible = (min, max) => {
      const grid = document.querySelector('.terminal .grid');
      const { top, bottom } = grid.closest('.terminal').getBoundingClientRect();
      for (const row of grid.children) {
        const rect = row.getBoundingClientRect();
        if (rect.bottom <= top || rect.top >= bottom) continue;
        const match = row.textContent.match(/^historico-(\d+)/);
        if (!match) continue;
        const line = Number(match[1]);
        return line >= min && line <= max && { line, rows: grid.children.length };
      }
      return false;
    };
    const reach = async (min, max) => {
      const handle = await page.waitForFunction(readVisible, { timeout: 3000 }, min, max);
      try {
        return await handle.jsonValue();
      } finally {
        await handle.dispose();
      }
    };
    const cdp = await page.createCDPSession();
    const touch = (type, x, y) => cdp.send('Input.dispatchTouchEvent', {
      type,
      touchPoints: x === undefined ? [] : [{ x, y }],
    });
    const drag = async (from, to) => {
      const x = Math.round(box.left + box.width / 2);
      await touch('touchStart', x, Math.round(from));
      for (let step = 1; step <= 12; step++) {
        await touch('touchMove', x + step, Math.round(from + (to - from) * step / 12));
      }
    };
    try {
      const live = await reach(800, 899);
      // The drag crosses the panel boundary. The actual text must change before release.
      await drag(box.top + box.height / 8, box.bottom + 8);
      const older = await reach(0, live.line - 2 * live.rows);
      await touch('touchCancel');
      await drag(box.top + box.height * 0.82, box.top + box.height * 0.2);
      const newer = await reach(older.line + live.rows, live.line);
      await touch('touchCancel');
      await tab.click('text/Ao vivo');
      await reach(live.line, live.line);
      await page.mouse.move(box.left + box.width / 2, box.top + box.height / 2);
      await page.mouse.wheel({ deltaY: -300 });
      const wheeled = await reach(0, live.line - live.rows);
      await tab.click('text/Ao vivo');
      await reach(live.line, live.line);
      return {
        older: live.line - older.line, newer: newer.line - older.line,
        wheel: live.line - wheeled.line, rows: live.rows,
      };
    } finally {
      await cdp.detach();
    }
  });
  return result;
}
