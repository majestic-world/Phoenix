import { setTimeout as delay } from 'node:timers/promises';

export async function pressButton(window, title) {
  const deadline = Date.now() + 10000;
  do {
    const buttons = await window.find({role:'button',title});
    const button = buttons.find(item => item.title === title);
    if (button) { await button.click(); return; }
    await delay(100);
  } while (Date.now() < deadline);
  throw Error(`Button did not appear: ${title}`);
}

// The preferences cover the window until they are closed.
export const closePreferences = win => pressButton(win,'Fechar preferências');

// A narrow strip keeps the tabs it has no room for in a menu.
export async function showTab(win, title) {
  if ((await win.find({role:'button',title})).some(tab => tab.title === title)) {
    await pressButton(win, title);
    return;
  }
  const more = (await win.find({role:'button',title:'Mais'})).find(button => /^Mais \d+ abas?/.test(button.title));
  if (!more) throw Error(`Tab is neither in the strip nor in its menu: ${title}`);
  await more.click();
  const deadline = Date.now() + 10000;
  do {
    const tab = (await win.find({role:'menuitem',title})).find(item => item.title === title);
    if (tab) { await tab.click(); return; }
    await delay(100);
  } while (Date.now() < deadline);
  throw Error(`Tab did not appear in the menu: ${title}`);
}

export async function openPowerShellTab(win) {
  await pressButton(win,'Nova aba');
  const [item]=await win.find({role:'menuitem',title:'PowerShell'});
  await item.click();
}
